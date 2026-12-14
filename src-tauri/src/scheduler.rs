//! Agendador de coletas (Fase 6): coleta ao iniciar e a cada hora enquanto o
//! processo está aberto, uma fonte por vez, respeitando pausa, pausas pedidas
//! pelas fontes e backoff de falhas. Sem fila remota nem cron externo.

use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use sqlx::SqlitePool;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::Notify;

use crate::app_state::AppState;
use crate::collection_commands::run_collection;
use crate::collection_commands::IpcError;

/// Intervalo normal entre coletas da mesma fonte.
pub const INTERVAL_MS: i64 = 60 * 60 * 1000;
/// Espera após abrir o app antes da coleta inicial (deixa a tela abrir).
const STARTUP_DELAY: Duration = Duration::from_secs(20);
/// Varredura de segurança: mesmo sem aviso, o laço revisa o que venceu.
const SWEEP: Duration = Duration::from_secs(30);
/// Sem rede: nova tentativa em 5 min, dobrando até 1 h.
const OFFLINE_RETRY_MS: i64 = 5 * 60 * 1000;
const PAUSE_KEY: &str = "scheduler_paused_until";
const NOTIFY_KEY: &str = "notify_new_jobs";
/// Nota mínima para "alta compatibilidade" na notificação.
const HIGH_SCORE: i64 = 70;
/// Pausa sem prazo.
pub const PAUSED_FOREVER: i64 = i64::MAX;

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SchedulerStatus {
    /// Até quando as coletas automáticas estão pausadas (`None` = ativas).
    pub paused_until: Option<i64>,
    pub paused_indefinitely: bool,
    /// Nome da fonte sendo coletada agora pelo agendador.
    pub running_source: Option<String>,
    pub last_cycle_at: Option<i64>,
    pub next_check_at: Option<i64>,
    /// Última rodada falhou por falta de rede em todas as fontes.
    pub offline: bool,
    pub active_sources: i64,
    /// Rodada em curso: fontes já tentadas e total previsto.
    pub cycle_done: i64,
    pub cycle_total: i64,
    /// Vagas vistas pela primeira vez na última rodada concluída.
    pub last_cycle_new: i64,
    /// Cota de dados gerenciados cheia: coletas e backups automáticos param
    /// até liberar espaço (nada é apagado para abrir espaço).
    pub quota_full: bool,
}

#[derive(Default)]
struct Inner {
    status: SchedulerStatus,
    /// "Atualizar todas agora": ignora o intervalo de 1 h e a pausa geral
    /// (é um pedido explícito), nunca as pausas pedidas pelas fontes.
    force: bool,
    /// Depois de uma rodada sem rede: tenta de novo antes de 1 h.
    retry_offline: bool,
    offline_streak: u32,
    /// Última limpeza segura (diária).
    last_cleanup: Option<i64>,
}

/// Estado do agendador, gerenciado pelo Tauri ao lado de `AppState`.
#[derive(Default)]
pub struct Scheduler {
    inner: Mutex<Inner>,
    wake: Notify,
}

impl Scheduler {
    fn with<T>(&self, f: impl FnOnce(&mut Inner) -> T) -> T {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        f(&mut guard)
    }

    pub fn status(&self) -> SchedulerStatus {
        self.with(|inner| inner.status.clone())
    }

    pub fn set_paused(&self, until: Option<i64>) {
        self.with(|inner| {
            inner.status.paused_until = until;
            inner.status.paused_indefinitely = until == Some(PAUSED_FOREVER);
        });
        if until.is_none() {
            self.wake.notify_one();
        }
    }

    /// Pede uma rodada imediata com todas as fontes ativas.
    pub fn collect_all_now(&self) {
        self.with(|inner| inner.force = true);
        self.wake.notify_one();
    }
}

fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| i64::try_from(value.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or_default()
}

/// Ao abrir o app: coletas que ficaram "em andamento" (app fechado, queda de
/// energia) viram canceladas com motivo. As vagas já gravadas ficam como estão
/// e nenhuma vaga é encerrada por isso; a fonte volta a coletar normalmente.
pub async fn recover_interrupted(pool: &SqlitePool) -> Result<u64, sqlx::Error> {
    let now = now_millis();
    let mut tx = pool.begin().await?;
    sqlx::query(
        "INSERT INTO scan_errors (source_run_id, code, sanitized_message, occurred_at)
         SELECT id, 'interrupted', 'A coleta foi interrompida porque o app fechou.', ?
         FROM scan_source_runs WHERE state = 'running'",
    )
    .bind(now)
    .execute(&mut *tx)
    .await?;
    let recovered = sqlx::query(
        "UPDATE scan_source_runs SET state = 'cancelled', finished_at = ? WHERE state = 'running'",
    )
    .bind(now)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    sqlx::query(
        "UPDATE scan_runs SET state = 'cancelled', finished_at = ? WHERE state = 'running'",
    )
    .bind(now)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(recovered)
}

