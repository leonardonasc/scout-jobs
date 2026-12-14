//! Candidaturas sobre SQLite em memória com as migrations reais.

use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::SqlitePool;

use super::calendar::{self, EventInput};
use super::store::{self, Contact, DetailsInput, NewApplication, StageInput};

const DAY: i64 = 24 * 60 * 60 * 1000;
const NOW: i64 = 1_797_000_000_000;

async fn pool() -> SqlitePool {
    let options = SqliteConnectOptions::new()
        .filename(":memory:")
        .foreign_keys(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .expect("memory database");
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("migrations");
    pool
}

/// Vaga 1 (com fonte), versão de currículo 1 e carta 1 da vaga; vaga 2 sem nada.
async fn fixtures(pool: &SqlitePool) {
    for sql in [
        "INSERT INTO jobs (id, public_id, title, first_seen_at, last_seen_at, content_hash, created_at, updated_at) VALUES (1, 'job1', 'Desenvolvedora Front-end Pleno', 1, 1, 'h1', 1, 1)",
        "INSERT INTO jobs (id, public_id, title, first_seen_at, last_seen_at, content_hash, created_at, updated_at) VALUES (2, 'job2', 'Analista de Dados', 1, 1, 'h2', 1, 1)",
        "INSERT INTO job_sources (id, name, url, adapter, status, created_at, updated_at) VALUES (1, 'Remotive', 'https://remotive.com', 'remotive', 'active', 1, 1)",
        "INSERT INTO job_source_entries (job_id, source_id, external_id, original_url, content_hash, first_seen_at, last_seen_at, scope_revision) VALUES (1, 1, 'remotive:1', 'https://remotive.com/remote-jobs/x/1', 'h', 1, 1, 1)",
        "INSERT INTO profile_snapshots (id, revision, content_json, content_hash, created_at) VALUES (1, 1, '{}', 'p', 1)",
        "INSERT INTO resumes (id, job_id, title, created_at, updated_at) VALUES (1, 1, 'CV', 1, 1)",
        "INSERT INTO resumes (id, job_id, title, created_at, updated_at) VALUES (2, 2, 'CV', 1, 1)",
        "INSERT INTO resume_versions (id, resume_id, version_no, profile_snapshot_id, job_snapshot_json, template_key, template_version, language, generator, document_json, page_count, created_at) VALUES (1, 1, 1, 1, '{}', 't', 1, 'pt', 'template', '{}', 1, 1)",
        "INSERT INTO resume_versions (id, resume_id, version_no, profile_snapshot_id, job_snapshot_json, template_key, template_version, language, generator, document_json, page_count, created_at) VALUES (2, 1, 2, 1, '{}', 't', 1, 'pt', 'template', '{}', 1, 2)",
        "INSERT INTO resume_versions (id, resume_id, version_no, profile_snapshot_id, job_snapshot_json, template_key, template_version, language, generator, document_json, page_count, created_at) VALUES (3, 2, 1, 1, '{}', 't', 1, 'pt', 'template', '{}', 1, 1)",
        "INSERT INTO cover_letters (id, job_id, kind, language, generator, content, profile_snapshot_id, created_at) VALUES (1, 1, 'letter', 'pt', 'template', 'x', 1, 1)",
    ] {
        sqlx::query(sql).execute(pool).await.expect(sql);
    }
}

async fn stage_id(pool: &SqlitePool, name: &str) -> i64 {
    sqlx::query_scalar("SELECT id FROM application_stages WHERE name = ?")
        .bind(name)
        .fetch_one(pool)
        .await
        .expect("stage")
}

fn from_job(job: &str) -> NewApplication {
    NewApplication {
        job_id: Some(job.into()),
        title: None,
        company: None,
        url: None,
        stage_id: None,
    }
}

#[tokio::test]
async fn default_stages_are_seeded_in_order() {
    let pool = pool().await;
    let stages = store::list_stages(&pool).await.unwrap();
    let names: Vec<_> = stages.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Interessado",
            "Preparando",
            "Candidatado",
            "Em análise",
            "Entrevista",
            "Teste técnico",
            "Proposta",
            "Contratado",
            "Reprovado",
            "Desistência"
        ]
    );
    assert!(stages[2].marks_applied);
    assert_eq!(stages[7].terminal_kind.as_deref(), Some("hired"));
}

