use reqwest::Url;
use serde::Serialize;
use sqlx::{Sqlite, Transaction};

use crate::collectors::{filter_job, CollectionResult, FilteredJob, SourceFilter};

#[derive(Debug, Default, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanCounts {
    pub inserted: u32,
    pub updated: u32,
    pub ignored: u32,
    pub location_warnings: u32,
}

pub fn canonical_job_url(value: &str) -> Option<String> {
    let mut url = Url::parse(value).ok()?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || url.username() != ""
        || url.password().is_some()
        || url.port().is_some_and(|port| !matches!(port, 80 | 443))
        || url.fragment().is_some()
    {
        return None;
    }
    let host = url.host_str()?.to_ascii_lowercase();
    let segments = url
        .path_segments()?
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>();
    let reliable_shape = match host.as_str() {
        "boards.greenhouse.io" | "job-boards.greenhouse.io" => {
            segments.len() >= 3
                && segments[1] == "jobs"
                && segments[2].bytes().all(|b| b.is_ascii_digit())
        }
        "jobs.lever.co" | "jobs.eu.lever.co" => segments.len() >= 2 && segments[1].len() >= 8,
        "jobs.ashbyhq.com" => segments.len() >= 2 && segments[1].len() >= 8,
        _ => false,
    };
    if !reliable_shape {
        return None;
    }
    let path_without_trailing_slash = url.path().trim_end_matches('/').to_owned();
    url.set_path(&path_without_trailing_slash);
    if host.as_str() == "job-boards.greenhouse.io" {
        url.set_host(Some("boards.greenhouse.io")).ok()?;
    }
    url.set_fragment(None);
    let filtered = url
        .query_pairs()
        .filter(|(key, _)| {
            let key = key.to_ascii_lowercase();
            !key.starts_with("utm_")
                && !matches!(key.as_str(), "gh_src" | "lever-source" | "source")
        })
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect::<Vec<_>>();
    url.set_query(None);
    if !filtered.is_empty() {
        url.query_pairs_mut().extend_pairs(filtered);
    }
    Some(url.to_string())
}

pub async fn persist_collection(
    transaction: &mut Transaction<'_, Sqlite>,
    source_id: i64,
    scope_revision: i64,
    source_run_id: i64,
    collection: &CollectionResult,
    filter: &SourceFilter,
    timestamp: i64,
) -> Result<ScanCounts, sqlx::Error> {
    let mut counts = ScanCounts::default();
    // "Somente Brasil (estrito)": vaga claramente de fora nem é gravada. As de
    // local indeterminado ficam guardadas, escondidas na lista.
    let brazil_only = crate::brazil::brazil_only(&mut **transaction).await;
    for job in &collection.jobs {
        let Some(filtered) = filter_job(job.clone(), filter) else {
            counts.ignored += 1;
            continue;
        };
        if brazil_only
            && crate::brazil::classify(
                filtered.job.location_text.as_deref(),
                filtered.country_code.as_deref(),
                filtered.job.description_plain.as_deref(),
            ) == crate::brazil::Scope::Outside
        {
            counts.ignored += 1;
            continue;
        }
        if filtered.location_warning {
            counts.location_warnings += 1;
        }
        match upsert_job(
            transaction,
            source_id,
            scope_revision,
            source_run_id,
            collection.complete,
            &filtered,
            timestamp,
        )
        .await?
        {
            UpsertResult::Inserted => counts.inserted += 1,
            UpsertResult::Updated => counts.updated += 1,
            UpsertResult::Ignored => counts.ignored += 1,
        }
    }
    crate::brazil::classify_pending(transaction).await?;
    Ok(counts)
}

enum UpsertResult {
    Inserted,
    Updated,
    Ignored,
}