pub async fn paused_until(pool: &SqlitePool) -> Result<Option<i64>, sqlx::Error> {
    let value: Option<String> = sqlx::query_scalar("SELECT value FROM app_metadata WHERE key = ?")
        .bind(PAUSE_KEY)
        .fetch_optional(pool)
        .await?;
    Ok(value
        .and_then(|value| value.parse::<i64>().ok())
        .filter(|until| *until > now_millis()))
}

pub async fn set_paused_until(pool: &SqlitePool, until: Option<i64>) -> Result<(), sqlx::Error> {
    match until {
        Some(until) => {
            sqlx::query(
                "INSERT INTO app_metadata (key, value) VALUES (?, ?)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            )
            .bind(PAUSE_KEY)
            .bind(until.to_string())
            .execute(pool)
            .await?;
        }
        None => {
            sqlx::query("DELETE FROM app_metadata WHERE key = ?")
                .bind(PAUSE_KEY)
                .execute(pool)
                .await?;
        }
    }
    Ok(())
}

/// Notificar vagas novas das coletas automáticas (ligado por padrão).
pub async fn notifications_enabled(pool: &SqlitePool) -> Result<bool, sqlx::Error> {
    let value: Option<String> = sqlx::query_scalar("SELECT value FROM app_metadata WHERE key = ?")
        .bind(NOTIFY_KEY)
        .fetch_optional(pool)
        .await?;
    Ok(value.as_deref() != Some("0"))
}

pub async fn set_notifications_enabled(
    pool: &SqlitePool,
    enabled: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO app_metadata (key, value) VALUES (?, ?)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )
    .bind(NOTIFY_KEY)
    .bind(if enabled { "1" } else { "0" })
    .execute(pool)
    .await?;
    Ok(())
}

/// Vagas vistas pela primeira vez desde `since`: total e com nota alta.
pub async fn new_jobs_since(pool: &SqlitePool, since: i64) -> Result<(i64, i64), sqlx::Error> {
    sqlx::query_as(
        "SELECT COUNT(*), COALESCE(SUM(CASE WHEN m.score >= ? THEN 1 ELSE 0 END), 0)
         FROM jobs j LEFT JOIN job_matches m ON m.job_id = j.id
         WHERE j.first_seen_at >= ?",
    )
    .bind(HIGH_SCORE)
    .bind(since)
    .fetch_one(pool)
    .await
}

/// Texto da notificação, ou `None` quando não há vaga nova.
pub fn notification_text(new: i64, high: i64) -> Option<String> {
    if new <= 0 {
        return None;
    }
    let jobs = if new == 1 {
        "1 vaga nova".to_string()
    } else {
        format!("{new} vagas novas")
    };
    Some(match high {
        0 => jobs,
        1 => format!("{jobs}, 1 com alta compatibilidade"),
        _ => format!("{jobs}, {high} com alta compatibilidade"),
    })
}

fn notify_new_jobs(app: &AppHandle, text: String) {
    use tauri_plugin_notification::NotificationExt;
    let _ = app
        .notification()
        .builder()
        .title("Scout")
        .body(text)
        .show();
}

/// Espera entre coletas da fonte: o intervalo dela (padrão 1 h), dobrando a
/// cada falha seguida até 8×.
pub fn wait_ms(interval_seconds: i64, failures: i64) -> i64 {
    let interval = interval_seconds.max(60).saturating_mul(1000);
    interval.saturating_mul(1 << (failures.max(1) - 1).min(3))
}