#[tokio::test]
async fn creating_from_a_job_takes_snapshots_and_rejects_duplicates() {
    let pool = pool().await;
    fixtures(&pool).await;
    let id = store::create(&pool, from_job("job1"), NOW).await.unwrap();
    let detail = store::get(&pool, &id, NOW).await.unwrap();
    assert_eq!(detail.summary.title, "Desenvolvedora Front-end Pleno");
    assert_eq!(detail.summary.source.as_deref(), Some("Remotive"));
    assert_eq!(
        detail.summary.url.as_deref(),
        Some("https://remotive.com/remote-jobs/x/1")
    );
    assert_eq!(
        detail.summary.stage_id,
        stage_id(&pool, "Interessado").await
    );
    assert_eq!(detail.summary.applied_at, None, "interessado não é envio");
    assert_eq!(detail.history.len(), 1);
    assert_eq!(detail.resume_versions.len(), 2, "só versões desta vaga");
    assert_eq!(detail.cover_letters.len(), 1);

    let error = store::create(&pool, from_job("job1"), NOW)
        .await
        .unwrap_err();
    assert_eq!(error.code(), "already_exists");

    // O título da vaga muda depois; a candidatura guarda o que foi enviado.
    sqlx::query("UPDATE jobs SET title = 'Outro título' WHERE id = 1")
        .execute(&pool)
        .await
        .unwrap();
    let detail = store::get(&pool, &id, NOW).await.unwrap();
    assert_eq!(detail.summary.title, "Desenvolvedora Front-end Pleno");
}

#[tokio::test]
async fn external_applications_need_a_title_and_a_safe_link() {
    let pool = pool().await;
    let mut input = NewApplication {
        job_id: None,
        title: Some("  Product Designer ".into()),
        company: Some("Acme".into()),
        url: Some("javascript:alert(1)".into()),
        stage_id: None,
    };
    assert_eq!(
        store::create(&pool, input.clone(), NOW)
            .await
            .unwrap_err()
            .code(),
        "invalid_input"
    );
    input.url = Some("https://acme.example/vagas/1".into());
    let id = store::create(&pool, input.clone(), NOW).await.unwrap();
    let detail = store::get(&pool, &id, NOW).await.unwrap();
    assert_eq!(detail.summary.title, "Product Designer");
    assert_eq!(detail.summary.source.as_deref(), Some("Externa"));
    assert!(detail.resume_versions.is_empty());
    input.title = Some("   ".into());
    assert!(store::create(&pool, input, NOW).await.is_err());
}

#[tokio::test]
async fn moving_to_applied_records_the_date_history_and_a_follow_up() {
    let pool = pool().await;
    fixtures(&pool).await;
    let id = store::create(&pool, from_job("job1"), NOW).await.unwrap();
    let applied = stage_id(&pool, "Candidatado").await;
    store::move_to(&pool, &id, applied, NOW + 10).await.unwrap();
    let detail = store::get(&pool, &id, NOW + 10).await.unwrap();
    assert_eq!(detail.summary.applied_at, Some(NOW + 10));
    let kinds: Vec<_> = detail
        .history
        .iter()
        .map(|h| h.event_type.as_str())
        .collect();
    assert_eq!(kinds, ["applied", "stage", "created"]);
    let reminders = calendar::list_reminders(&pool, Some(&id), false)
        .await
        .unwrap();
    assert_eq!(reminders.len(), 1);
    assert_eq!(reminders[0].due_at, NOW + 10 + store::FOLLOW_UP_MS);
    assert_eq!(reminders[0].origin, "suggested");

    // Ir e voltar não duplica a sugestão nem muda a data de envio.
    let review = stage_id(&pool, "Em análise").await;
    store::move_to(&pool, &id, review, NOW + 20).await.unwrap();
    store::move_to(&pool, &id, applied, NOW + 30).await.unwrap();
    let detail = store::get(&pool, &id, NOW).await.unwrap();
    assert_eq!(detail.summary.applied_at, Some(NOW + 10));
    let all = calendar::list_reminders(&pool, Some(&id), true)
        .await
        .unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].state, "dismissed", "saiu de candidatado com retorno");
}