async fn upsert_job(
    transaction: &mut Transaction<'_, Sqlite>,
    source_id: i64,
    scope_revision: i64,
    source_run_id: i64,
    complete: bool,
    filtered: &FilteredJob,
    timestamp: i64,
) -> Result<UpsertResult, sqlx::Error> {
    let job = &filtered.job;
    if !crate::collectors::is_safe_job_url(&job.original_url) {
        return Ok(UpsertResult::Ignored);
    }
    let canonical_url = canonical_job_url(&job.original_url);
    let content_hash = content_hash(
        &job.title,
        job.description_plain.as_deref(),
        job.location_text.as_deref(),
    );
    let existing = sqlx::query_as::<_, (i64, i64)>(
        "SELECT id, job_id FROM job_source_entries WHERE source_id = ? AND (external_id = ? OR original_url = ?) LIMIT 1",
    )
    .bind(source_id)
    .bind(&job.external_id)
    .bind(&job.original_url)
    .fetch_optional(&mut **transaction)
    .await?;

    if let Some((entry_id, job_id)) = existing {
        sqlx::query(
            "UPDATE jobs SET title = ?, description_plain = COALESCE(?, description_plain), seniority = COALESCE(?, seniority), workplace = COALESCE(?, workplace), employment_type = COALESCE(?, employment_type), location_text = COALESCE(?, location_text), country_code = COALESCE(?, country_code), published_at = COALESCE(?, published_at), last_seen_at = ?, content_hash = ?, status = 'active', brazil_scope = NULL, updated_at = ? WHERE id = ?",
        )
        .bind(&job.title)
        .bind(&job.description_plain)
        .bind(&filtered.seniority)
        .bind(&filtered.workplace)
        .bind(&job.employment_type)
        .bind(&job.location_text)
        .bind(&filtered.country_code)
        .bind(job.published_at)
        .bind(timestamp)
        .bind(&content_hash)
        .bind(timestamp)
        .bind(job_id)
        .execute(&mut **transaction)
        .await?;
        sqlx::query(
            "UPDATE job_source_entries SET original_url = ?, canonical_url = ?, content_hash = ?, last_seen_at = ?, missing_complete_count = 0, availability = 'available', scope_revision = ?, last_complete_run_id = CASE WHEN ? = 1 THEN ? ELSE last_complete_run_id END WHERE id = ?",
        )
        .bind(&job.original_url)
        .bind(&canonical_url)
        .bind(&content_hash)
        .bind(timestamp)
        .bind(scope_revision)
        .bind(i64::from(complete))
        .bind(source_run_id)
        .bind(entry_id)
        .execute(&mut **transaction)
        .await?;
        return Ok(UpsertResult::Updated);
    }

    let matching_job = sqlx::query_scalar::<_, i64>(
        "SELECT job_id FROM job_source_entries WHERE canonical_url = ? ORDER BY id LIMIT 1",
    )
    .bind(&canonical_url)
    .fetch_optional(&mut **transaction)
    .await?;
    let job_id = if let Some(job_id) = matching_job {
        sqlx::query(
            "UPDATE jobs SET title = ?, description_plain = COALESCE(?, description_plain), seniority = COALESCE(?, seniority), workplace = COALESCE(?, workplace), employment_type = COALESCE(?, employment_type), location_text = COALESCE(?, location_text), country_code = COALESCE(?, country_code), published_at = COALESCE(?, published_at), last_seen_at = ?, content_hash = ?, status = 'active', brazil_scope = NULL, updated_at = ? WHERE id = ?",
        )
        .bind(&job.title)
        .bind(&job.description_plain)
        .bind(&filtered.seniority)
        .bind(&filtered.workplace)
        .bind(&job.employment_type)
        .bind(&job.location_text)
        .bind(&filtered.country_code)
        .bind(job.published_at)
        .bind(timestamp)
        .bind(&content_hash)
        .bind(timestamp)
        .bind(job_id)
        .execute(&mut **transaction)
        .await?;
        job_id
    } else {
        let company_id = company_id(transaction, job.company_name.as_deref(), timestamp).await?;
        sqlx::query_scalar::<_, i64>(
            "INSERT INTO jobs (company_id, title, description_plain, seniority, workplace, employment_type, location_text, country_code, published_at, first_seen_at, last_seen_at, content_hash, status, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'active', ?, ?) RETURNING id",
        )
        .bind(company_id)
        .bind(&job.title)
        .bind(&job.description_plain)
        .bind(&filtered.seniority)
        .bind(&filtered.workplace)
        .bind(&job.employment_type)
        .bind(&job.location_text)
        .bind(&filtered.country_code)
        .bind(job.published_at)
        .bind(timestamp)
        .bind(timestamp)
        .bind(&content_hash)
        .bind(timestamp)
        .bind(timestamp)
        .fetch_one(&mut **transaction)
        .await?
    };

    sqlx::query(
        "INSERT INTO job_source_entries (job_id, source_id, external_id, original_url, canonical_url, content_hash, first_seen_at, last_seen_at, availability, scope_revision, last_complete_run_id) VALUES (?, ?, ?, ?, ?, ?, ?, ?, 'available', ?, CASE WHEN ? = 1 THEN ? ELSE NULL END)",
    )
    .bind(job_id)
    .bind(source_id)
    .bind(&job.external_id)
    .bind(&job.original_url)
    .bind(&canonical_url)
    .bind(&content_hash)
    .bind(timestamp)
    .bind(timestamp)
    .bind(scope_revision)
    .bind(i64::from(complete))
    .bind(source_run_id)
    .execute(&mut **transaction)
    .await?;
    if matching_job.is_some() {
        Ok(UpsertResult::Updated)
    } else {
        Ok(UpsertResult::Inserted)
    }
}