/// public_id, nome, última tentativa, falhas seguidas, pausa da fonte, intervalo (s).
type SourceTiming = (String, String, Option<i64>, i64, Option<i64>, i64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DueSource {
    pub public_id: String,
    pub name: String,
}

/// Fontes ativas e validadas cuja próxima coleta venceu (ou todas, se `force`).
/// Pausas pedidas pela própria fonte (`next_run_at`) sempre são respeitadas.
pub async fn due_sources(
    pool: &SqlitePool,
    now: i64,
    force: bool,
) -> Result<Vec<DueSource>, sqlx::Error> {
    let rows: Vec<SourceTiming> = sqlx::query_as(
        "SELECT s.public_id, s.name, s.last_attempt_at, s.consecutive_failures, s.next_run_at,
                s.interval_seconds
         FROM job_sources s JOIN source_configs c ON c.source_id = s.id
         WHERE s.status = 'active' AND s.enabled = 1 AND c.policy_reviewed_at IS NOT NULL
         ORDER BY COALESCE(s.last_attempt_at, 0), s.id",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .filter(|(_, _, last, failures, next, interval)| {
            if next.is_some_and(|at| at > now) {
                return false;
            }
            force || last.is_none_or(|last| now - last >= wait_ms(*interval, *failures))
        })
        .map(|(public_id, name, ..)| DueSource { public_id, name })
        .collect())
}

async fn active_sources(pool: &SqlitePool) -> i64 {
    sqlx::query_scalar(
        "SELECT COUNT(*) FROM job_sources s JOIN source_configs c ON c.source_id = s.id
         WHERE s.status = 'active' AND s.enabled = 1 AND c.policy_reviewed_at IS NOT NULL",
    )
    .fetch_one(pool)
    .await
    .unwrap_or_default()
}

pub fn emit(app: &AppHandle, scheduler: &Scheduler) {
    let _ = app.emit("scheduler:updated", scheduler.status());
    crate::tray::refresh(app);
}

/// Inicia o laço em segundo plano. Roda enquanto o processo estiver aberto,
/// inclusive com a janela escondida na bandeja.
pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(STARTUP_DELAY).await;
        let mut trigger = "startup";
        loop {
            cycle(&app, trigger).await;
            trigger = "scheduled";
            let Some(scheduler) = app.try_state::<Scheduler>() else {
                return;
            };
            let (wait, offline) = scheduler.with(|inner| {
                let wait = if inner.status.offline {
                    OFFLINE_RETRY_MS
                        .saturating_mul(1 << (inner.offline_streak.saturating_sub(1)).min(4))
                        .min(INTERVAL_MS)
                } else {
                    SWEEP.as_millis() as i64
                };
                inner.status.next_check_at = Some(now_millis() + wait);
                (
                    Duration::from_millis(wait.max(0) as u64),
                    inner.status.offline,
                )
            });
            emit(&app, &scheduler);
            tokio::select! {
                () = tokio::time::sleep(wait) => {
                    if offline {
                        scheduler.with(|inner| inner.retry_offline = true);
                    }
                }
                () = scheduler.wake.notified() => {}
            }
        }
    });
}

const CLEANUP_EVERY_MS: i64 = 24 * 60 * 60 * 1000;

/// Limpeza segura ao abrir e uma vez por dia (só arquivos internos conhecidos).
async fn daily_cleanup(state: &AppState, scheduler: &Scheduler) {
    let now = now_millis();
    let due = scheduler.with(|inner| {
        let due = inner
            .last_cleanup
            .is_none_or(|last| now - last >= CLEANUP_EVERY_MS);
        if due {
            inner.last_cleanup = Some(now);
        }
        due
    });
    if due {
        let root = state.app_data_dir.clone();
        let _ = tokio::task::spawn_blocking(move || {
            crate::storage::cleanup(&root, std::time::SystemTime::now())
        })
        .await;
    }
}