#[tokio::test]
async fn custom_stages_rename_reorder_and_protect_used_ones() {
    let pool = pool().await;
    fixtures(&pool).await;
    let id = store::create(&pool, from_job("job1"), NOW).await.unwrap();
    let mut stages: Vec<StageInput> = store::list_stages(&pool)
        .await
        .unwrap()
        .into_iter()
        .map(|s| StageInput {
            id: Some(s.id),
            name: s.name,
            terminal_kind: s.terminal_kind,
            marks_applied: s.marks_applied,
            active: s.active,
        })
        .collect();
    stages[0].name = "Quero me candidatar".into();
    stages.insert(
        5,
        StageInput {
            id: None,
            name: "Conversa com o gestor".into(),
            terminal_kind: None,
            marks_applied: false,
            active: true,
        },
    );
    let saved = store::save_stages(&pool, stages.clone(), NOW)
        .await
        .unwrap();
    assert_eq!(saved[0].name, "Quero me candidatar");
    assert_eq!(saved[5].name, "Conversa com o gestor");
    assert_eq!(saved.len(), 11);

    // Etapa em uso não pode ser desativada; lista incompleta é recusada.
    let mut current: Vec<StageInput> = saved
        .iter()
        .map(|s| StageInput {
            id: Some(s.id),
            name: s.name.clone(),
            terminal_kind: s.terminal_kind.clone(),
            marks_applied: s.marks_applied,
            active: s.active,
        })
        .collect();
    current[0].active = false;
    assert!(store::save_stages(&pool, current.clone(), NOW)
        .await
        .is_err());
    current[0].active = true;
    current.pop();
    assert!(store::save_stages(&pool, current, NOW).await.is_err());

    // A nova etapa funciona para mover.
    store::move_to(&pool, &id, saved[5].id, NOW).await.unwrap();
    let detail = store::get(&pool, &id, NOW).await.unwrap();
    assert_eq!(
        detail.history[0].new_value.as_deref(),
        Some("Conversa com o gestor")
    );
}

#[tokio::test]
async fn the_exact_resume_version_must_belong_to_the_job() {
    let pool = pool().await;
    fixtures(&pool).await;
    let id = store::create(&pool, from_job("job1"), NOW).await.unwrap();
    let details = |version: Option<i64>, letter: Option<i64>| DetailsInput {
        title: "Desenvolvedora Front-end Pleno".into(),
        company: None,
        url: None,
        applied_at: Some(NOW - DAY),
        resume_version_id: version,
        cover_letter_id: letter,
    };
    // Versão 3 é de outra vaga.
    assert!(
        store::update_details(&pool, &id, details(Some(3), None), NOW)
            .await
            .is_err()
    );
    store::update_details(&pool, &id, details(Some(1), Some(1)), NOW)
        .await
        .unwrap();
    let detail = store::get(&pool, &id, NOW).await.unwrap();
    assert_eq!(detail.resume_version_id, Some(1));
    assert_eq!(
        detail.summary.resume_version_no,
        Some(1),
        "a versão 1, não a última"
    );
    assert_eq!(detail.cover_letter_id, Some(1));
    // Versão vinculada não pode ser apagada (histórico preservado).
    assert!(sqlx::query("DELETE FROM resume_versions WHERE id = 1")
        .execute(&pool)
        .await
        .is_err());
    // Data de envio no futuro é recusada.
    let mut future = details(Some(1), None);
    future.applied_at = Some(NOW + 3 * DAY);
    assert!(store::update_details(&pool, &id, future, NOW)
        .await
        .is_err());
}

