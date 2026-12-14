//! Agenda interna, lembretes e exportação .ics (RFC 5545), sem integração
//! obrigatória com nenhum serviço de calendário.

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use super::store::clean;
use super::AppError;

/// Lembrete sugerido antes de um compromisso.
pub const EVENT_REMINDER_MS: i64 = 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct CalendarEvent {
    pub public_id: String,
    pub application_id: Option<String>,
    pub application_title: Option<String>,
    pub company: Option<String>,
    pub kind: String,
    pub title: String,
    pub starts_at: i64,
    pub ends_at: Option<i64>,
    pub location: Option<String>,
    pub description: Option<String>,
    pub uid: String,
    pub cancelled_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    pub public_id: String,
    pub application_id: Option<String>,
    pub title: String,
    pub due_at: i64,
    pub state: String,
    pub origin: String,
    pub delivered_at: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventInput {
    pub public_id: Option<String>,
    pub application_id: Option<String>,
    pub kind: String,
    pub title: String,
    pub starts_at: i64,
    pub ends_at: Option<i64>,
    pub location: Option<String>,
    pub description: Option<String>,
}

const EVENT_SQL: &str = "SELECT e.public_id, a.public_id AS application_id,
        a.title_snapshot AS application_title, a.company_snapshot AS company,
        e.kind, e.title, e.starts_at, e.ends_at, e.location, e.description, e.uid, e.cancelled_at
    FROM calendar_events e LEFT JOIN applications a ON a.id = e.application_id";

pub async fn list_events(
    pool: &SqlitePool,
    application: Option<&str>,
) -> Result<Vec<CalendarEvent>, AppError> {
    let sql =
        format!("{EVENT_SQL} WHERE (? IS NULL OR a.public_id = ?) ORDER BY e.starts_at LIMIT 2000");
    Ok(sqlx::query_as(&sql)
        .bind(application)
        .bind(application)
        .fetch_all(pool)
        .await?)
}

pub async fn list_reminders(
    pool: &SqlitePool,
    application: Option<&str>,
    include_closed: bool,
) -> Result<Vec<Reminder>, AppError> {
    Ok(sqlx::query_as(
        "SELECT r.public_id, a.public_id AS application_id, r.title, r.due_at, r.state, r.origin, r.delivered_at
         FROM reminders r LEFT JOIN applications a ON a.id = r.application_id
         WHERE (? IS NULL OR a.public_id = ?) AND (? = 1 OR r.state = 'pending')
         ORDER BY r.due_at LIMIT 2000",
    )
    .bind(application)
    .bind(application)
    .bind(include_closed)
    .fetch_all(pool)
    .await?)
}

async fn application_id(
    pool: &SqlitePool,
    public_id: Option<&str>,
) -> Result<Option<i64>, AppError> {
    match public_id {
        None => Ok(None),
        Some(id) => sqlx::query_scalar("SELECT id FROM applications WHERE public_id = ?")
            .bind(id)
            .fetch_optional(pool)
            .await?
            .map(Some)
            .ok_or_else(AppError::not_found),
    }
}

pub async fn save_event(
    pool: &SqlitePool,
    input: EventInput,
    now: i64,
) -> Result<String, AppError> {
    if !matches!(
        input.kind.as_str(),
        "interview" | "test" | "deadline" | "other"
    ) {
        return Err(AppError::invalid("Tipo de compromisso desconhecido."));
    }
    let title = clean(Some(input.title), 200)
        .ok_or_else(|| AppError::invalid("Dê um título ao compromisso."))?;
    if input.starts_at <= 0 || input.ends_at.is_some_and(|end| end < input.starts_at) {
        return Err(AppError::invalid("O fim precisa ser depois do início."));
    }
    let app_id = application_id(pool, input.application_id.as_deref()).await?;
    let location = clean(input.location, 300);
    let description = clean(input.description, 4_000);
    let mut tx = pool.begin().await?;
    let (event_id, public_id, uid): (i64, String, String) = match input.public_id {
        Some(public_id) => {
            let row: (i64, String, String) = sqlx::query_as(
                "UPDATE calendar_events SET application_id = ?, kind = ?, title = ?, starts_at = ?, ends_at = ?, location = ?, description = ?, updated_at = ?
                 WHERE public_id = ? RETURNING id, public_id, uid",
            )
            .bind(app_id)
            .bind(&input.kind)
            .bind(&title)
            .bind(input.starts_at)
            .bind(input.ends_at)
            .bind(&location)
            .bind(&description)
            .bind(now)
            .bind(&public_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(AppError::not_found)?;
            row
        }
        None => {
            sqlx::query_as(
                "INSERT INTO calendar_events (application_id, kind, title, starts_at, ends_at, location, description, uid, created_at, updated_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?, lower(hex(randomblob(16))) || '@scout.local', ?, ?) RETURNING id, public_id, uid",
            )
            .bind(app_id)
            .bind(&input.kind)
            .bind(&title)
            .bind(input.starts_at)
            .bind(input.ends_at)
            .bind(&location)
            .bind(&description)
            .bind(now)
            .bind(now)
            .fetch_one(&mut *tx)
            .await?
        }
    };
    // Lembrete sugerido 24 h antes; acompanha mudanças de horário enquanto
    // não foi entregue nem resolvido.
    let due = input.starts_at - EVENT_REMINDER_MS;
    let key = format!("event:{uid}");
    if due > now {
        sqlx::query(
            "INSERT INTO reminders (application_id, calendar_event_id, title, due_at, origin, dedup_key, created_at)
             VALUES (?, ?, ?, ?, 'suggested', ?, ?)
             ON CONFLICT(dedup_key) DO UPDATE SET due_at = excluded.due_at, title = excluded.title
             WHERE reminders.state = 'pending' AND reminders.delivered_at IS NULL",
        )
        .bind(app_id)
        .bind(event_id)
        .bind(format!("Amanhã: {title}"))
        .bind(due)
        .bind(&key)
        .bind(now)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(public_id)
}

pub async fn cancel_event(pool: &SqlitePool, public_id: &str, now: i64) -> Result<(), AppError> {
    let mut tx = pool.begin().await?;
    let uid: String = sqlx::query_scalar(
        "UPDATE calendar_events SET cancelled_at = COALESCE(cancelled_at, ?), updated_at = ? WHERE public_id = ? RETURNING uid",
    )
    .bind(now)
    .bind(now)
    .bind(public_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(AppError::not_found)?;
    sqlx::query(
        "UPDATE reminders SET state = 'dismissed' WHERE dedup_key = ? AND state = 'pending'",
    )
    .bind(format!("event:{uid}"))
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn add_reminder(
    pool: &SqlitePool,
    application: Option<&str>,
    title: String,
    due_at: i64,
    now: i64,
) -> Result<(), AppError> {
    let title = clean(Some(title), 200).ok_or_else(|| AppError::invalid("Escreva o lembrete."))?;
    if due_at <= 0 {
        return Err(AppError::invalid("Escolha data e hora do lembrete."));
    }
    let app_id = application_id(pool, application).await?;
    sqlx::query(
        "INSERT INTO reminders (application_id, title, due_at, origin, created_at) VALUES (?, ?, ?, 'manual', ?)",
    )
    .bind(app_id)
    .bind(title)
    .bind(due_at)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn set_reminder_state(
    pool: &SqlitePool,
    public_id: &str,
    state: &str,
) -> Result<(), AppError> {
    if !matches!(state, "pending" | "done" | "dismissed") {
        return Err(AppError::invalid("Estado de lembrete desconhecido."));
    }
    let changed = sqlx::query("UPDATE reminders SET state = ? WHERE public_id = ?")
        .bind(state)
        .bind(public_id)
        .execute(pool)
        .await?
        .rows_affected();
    if changed == 0 {
        return Err(AppError::not_found());
    }
    Ok(())
}

/// Lembretes vencidos e ainda não avisados: marca como avisados e devolve os
/// títulos. Idempotente (cada lembrete é avisado uma vez).
pub async fn take_due_reminders(pool: &SqlitePool, now: i64) -> Result<Vec<String>, AppError> {
    Ok(sqlx::query_scalar(
        "UPDATE reminders SET delivered_at = ? WHERE state = 'pending' AND delivered_at IS NULL AND due_at <= ? RETURNING title",
    )
    .bind(now)
    .bind(now)
    .fetch_all(pool)
    .await?)
}

// --------------------------------------------------------------------- ICS

fn ics_escape(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace("\r\n", "\\n")
        .replace(['\n', '\r'], "\\n")
}

/// Dobra linhas em 75 octetos sem partir caracteres UTF-8 (RFC 5545 3.1).
fn fold(line: &str) -> String {
    let mut out = String::new();
    let mut width = 0;
    for ch in line.chars() {
        let size = ch.len_utf8();
        if width + size > 75 {
            out.push_str("\r\n ");
            width = 1;
        }
        out.push(ch);
        width += size;
    }
    out.push_str("\r\n");
    out
}

fn utc(ms: i64) -> String {
    time::OffsetDateTime::from_unix_timestamp(ms.div_euclid(1000))
        .map(|date| {
            format!(
                "{:04}{:02}{:02}T{:02}{:02}{:02}Z",
                date.year(),
                u8::from(date.month()),
                date.day(),
                date.hour(),
                date.minute(),
                date.second()
            )
        })
        .unwrap_or_else(|_| "19700101T000000Z".into())
}

pub fn to_ics(events: &[CalendarEvent], now: i64) -> String {
    let mut out = String::new();
    for line in [
        "BEGIN:VCALENDAR",
        "VERSION:2.0",
        "PRODID:-//Scout//Agenda local//PT-BR",
        "CALSCALE:GREGORIAN",
        "METHOD:PUBLISH",
    ] {
        out.push_str(&fold(line));
    }
    for event in events {
        let end = event.ends_at.unwrap_or(event.starts_at + 60 * 60 * 1000);
        let mut lines = vec![
            "BEGIN:VEVENT".to_owned(),
            format!("UID:{}", ics_escape(&event.uid)),
            format!("DTSTAMP:{}", utc(now)),
            format!("DTSTART:{}", utc(event.starts_at)),
            format!("DTEND:{}", utc(end)),
            format!("SUMMARY:{}", ics_escape(&event.title)),
        ];
        if event.cancelled_at.is_some() {
            lines.push("STATUS:CANCELLED".into());
        }
        if let Some(location) = &event.location {
            lines.push(format!("LOCATION:{}", ics_escape(location)));
        }
        let mut description = Vec::new();
        if let Some(title) = &event.application_title {
            let company = event
                .company
                .as_deref()
                .map(|c| format!(" · {c}"))
                .unwrap_or_default();
            description.push(format!("Candidatura: {title}{company}"));
        }
        if let Some(text) = &event.description {
            description.push(text.clone());
        }
        if !description.is_empty() {
            lines.push(format!(
                "DESCRIPTION:{}",
                ics_escape(&description.join("\n"))
            ));
        }
        lines.push("END:VEVENT".into());
        for line in lines {
            out.push_str(&fold(&line));
        }
    }
    out.push_str(&fold("END:VCALENDAR"));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(title: &str) -> CalendarEvent {
        CalendarEvent {
            public_id: "p".into(),
            application_id: Some("a".into()),
            application_title: Some("Dev, Front-end".into()),
            company: Some("Acme; Ltda".into()),
            kind: "interview".into(),
            title: title.into(),
            starts_at: 1_797_000_000_000,
            ends_at: None,
            location: Some("Online".into()),
            description: Some("Levar portfólio\nsegunda linha".into()),
            uid: "abc@scout.local".into(),
            cancelled_at: None,
        }
    }

    #[test]
    fn ics_is_escaped_folded_and_in_utc() {
        let long =
            "Entrevista técnica com a equipe de plataforma e o time de produto, rodada final";
        let ics = to_ics(&[sample(long)], 1_797_000_000_000);
        assert!(ics.starts_with("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n"));
        assert!(ics.ends_with("END:VCALENDAR\r\n"));
        assert!(ics.contains("UID:abc@scout.local\r\n"));
        assert!(ics.contains("DTSTART:20261211T144000Z\r\n"));
        assert!(ics.contains("DTEND:20261211T154000Z\r\n"));
        assert!(ics.replace("\r\n ", "").contains(
            "Candidatura: Dev\\, Front-end · Acme\\; Ltda\\nLevar portfólio\\nsegunda linha"
        ));
        for line in ics.split("\r\n") {
            assert!(line.len() <= 75, "linha longa: {line}");
        }
        assert!(ics.contains("\r\n "), "linha dobrada");
        let mut cancelled = sample("x");
        cancelled.cancelled_at = Some(1);
        assert!(to_ics(&[cancelled], 0).contains("STATUS:CANCELLED"));
    }
}