async fn cycle(app: &AppHandle, trigger: &'static str) {
    let (Some(state), Some(scheduler)) =
        (app.try_state::<AppState>(), app.try_state::<Scheduler>())
    else {
        return;
    };
    daily_cleanup(&state, &scheduler).await;
    let root = state.app_data_dir.clone();
    let full = tokio::task::spawn_blocking(move || crate::storage::quota_full(&root))
        .await
        .unwrap_or(false);
    let was_full = scheduler.with(|inner| std::mem::replace(&mut inner.status.quota_full, full));
    if full {
        // Crescimento não essencial fica bloqueado; um pedido explícito
        // termina na hora, e a tela explica o motivo.
        let explicit = scheduler.with(|inner| std::mem::take(&mut inner.force));
        if explicit || !was_full {
            let now = now_millis();
            scheduler.with(|inner| {
                if explicit {
                    inner.status.last_cycle_at = Some(now);
                    inner.status.last_cycle_new = 0;
                }
                inner.status.cycle_done = 0;
                inner.status.cycle_total = 0;
            });
            emit(app, &scheduler);
        }
        return;
    }
    // Backup automático diário (meta de 7). Falha fica registrada e não
    // impede a coleta.
    if let Some(result) = crate::backups::daily(&state, now_millis()).await {
        if result.is_ok() {
            let _ = app.emit("storage:changed", serde_json::Value::Null);
        }
    }
    let pool = &state.database;
    let paused = paused_until(pool).await.unwrap_or(None);
    let active = active_sources(pool).await;
    let (explicit, retry) = scheduler.with(|inner| {
        inner.status.paused_until = paused;
        inner.status.paused_indefinitely = paused == Some(PAUSED_FOREVER);
        inner.status.active_sources = active;
        (
            std::mem::take(&mut inner.force),
            std::mem::take(&mut inner.retry_offline),
        )
    });
    if paused.is_some() && !explicit {
        return;
    }
    let force = explicit || retry;
    let now = now_millis();
    let due = due_sources(pool, now, force).await.unwrap_or_default();
    if due.is_empty() {
        // Pedido explícito sem fonte para coletar agora (todas em espera):
        // a rodada conta como concluída, sem vagas novas.
        if explicit {
            scheduler.with(|inner| {
                inner.status.last_cycle_at = Some(now);
                inner.status.last_cycle_new = 0;
                inner.status.cycle_done = 0;
                inner.status.cycle_total = 0;
            });
            emit(app, &scheduler);
        }
        return;
    }
    scheduler.with(|inner| {
        inner.status.cycle_done = 0;
        inner.status.cycle_total = due.len() as i64;
    });
    let mut attempted = 0;
    let mut network_failures = 0;
    let mut changed = false;
    for source in due {
        scheduler.with(|inner| inner.status.running_source = Some(source.name.clone()));
        emit(app, &scheduler);
        let result = run_collection(app, &state, &source.public_id, trigger).await;
        match result {
            Ok(_) => {
                attempted += 1;
                changed = true;
            }
            Err(error) => match error.code() {
                // Ocupada (coleta manual em curso) ou pausa pedida: tenta depois.
                "source_busy" | "source_cooldown" => {}
                "network_failure" => {
                    attempted += 1;
                    network_failures += 1;
                }
                _ => attempted += 1,
            },
        }
        scheduler.with(|inner| inner.status.cycle_done += 1);
    }
    let (new, high) = if changed {
        new_jobs_since(pool, now).await.unwrap_or((0, 0))
    } else {
        (0, 0)
    };
    scheduler.with(|inner| {
        inner.status.running_source = None;
        inner.status.last_cycle_at = Some(now);
        inner.status.last_cycle_new = new;
        if attempted == 0 {
            return;
        }
        let offline = attempted > 0 && network_failures == attempted;
        inner.offline_streak = if offline { inner.offline_streak + 1 } else { 0 };
        inner.status.offline = offline;
    });
    if changed {
        let _ = app.emit("jobs:changed", serde_json::json!({ "trigger": trigger }));
        // Só a contagem vai na notificação: nada da vaga nem do perfil.
        if notifications_enabled(pool).await.unwrap_or(false) {
            if let Some(text) = notification_text(new, high) {
                notify_new_jobs(app, text);
            }
        }
    }
    emit(app, &scheduler);
}

// ---------------------------------------------------------------- IPC

#[tauri::command]
pub async fn get_scheduler_status(
    state: State<'_, AppState>,
    scheduler: State<'_, Scheduler>,
) -> Result<SchedulerStatus, IpcError> {
    let paused = paused_until(&state.database)
        .await
        .map_err(|_| IpcError::database())?;
    let active = active_sources(&state.database).await;
    Ok(scheduler.with(|inner| {
        inner.status.paused_until = paused;
        inner.status.paused_indefinitely = paused == Some(PAUSED_FOREVER);
        inner.status.active_sources = active;
        inner.status.clone()
    }))
}