#[tokio::test]
async fn a_closed_or_archived_job_does_not_end_the_application() {
    let pool = pool().await;
    fixtures(&pool).await;
    let id = store::create(&pool, from_job("job1"), NOW).await.unwrap();
    sqlx::query("UPDATE jobs SET status = 'closed' WHERE id = 1")
        .execute(&pool)
        .await
        .unwrap();
    let list = store::list(&pool, false, NOW).await.unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].archived_at, None);
    assert!(sqlx::query("DELETE FROM jobs WHERE id = 1")
        .execute(&pool)
        .await
        .is_err());

    store::set_archived(&pool, &id, true, Some("Vaga encerrada".into()), NOW)
        .await
        .unwrap();
    assert!(store::list(&pool, false, NOW).await.unwrap().is_empty());
    let archived = store::list(&pool, true, NOW).await.unwrap();
    assert_eq!(
        archived[0].closure_reason.as_deref(),
        Some("Vaga encerrada")
    );
    store::set_archived(&pool, &id, false, None, NOW)
        .await
        .unwrap();
    assert_eq!(store::list(&pool, false, NOW).await.unwrap().len(), 1);
}

#[tokio::test]
async fn notes_and_contacts_are_kept() {
    let pool = pool().await;
    fixtures(&pool).await;
    let id = store::create(&pool, from_job("job1"), NOW).await.unwrap();
    store::add_note(&pool, &id, "Recrutadora pediu portfólio".into(), NOW)
        .await
        .unwrap();
    assert!(store::add_note(&pool, &id, "  ".into(), NOW).await.is_err());
    store::add_contact(
        &pool,
        &id,
        Contact {
            id: 0,
            name: "Ana".into(),
            role: Some("Recrutadora".into()),
            email: Some("ana@example.com".into()),
            phone: None,
            link: None,
        },
        NOW,
    )
    .await
    .unwrap();
    let detail = store::get(&pool, &id, NOW).await.unwrap();
    assert_eq!(detail.notes[0].text, "Recrutadora pediu portfólio");
    assert_eq!(detail.contacts[0].name, "Ana");
}