/// Empresa informada pela fonte (APIs públicas trazem o nome; boards de
/// empresa mostram o nome da própria fonte). Reaproveita pelo nome normalizado.
async fn company_id(
    transaction: &mut Transaction<'_, Sqlite>,
    name: Option<&str>,
    timestamp: i64,
) -> Result<Option<i64>, sqlx::Error> {
    let Some(name) = name.map(str::trim).filter(|name| !name.is_empty()) else {
        return Ok(None);
    };
    let key = crate::matching::text::fold(name)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if let Some(id) = sqlx::query_scalar::<_, i64>(
        "SELECT id FROM companies WHERE normalized_name = ? ORDER BY canonical_domain IS NOT NULL, id LIMIT 1",
    )
    .bind(&key)
    .fetch_optional(&mut **transaction)
    .await?
    {
        return Ok(Some(id));
    }
    sqlx::query_scalar(
        "INSERT INTO companies (name, normalized_name, created_at, updated_at) VALUES (?, ?, ?, ?) RETURNING id",
    )
    .bind(name)
    .bind(&key)
    .bind(timestamp)
    .bind(timestamp)
    .fetch_one(&mut **transaction)
    .await
    .map(Some)
}

fn content_hash(title: &str, description: Option<&str>, location: Option<&str>) -> String {
    let mut hash = 0xcbf29ce484222325_u64;
    for byte in title
        .bytes()
        .chain([0])
        .chain(description.unwrap_or_default().bytes())
        .chain([0])
        .chain(location.unwrap_or_default().bytes())
    {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("fnv1a64:{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collectors::CollectedJob;
    use sqlx::{sqlite::SqlitePoolOptions, Sqlite};

    fn filter() -> SourceFilter {
        SourceFilter {
            desired_roles: vec!["software engineer".into()],
            seniorities: vec!["senior".into()],
            region: "florianopolis".into(),
            remote_brazil: true,
        }
    }

    fn job(url: &str) -> CollectedJob {
        CollectedJob {
            external_id: "31".into(),
            title: "Senior Software Engineer".into(),
            original_url: url.into(),
            description_plain: Some("Rust, distributed systems".into()),
            location_text: Some("Remote, Brazil".into()),
            country_code: Some("BR".into()),
            workplace_type: Some("Remote".into()),
            employment_type: None,
            published_at: None,
            company_name: None,
        }
    }

    #[test]
    fn canonicalization_removes_known_tracking_but_keeps_meaningful_parameters() {
        assert_eq!(
            canonical_job_url(
                "https://boards.greenhouse.io/acme/jobs/31?utm_source=x&gh_src=abc&lang=pt"
            ),
            Some("https://boards.greenhouse.io/acme/jobs/31?lang=pt".into())
        );
        assert_eq!(canonical_job_url("https://example.com/acme/jobs/31"), None);
        assert_eq!(canonical_job_url("file:///tmp/job"), None);
        assert_eq!(
            canonical_job_url("https://job-boards.greenhouse.io/acme/jobs/31/"),
            Some("https://boards.greenhouse.io/acme/jobs/31".into())
        );
        assert_eq!(
            canonical_job_url("https://jobs.eu.lever.co/acme/10000000-0000-0000-0000-000000000031"),
            Some("https://jobs.eu.lever.co/acme/10000000-0000-0000-0000-000000000031".into())
        );
        assert_eq!(
            canonical_job_url("https://jobs.lever.co/acme/10000000-0000-0000-0000-000000000031"),
            Some("https://jobs.lever.co/acme/10000000-0000-0000-0000-000000000031".into())
        );
    }

    #[tokio::test]
    async fn repeated_source_collection_updates_once_and_keeps_a_single_job() {
        let pool = test_database().await;
        let source_id = add_source(&pool, "acme").await;
        let result = CollectionResult {
            jobs: vec![job(
                "https://boards.greenhouse.io/acme/jobs/31?utm_source=first",
            )],
            complete: true,
            pages_scanned: 1,
        };
        for expected in [UpsertResult::Inserted, UpsertResult::Updated] {
            let mut tx = pool.begin().await.expect("transaction");
            let counts = persist_collection(&mut tx, source_id, 1, 1, &result, &filter(), 100)
                .await
                .expect("persist");
            tx.commit().await.expect("commit");
            match expected {
                UpsertResult::Inserted => assert_eq!(counts.inserted, 1),
                UpsertResult::Updated => assert_eq!(counts.updated, 1),
                UpsertResult::Ignored => unreachable!(),
            }
        }
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM jobs")
            .fetch_one(&pool)
            .await
            .expect("job count");
        assert_eq!(count, 1);
        pool.close().await;
    }

    #[tokio::test]
    async fn same_canonical_job_from_two_boards_shares_one_job_and_keeps_both_origins() {
        let pool = test_database().await;
        let greenhouse_id = add_source(&pool, "acme").await;
        let lever_id = add_source(&pool, "another-board").await;
        assert_ne!(greenhouse_id, lever_id);
        let result = CollectionResult {
            jobs: vec![job(
                "https://boards.greenhouse.io/acme/jobs/31?utm_source=lever",
            )],
            complete: true,
            pages_scanned: 1,
        };

        for source_id in [greenhouse_id, lever_id] {
            let mut tx = pool.begin().await.expect("transaction");
            let counts = persist_collection(&mut tx, source_id, 1, 1, &result, &filter(), 100)
                .await
                .expect("persist shared canonical job");
            assert_eq!(counts.ignored, 0);
            tx.commit().await.expect("commit");
            let origins_for_source: i64 =
                sqlx::query_scalar("SELECT COUNT(*) FROM job_source_entries WHERE source_id = ?")
                    .bind(source_id)
                    .fetch_one(&pool)
                    .await
                    .expect("origins for source");
            assert_eq!(origins_for_source, 1, "source ID {source_id}");
        }

        let job_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM jobs")
            .fetch_one(&pool)
            .await
            .expect("job count");
        let origin_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM job_source_entries")
            .fetch_one(&pool)
            .await
            .expect("origin count");
        let distinct_jobs: i64 =
            sqlx::query_scalar("SELECT COUNT(DISTINCT job_id) FROM job_source_entries")
                .fetch_one(&pool)
                .await
                .expect("distinct linked jobs");
        assert_eq!(job_count, 1);
        assert_eq!(origin_count, 2, "source IDs: {greenhouse_id}, {lever_id}");
        assert_eq!(distinct_jobs, 1);
        pool.close().await;
    }

    #[tokio::test]
    async fn lever_eu_and_global_postings_remain_distinct_jobs() {
        let pool = test_database().await;
        let global_source: i64 = sqlx::query_scalar(
            "INSERT INTO job_sources (name, url, adapter, created_at, updated_at) VALUES ('Lever global', 'https://jobs.lever.co/acme', 'lever', 1, 1) RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .expect("global Lever source");
        let eu_source: i64 = sqlx::query_scalar(
            "INSERT INTO job_sources (name, url, adapter, created_at, updated_at) VALUES ('Lever EU', 'https://jobs.eu.lever.co/acme', 'lever', 1, 1) RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .expect("EU Lever source");
        let urls = [
            "https://jobs.lever.co/acme/10000000-0000-0000-0000-000000000031",
            "https://jobs.eu.lever.co/acme/10000000-0000-0000-0000-000000000031",
        ];

        for (source_id, url) in [global_source, eu_source].into_iter().zip(urls) {
            let result = CollectionResult {
                jobs: vec![job(url)],
                complete: true,
                pages_scanned: 1,
            };
            let mut tx = pool.begin().await.expect("transaction");
            let counts = persist_collection(&mut tx, source_id, 1, 1, &result, &filter(), 100)
                .await
                .expect("persist Lever posting");
            tx.commit().await.expect("commit");
            assert_eq!(counts.inserted, 1);
        }

        let job_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM jobs")
            .fetch_one(&pool)
            .await
            .expect("job count");
        let origin_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM job_source_entries")
            .fetch_one(&pool)
            .await
            .expect("origin count");
        assert_eq!(job_count, 2);
        assert_eq!(origin_count, 2);
        pool.close().await;
    }

    #[tokio::test]
    async fn safe_noncanonical_posting_is_persisted_by_source_and_external_id() {
        let pool = test_database().await;
        let source_id = add_source(&pool, "acme").await;
        let url = "https://job-boards.greenhouse.io/acme/jobs/role-key?gh_src=legacy";
        assert!(crate::collectors::is_safe_job_url(url));
        assert_eq!(canonical_job_url(url), None);
        let result = CollectionResult {
            jobs: vec![job(url)],
            complete: true,
            pages_scanned: 1,
        };
        let mut tx = pool.begin().await.expect("transaction");
        let counts = persist_collection(&mut tx, source_id, 1, 9, &result, &filter(), 100)
            .await
            .expect("persist on source identity fallback");
        tx.commit().await.expect("commit");
        assert_eq!(counts.inserted, 1);
        let rows: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM job_source_entries WHERE source_id = ? AND external_id = '31'",
        )
        .bind(source_id)
        .fetch_one(&pool)
        .await
        .expect("source identity");
        assert_eq!(rows, 1);
        pool.close().await;
    }

    #[tokio::test]
    async fn adapter_board_identity_is_unique_after_canonicalization() {
        let pool = test_database().await;
        add_source(&pool, "vtex").await;
        let duplicate = sqlx::query(
            "INSERT INTO job_sources (name, url, adapter, created_at, updated_at) VALUES ('VTEX alias', 'https://boards.greenhouse.io/vtex', 'greenhouse', 1, 1)",
        )
        .execute(&pool)
        .await;
        assert!(duplicate.is_err());
        pool.close().await;
    }

    #[tokio::test]
    async fn unsafe_posting_url_is_rejected_even_when_external_id_is_present() {
        let pool = test_database().await;
        let source_id = add_source(&pool, "acme").await;
        let result = CollectionResult {
            jobs: vec![job("https://127.0.0.1/acme/jobs/31")],
            complete: true,
            pages_scanned: 1,
        };
        let mut tx = pool.begin().await.expect("transaction");
        let counts = persist_collection(&mut tx, source_id, 1, 9, &result, &filter(), 100)
            .await
            .expect("safe ignore");
        tx.commit().await.expect("commit");
        assert_eq!(counts.ignored, 1);
        let jobs: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM jobs")
            .fetch_one(&pool)
            .await
            .expect("job count");
        assert_eq!(jobs, 0);
        pool.close().await;
    }

    #[tokio::test]
    async fn rejected_filter_does_not_create_job() {
        let pool = test_database().await;
        let source_id = add_source(&pool, "acme").await;
        let mut mismatched = job("https://boards.greenhouse.io/acme/jobs/31");
        mismatched.title = "Product Designer".into();
        let result = CollectionResult {
            jobs: vec![mismatched],
            complete: false,
            pages_scanned: 1,
        };
        let mut tx = pool.begin().await.expect("transaction");
        let counts = persist_collection(&mut tx, source_id, 1, 1, &result, &filter(), 100)
            .await
            .expect("persist");
        tx.commit().await.expect("commit");
        assert_eq!(counts.ignored, 1);
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM jobs")
            .fetch_one(&pool)
            .await
            .expect("job count");
        assert_eq!(count, 0);
        pool.close().await;
    }

    #[tokio::test]
    async fn partial_collection_never_marks_entry_as_seen_in_a_complete_run() {
        let pool = test_database().await;
        let source_id = add_source(&pool, "acme").await;
        let result = CollectionResult {
            jobs: vec![job("https://boards.greenhouse.io/acme/jobs/31")],
            complete: false,
            pages_scanned: 1,
        };
        let mut tx = pool.begin().await.expect("transaction");
        persist_collection(&mut tx, source_id, 1, 42, &result, &filter(), 100)
            .await
            .expect("persist partial collection");
        tx.commit().await.expect("commit");
        let last_complete: Option<i64> = sqlx::query_scalar(
            "SELECT last_complete_run_id FROM job_source_entries WHERE source_id = ?",
        )
        .bind(source_id)
        .fetch_one(&pool)
        .await
        .expect("entry");
        assert_eq!(last_complete, None);
        pool.close().await;
    }

    #[tokio::test]
    async fn persistence_failure_rolls_back_the_whole_collection_transaction() {
        let pool = test_database().await;
        let source_id = add_source(&pool, "acme").await;
        sqlx::query("CREATE TRIGGER reject_source_entry BEFORE INSERT ON job_source_entries BEGIN SELECT RAISE(ABORT, 'fixture failure'); END")
            .execute(&pool)
            .await
            .expect("install failure trigger");
        let result = CollectionResult {
            jobs: vec![job("https://boards.greenhouse.io/acme/jobs/31")],
            complete: true,
            pages_scanned: 1,
        };
        let mut tx = pool.begin().await.expect("transaction");
        assert!(
            persist_collection(&mut tx, source_id, 1, 42, &result, &filter(), 100)
                .await
                .is_err()
        );
        tx.rollback().await.expect("rollback");
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM jobs")
            .fetch_one(&pool)
            .await
            .expect("job count");
        assert_eq!(count, 0);
        pool.close().await;
    }

    async fn test_database() -> sqlx::SqlitePool {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("database");
        sqlx::migrate!("./migrations")
            .run(&pool)
            .await
            .expect("migrations");
        pool
    }

    async fn add_source(pool: &sqlx::SqlitePool, token: &str) -> i64 {
        sqlx::query_scalar::<Sqlite, i64>("INSERT INTO job_sources (name, url, adapter, created_at, updated_at) VALUES (?, ?, 'greenhouse', 1, 1) RETURNING id")
            .bind(token).bind(format!("https://boards.greenhouse.io/{token}"))
            .fetch_one(pool).await.expect("source")
    }
}
