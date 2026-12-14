//! Lista de vagas: corte de compatibilidade, contagem de ocultas e ordem.

use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::SqlitePool;

use super::{count_hidden, query_jobs, HiddenJobs, JobFilters, JobSort};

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

/// (id, título, empresa, descoberta, nota, cobertura, incompleta, elegibilidade)
async fn job(
    pool: &SqlitePool,
    id: i64,
    company: &str,
    seen: i64,
    score: Option<(Option<i64>, i64, bool, &str)>,
) {
    sqlx::query("INSERT OR IGNORE INTO companies (name, normalized_name, created_at, updated_at) VALUES (?, lower(?), 1, 1)")
        .bind(company)
        .bind(company)
        .execute(pool)
        .await
        .expect("company");
    sqlx::query("INSERT INTO jobs (id, public_id, title, company_id, first_seen_at, last_seen_at, content_hash, created_at, updated_at) VALUES (?, ?, ?, (SELECT id FROM companies WHERE name = ?), ?, ?, 'h', 1, 1)")
        .bind(id)
        .bind(format!("j{id}"))
        .bind(format!("Vaga {id}"))
        .bind(company)
        .bind(seen)
        .bind(seen)
        .execute(pool)
        .await
        .expect("job");
    if let Some((score, coverage, incomplete, eligibility)) = score {
        sqlx::query("INSERT INTO job_matches (job_id, match_key, score, coverage, eligibility, incomplete, result_json, computed_at) VALUES (?, 'k', ?, ?, ?, ?, '{}', 1)")
            .bind(id)
            .bind(score)
            .bind(coverage)
            .bind(eligibility)
            .bind(incomplete)
            .execute(pool)
            .await
            .expect("match");
    }
}

async fn fixtures(pool: &SqlitePool) {
    job(pool, 1, "Beta", 10, Some((Some(90), 80, false, "eligible"))).await;
    job(pool, 2, "Alfa", 20, Some((Some(60), 80, false, "eligible"))).await;
    // Análise incompleta com nota baixa: antes aparecia mesmo com corte.
    job(pool, 3, "Gama", 30, Some((Some(20), 30, true, "unknown"))).await;
    job(
        pool,
        4,
        "Delta",
        40,
        Some((Some(95), 90, false, "ineligible")),
    )
    .await;
    // Sem nota calculada.
    job(pool, 5, "Epsilon", 50, Some((None, 0, true, "unknown"))).await;
    job(pool, 6, "Zeta", 60, None).await;
}

fn ids(items: &[super::JobListItem]) -> Vec<String> {
    items.iter().map(|item| item.public_id.clone()).collect()
}

#[tokio::test]
async fn the_minimum_score_is_always_respected_and_hidden_jobs_are_counted() {
    let pool = pool().await;
    fixtures(&pool).await;
    let filters = JobFilters {
        min_score: 50,
        ..JobFilters::default()
    };
    let shown = query_jobs(&pool, &filters, JobSort::ScoreDesc, 0)
        .await
        .unwrap();
    assert_eq!(ids(&shown), ["j1", "j2"]);
    assert!(shown.iter().all(|job| job.match_score.unwrap_or(0) >= 50));
    let hidden = count_hidden(&pool, &filters).await.unwrap();
    assert_eq!(
        hidden,
        HiddenJobs {
            hidden: 4,
            incomplete: 3,
            outside_brazil: 0
        }
    );

    let all = JobFilters::default();
    assert_eq!(
        query_jobs(&pool, &all, JobSort::Recent, 0)
            .await
            .unwrap()
            .len(),
        6
    );
    assert_eq!(
        count_hidden(&pool, &all).await.unwrap(),
        HiddenJobs::default()
    );
}

#[tokio::test]
async fn sort_orders_are_stable() {
    let pool = pool().await;
    fixtures(&pool).await;
    let all = JobFilters::default();
    let order = |sort| {
        let pool = pool.clone();
        let all = all.clone();
        async move { ids(&query_jobs(&pool, &all, sort, 0).await.unwrap()) }
    };
    assert_eq!(
        order(JobSort::ScoreDesc).await,
        ["j4", "j1", "j2", "j3", "j6", "j5"]
    );
    assert_eq!(
        order(JobSort::ScoreAsc).await,
        ["j3", "j2", "j1", "j4", "j6", "j5"]
    );
    assert_eq!(
        order(JobSort::Recent).await,
        ["j6", "j5", "j4", "j3", "j2", "j1"]
    );
    assert_eq!(
        order(JobSort::Company).await,
        ["j2", "j1", "j4", "j5", "j3", "j6"]
    );
}

#[tokio::test]
async fn brazil_only_hides_jobs_from_abroad_and_counts_them() {
    let pool = pool().await;
    for id in 1..=4 {
        job(
            &pool,
            id,
            "Acme",
            id,
            Some((Some(80), 100, false, "eligible")),
        )
        .await;
    }
    for (id, scope) in [(1, "br"), (2, "outside"), (3, "unknown"), (4, "outside")] {
        sqlx::query("UPDATE jobs SET brazil_scope = ? WHERE id = ?")
            .bind(scope)
            .bind(id)
            .execute(&pool)
            .await
            .unwrap();
    }
    // Vaga importada à mão aparece mesmo sem ser classificada como Brasil.
    sqlx::query("INSERT INTO manual_job_entries (job_id, origin, url, imported_at) VALUES (4, 'url', 'https://example.com/vaga', 1)")
        .execute(&pool)
        .await
        .unwrap();

    let strict = JobFilters {
        brazil_only: true,
        ..JobFilters::default()
    };
    let shown = query_jobs(&pool, &strict, JobSort::Recent, 0)
        .await
        .unwrap();
    assert_eq!(ids(&shown), ["j4", "j1"]);
    let hidden = count_hidden(&pool, &strict).await.unwrap();
    assert_eq!(hidden.outside_brazil, 2);

    let all = JobFilters::default();
    assert_eq!(
        query_jobs(&pool, &all, JobSort::Recent, 0)
            .await
            .unwrap()
            .len(),
        4
    );
}

#[tokio::test]
async fn the_list_brings_why_the_analysis_is_incomplete() {
    let pool = pool().await;
    fixtures(&pool).await;
    sqlx::query("UPDATE job_matches SET result_json = ? WHERE job_id = 3")
        .bind(
            r#"{"missingInJob":["A vaga não informa a senioridade"],"missingInProfile":["Você não informou cargos-alvo"],"evaluatedCriteria":3,"totalCriteria":7}"#,
        )
        .execute(&pool)
        .await
        .expect("result");
    let all = JobFilters::default();
    let jobs = query_jobs(&pool, &all, JobSort::Recent, 0).await.unwrap();
    let gama = jobs.iter().find(|job| job.public_id == "j3").expect("j3");
    assert!(gama.match_incomplete);
    assert_eq!(
        gama.match_missing_in_job,
        ["A vaga não informa a senioridade"]
    );
    assert_eq!(
        gama.match_missing_in_profile,
        ["Você não informou cargos-alvo"]
    );
    assert_eq!(
        (gama.match_evaluated_criteria, gama.match_total_criteria),
        (Some(3), Some(7))
    );
    // Resultado antigo (sem os campos) e vaga sem cálculo: listas vazias.
    let epsilon = jobs.iter().find(|job| job.public_id == "j5").expect("j5");
    assert!(epsilon.match_missing_in_job.is_empty());
    assert_eq!(epsilon.match_total_criteria, None);
    let zeta = jobs.iter().find(|job| job.public_id == "j6").expect("j6");
    assert!(zeta.match_missing_in_profile.is_empty());
}