#[tokio::test]
async fn calendar_events_suggest_a_reminder_and_reminders_fire_once() {
    let pool = pool().await;
    fixtures(&pool).await;
    let id = store::create(&pool, from_job("job1"), NOW).await.unwrap();
    let input = |public_id: Option<String>, starts_at: i64| EventInput {
        public_id,
        application_id: Some(id.clone()),
        kind: "interview".into(),
        title: "Entrevista técnica".into(),
        starts_at,
        ends_at: Some(starts_at + 3_600_000),
        location: Some("Online".into()),
        description: None,
    };
    let event = calendar::save_event(&pool, input(None, NOW + 3 * DAY), NOW)
        .await
        .unwrap();
    let reminders = calendar::list_reminders(&pool, None, false).await.unwrap();
    assert_eq!(reminders.len(), 1);
    assert_eq!(reminders[0].due_at, NOW + 2 * DAY);
    // Mudou o horário: o lembrete acompanha, sem duplicar; o UID se mantém.
    let uid_before = calendar::list_events(&pool, None).await.unwrap()[0]
        .uid
        .clone();
    calendar::save_event(&pool, input(Some(event.clone()), NOW + 4 * DAY), NOW)
        .await
        .unwrap();
    let reminders = calendar::list_reminders(&pool, None, false).await.unwrap();
    assert_eq!(reminders.len(), 1);
    assert_eq!(reminders[0].due_at, NOW + 3 * DAY);
    let events = calendar::list_events(&pool, Some(&id)).await.unwrap();
    assert_eq!(events[0].uid, uid_before);
    assert_eq!(
        events[0].application_title.as_deref(),
        Some("Desenvolvedora Front-end Pleno")
    );

    calendar::add_reminder(&pool, Some(&id), "Mandar portfólio".into(), NOW + DAY, NOW)
        .await
        .unwrap();
    assert!(calendar::take_due_reminders(&pool, NOW)
        .await
        .unwrap()
        .is_empty());
    let due = calendar::take_due_reminders(&pool, NOW + DAY)
        .await
        .unwrap();
    assert_eq!(due, ["Mandar portfólio"]);
    assert!(calendar::take_due_reminders(&pool, NOW + DAY + 1)
        .await
        .unwrap()
        .is_empty());

    // Cancelar o compromisso descarta o lembrete sugerido e marca no .ics.
    calendar::cancel_event(&pool, &event, NOW).await.unwrap();
    assert_eq!(
        calendar::list_reminders(&pool, None, false)
            .await
            .unwrap()
            .len(),
        1
    );
    let events = calendar::list_events(&pool, None).await.unwrap();
    assert!(calendar::to_ics(&events, NOW).contains("STATUS:CANCELLED"));

    let reminder = calendar::list_reminders(&pool, None, false).await.unwrap()[0]
        .public_id
        .clone();
    calendar::set_reminder_state(&pool, &reminder, "done")
        .await
        .unwrap();
    assert!(calendar::list_reminders(&pool, None, false)
        .await
        .unwrap()
        .is_empty());
    assert!(calendar::set_reminder_state(&pool, &reminder, "sent")
        .await
        .is_err());
}

#[tokio::test]
async fn stats_count_responses_by_source_month_resume_and_role() {
    let pool = pool().await;
    fixtures(&pool).await;
    let applied = stage_id(&pool, "Candidatado").await;
    let interview = stage_id(&pool, "Entrevista").await;
    let first = store::create(&pool, from_job("job1"), NOW).await.unwrap();
    store::move_to(&pool, &first, applied, NOW).await.unwrap();
    store::move_to(&pool, &first, interview, NOW + DAY)
        .await
        .unwrap();
    let second = store::create(&pool, from_job("job2"), NOW).await.unwrap();
    store::move_to(&pool, &second, applied, NOW).await.unwrap();
    store::create(
        &pool,
        NewApplication {
            job_id: None,
            title: Some("Só interesse".into()),
            company: None,
            url: None,
            stage_id: None,
        },
        NOW,
    )
    .await
    .unwrap();

    let stats = store::stats(&pool).await.unwrap();
    assert_eq!(
        (stats.total, stats.active, stats.applied, stats.responded),
        (3, 3, 2, 1)
    );
    let remotive = stats
        .by_source
        .iter()
        .find(|b| b.key == "Remotive")
        .unwrap();
    assert_eq!((remotive.applied, remotive.responded), (1, 1));
    assert_eq!(stats.by_month[0].key, "2026-12");
    assert!(stats
        .by_role
        .iter()
        .any(|b| b.key == "desenvolvedora front-end"));
    assert!(stats
        .by_resume
        .iter()
        .any(|b| b.key == "Sem currículo vinculado" && b.applied == 2));
}

#[test]
fn role_keys_drop_seniority_and_details() {
    assert_eq!(
        store::role_key("Desenvolvedor Front-end Sênior (Remoto)"),
        "desenvolvedor front-end"
    );
    assert_eq!(
        store::role_key("Analista de Dados Jr - São Paulo"),
        "analista de dados"
    );
    assert_eq!(store::role_key("Pleno"), "outros");
}

#[test]
fn reminder_notifications_carry_only_a_count() {
    assert_eq!(super::reminder_text(0), None);
    assert_eq!(
        super::reminder_text(1).as_deref(),
        Some("1 lembrete de candidatura")
    );
    assert_eq!(
        super::reminder_text(3).as_deref(),
        Some("3 lembretes de candidaturas")
    );
}