/// Pausa as coletas automáticas por `minutes` (1 a 7 dias) ou sem prazo.
#[tauri::command]
pub async fn pause_collections(
    app: AppHandle,
    state: State<'_, AppState>,
    scheduler: State<'_, Scheduler>,
    minutes: Option<u32>,
) -> Result<SchedulerStatus, IpcError> {
    let until = match minutes {
        None => PAUSED_FOREVER,
        Some(minutes) if (1..=7 * 24 * 60).contains(&minutes) => {
            now_millis() + i64::from(minutes) * 60_000
        }
        Some(_) => return Err(IpcError::invalid("Duração de pausa inválida.")),
    };
    set_paused_until(&state.database, Some(until))
        .await
        .map_err(|_| IpcError::database())?;
    scheduler.set_paused(Some(until));
    emit(&app, &scheduler);
    Ok(scheduler.status())
}

#[tauri::command]
pub async fn resume_collections(
    app: AppHandle,
    state: State<'_, AppState>,
    scheduler: State<'_, Scheduler>,
) -> Result<SchedulerStatus, IpcError> {
    resume(&app, &state, &scheduler)
        .await
        .map_err(|_| IpcError::database())?;
    Ok(scheduler.status())
}

pub async fn resume(
    app: &AppHandle,
    state: &AppState,
    scheduler: &Scheduler,
) -> Result<(), sqlx::Error> {
    set_paused_until(&state.database, None).await?;
    scheduler.set_paused(None);
    emit(app, scheduler);
    Ok(())
}

#[tauri::command]
pub async fn get_notifications_enabled(state: State<'_, AppState>) -> Result<bool, IpcError> {
    notifications_enabled(&state.database)
        .await
        .map_err(|_| IpcError::database())
}

#[tauri::command]
pub async fn set_notifications(
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<bool, IpcError> {
    set_notifications_enabled(&state.database, enabled)
        .await
        .map_err(|_| IpcError::database())?;
    Ok(enabled)
}

/// Coleta já todas as fontes ativas (respeita as pausas pedidas pelas fontes).
#[tauri::command]
pub fn collect_all_now(scheduler: State<'_, Scheduler>) {
    scheduler.collect_all_now();
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn database() -> (tempfile::TempDir, SqlitePool) {
        let root = tempfile::tempdir().expect("temp dir");
        let state = crate::bootstrap::initialize_at(root.path())
            .await
            .expect("start");
        (root, state.database)
    }

    async fn source(
        pool: &SqlitePool,
        id: i64,
        status: &str,
        reviewed: bool,
        last: Option<i64>,
        failures: i64,
        next: Option<i64>,
    ) {
        sqlx::query(
            "INSERT INTO job_sources (id, name, url, adapter, status, enabled, last_attempt_at, consecutive_failures, next_run_at, created_at, updated_at)
             VALUES (?, ?, ?, 'greenhouse', ?, 1, ?, ?, ?, 1, 1)",
        )
        .bind(id)
        .bind(format!("Fonte {id}"))
        .bind(format!("https://boards.greenhouse.io/fonte{id}"))
        .bind(status)
        .bind(last)
        .bind(failures)
        .bind(next)
        .execute(pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO source_configs (source_id, schema_version, config_json, policy_reviewed_at) VALUES (?, 1, '{}', ?)")
            .bind(id)
            .bind(reviewed.then_some(1_i64))
            .execute(pool)
            .await
            .unwrap();
    }

    fn names(due: &[DueSource]) -> Vec<&str> {
        due.iter().map(|item| item.name.as_str()).collect()
    }

    #[test]
    fn waits_longer_after_each_failure_up_to_eight_times() {
        let hour = 3_600_000;
        assert_eq!(wait_ms(3600, 0), hour);
        assert_eq!(wait_ms(3600, 1), hour);
        assert_eq!(wait_ms(3600, 2), 2 * hour);
        assert_eq!(wait_ms(3600, 4), 8 * hour);
        assert_eq!(wait_ms(3600, 40), 8 * hour);
        assert_eq!(wait_ms(1, 0), 60_000, "never below one minute");
    }

    #[tokio::test]
    async fn picks_only_active_reviewed_sources_that_are_due() {
        let (_root, pool) = database().await;
        let now = 100 * INTERVAL_MS;
        source(&pool, 1, "active", true, None, 0, None).await; // nunca coletada
        source(&pool, 2, "active", true, Some(now - INTERVAL_MS), 0, None).await; // venceu
        source(
            &pool,
            3,
            "active",
            true,
            Some(now - INTERVAL_MS / 2),
            0,
            None,
        )
        .await; // recente
        source(&pool, 4, "active", true, Some(now - INTERVAL_MS), 2, None).await; // falhou 2x: 2 h
        source(&pool, 5, "active", true, None, 0, Some(now + 1_000)).await; // fonte pediu pausa
        source(&pool, 6, "paused", true, None, 0, None).await;
        source(&pool, 7, "active", false, None, 0, None).await; // termos não revisados

        let due = due_sources(&pool, now, false).await.unwrap();
        assert_eq!(names(&due), ["Fonte 1", "Fonte 2"]);
        let forced = due_sources(&pool, now, true).await.unwrap();
        assert_eq!(
            names(&forced),
            ["Fonte 1", "Fonte 2", "Fonte 4", "Fonte 3"],
            "force never skips a source's own pause"
        );
    }

    #[test]
    fn notification_counts_without_job_details() {
        assert_eq!(notification_text(0, 0), None);
        assert_eq!(notification_text(1, 0).as_deref(), Some("1 vaga nova"));
        assert_eq!(
            notification_text(5, 1).as_deref(),
            Some("5 vagas novas, 1 com alta compatibilidade")
        );
        assert_eq!(
            notification_text(5, 2).as_deref(),
            Some("5 vagas novas, 2 com alta compatibilidade")
        );
    }

    #[tokio::test]
    async fn counts_new_jobs_and_high_matches_since_the_round() {
        let (_root, pool) = database().await;
        assert!(notifications_enabled(&pool).await.unwrap(), "on by default");
        set_notifications_enabled(&pool, false).await.unwrap();
        assert!(!notifications_enabled(&pool).await.unwrap());
        for (id, seen) in [(1, 5), (2, 50), (3, 60)] {
            sqlx::query("INSERT INTO jobs (id, title, first_seen_at, last_seen_at, content_hash, created_at, updated_at) VALUES (?, 'Dev', ?, ?, ?, 1, 1)")
                .bind(id).bind(seen).bind(seen).bind(format!("h{id}")).execute(&pool).await.unwrap();
        }
        sqlx::query("INSERT INTO job_matches (job_id, match_key, score, coverage, eligibility, incomplete, classification, result_json, computed_at) VALUES (2, 'k', 85, 1, 'eligible', 0, 'high', '{}', 1), (3, 'k', 40, 1, 'eligible', 0, 'low', '{}', 1)")
            .execute(&pool).await.unwrap();
        assert_eq!(new_jobs_since(&pool, 10).await.unwrap(), (2, 1));
    }

    #[tokio::test]
    async fn pause_is_persisted_and_expires() {
        let (_root, pool) = database().await;
        assert_eq!(paused_until(&pool).await.unwrap(), None);
        set_paused_until(&pool, Some(PAUSED_FOREVER)).await.unwrap();
        assert_eq!(paused_until(&pool).await.unwrap(), Some(PAUSED_FOREVER));
        set_paused_until(&pool, Some(1)).await.unwrap();
        assert_eq!(
            paused_until(&pool).await.unwrap(),
            None,
            "past pause is over"
        );
        set_paused_until(&pool, None).await.unwrap();
        assert_eq!(paused_until(&pool).await.unwrap(), None);
    }

    #[tokio::test]
    async fn interrupted_scans_are_closed_on_startup() {
        let (_root, pool) = database().await;
        source(&pool, 1, "active", true, None, 0, None).await;
        sqlx::query("INSERT INTO scan_runs (id, trigger, state, started_at) VALUES (1, 'scheduled', 'running', 5), (2, 'manual', 'succeeded', 5)")
            .execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO scan_source_runs (id, scan_run_id, source_id, state, started_at, scope_revision) VALUES (1, 1, 1, 'running', 5, 1), (2, 2, 1, 'succeeded', 5, 1)")
            .execute(&pool).await.unwrap();
        assert_eq!(recover_interrupted(&pool).await.unwrap(), 1);
        let states: Vec<String> =
            sqlx::query_scalar("SELECT state FROM scan_source_runs ORDER BY id")
                .fetch_all(&pool)
                .await
                .unwrap();
        assert_eq!(states, ["cancelled", "succeeded"]);
        let run: String = sqlx::query_scalar("SELECT state FROM scan_runs WHERE id = 1")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(run, "cancelled");
        let code: String =
            sqlx::query_scalar("SELECT code FROM scan_errors WHERE source_run_id = 1")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(code, "interrupted");
        assert_eq!(recover_interrupted(&pool).await.unwrap(), 0, "idempotent");
    }
}
