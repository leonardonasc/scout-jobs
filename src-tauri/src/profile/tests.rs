//! Testes de integração do perfil sobre SQLite em memória com as migrations reais.

use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::SqlitePool;

use super::domain::*;
use super::repository::{self, RepositoryError};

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

async fn load(pool: &SqlitePool) -> ProfileDocument {
    let mut conn = pool.acquire().await.expect("connection");
    repository::load_profile(&mut conn).await.expect("load")
}

async fn save(
    pool: &SqlitePool,
    expected: i64,
    section: ProfileSection,
) -> Result<i64, RepositoryError> {
    let section = validate_section(section).expect("valid section");
    let mut tx = pool.begin().await.expect("tx");
    let revision = repository::save_section(&mut tx, expected, &section, 1_000).await?;
    tx.commit().await.expect("commit");
    Ok(revision)
}

fn experience(company: &str, stacks: &[&str]) -> Experience {
    Experience {
        company: company.into(),
        role: "Desenvolvedor".into(),
        start_date: "2021-01".into(),
        end_date: Some("2022-06".into()),
        stacks: stacks.iter().map(|s| s.to_string()).collect(),
        achievements: vec!["Reduziu o tempo de build".into()],
        ..Experience::default()
    }
}

#[tokio::test]
async fn migration_creates_profile_schema_with_valid_foreign_keys() {
    let pool = pool().await;
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("repeat migration");
    let epoch: String =
        sqlx::query_scalar("SELECT value FROM app_metadata WHERE key = 'schema_epoch'")
            .fetch_one(&pool)
            .await
            .expect("epoch");
    assert_eq!(epoch, "4");
    for table in [
        "profiles",
        "skills",
        "career_directions",
        "job_preferences",
        "experiences",
        "experience_skills",
        "projects",
        "project_skills",
        "educations",
        "certifications",
        "languages",
        "profile_skills",
        "skill_evidence",
    ] {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?)",
        )
        .bind(table)
        .fetch_one(&pool)
        .await
        .expect("table lookup");
        assert!(exists, "missing table {table}");
    }
    let violations: Vec<(String,)> = sqlx::query_as("PRAGMA foreign_key_check")
        .fetch_all(&pool)
        .await
        .expect("fk check");
    assert!(violations.is_empty());
}

#[tokio::test]
async fn schema_constraints_reject_invalid_rows_and_second_profile() {
    let pool = pool().await;
    let mut tx = pool.begin().await.expect("tx");
    repository::save_basics(&mut tx, 0, &ProfileBasics::default(), 1)
        .await
        .expect("create profile");
    tx.commit().await.expect("commit");

    let second = sqlx::query(
        "INSERT INTO profiles (id, revision, created_at, updated_at) VALUES (2, 1, 0, 0)",
    )
    .execute(&pool)
    .await;
    assert!(second.is_err(), "singleton profile");

    let reversed = sqlx::query(
        "INSERT INTO experiences (profile_id, company, role, start_date, end_date, sort_order, created_at, updated_at) VALUES (1, 'A', 'B', '2023-05', '2023-01', 0, 0, 0)",
    )
    .execute(&pool)
    .await;
    assert!(reversed.is_err(), "end before start");

    let bad_visibility = sqlx::query(
        "INSERT INTO languages (profile_id, language, normalized_key, level, visibility, sort_order, created_at, updated_at) VALUES (1, 'X', 'x', 'basic', 'public', 0, 0, 0)",
    )
    .execute(&pool)
    .await;
    assert!(bad_visibility.is_err(), "visibility enum");

    let salary = sqlx::query(
        "INSERT INTO job_preferences (profile_id, salary_min, salary_max, salary_currency, salary_period, updated_at) VALUES (1, 10, 5, 'BRL', 'month', 0)",
    )
    .execute(&pool)
    .await;
    assert!(salary.is_err(), "salary range");
}

#[tokio::test]
async fn empty_profile_then_basics_round_trip_with_privacy() {
    let pool = pool().await;
    let empty = load(&pool).await;
    assert_eq!(empty.revision, 0);
    assert!(empty.experiences.is_empty());

    let basics = validate_basics(ProfileBasics {
        full_name: "Pessoa Teste".into(),
        email: Some("pessoa@example.com".into()),
        free_context: Some("Contexto privado".into()),
        visibility: PersonalVisibility {
            free_context: "private".into(),
            ..PersonalVisibility::default()
        },
        ..ProfileBasics::default()
    })
    .expect("valid");
    let mut tx = pool.begin().await.expect("tx");
    let revision = repository::save_basics(&mut tx, 0, &basics, 10)
        .await
        .expect("save");
    tx.commit().await.expect("commit");
    assert_eq!(revision, 1);

    let document = load(&pool).await;
    assert_eq!(document.revision, 1);
    assert_eq!(document.basics, basics);
    assert_eq!(document.basics.visibility.free_context, "private");
    assert_eq!(document.basics.visibility.contact, "no_ai");
}

#[tokio::test]
async fn stale_revision_is_rejected_without_overwriting() {
    let pool = pool().await;
    save(
        &pool,
        0,
        ProfileSection::Experiences(vec![experience("Primeira", &[])]),
    )
    .await
    .expect("first save");
    // Outra tela ainda na revisão 0 tenta salvar.
    let stale = save(&pool, 0, ProfileSection::Experiences(vec![])).await;
    assert!(matches!(
        stale,
        Err(RepositoryError::Conflict { current: 1 })
    ));
    let document = load(&pool).await;
    assert_eq!(document.revision, 1);
    assert_eq!(document.experiences.len(), 1);
    assert_eq!(document.experiences[0].company, "Primeira");
}

#[tokio::test]
async fn experiences_sync_keeps_ids_and_shares_skill_catalog() {
    let pool = pool().await;
    save(
        &pool,
        0,
        ProfileSection::Experiences(vec![
            experience("Alpha", &["React", "Rust"]),
            experience("Beta", &["rust", "SQL"]),
        ]),
    )
    .await
    .expect("insert");
    let document = load(&pool).await;
    let alpha = document.experiences[0].clone();
    assert_eq!(alpha.stacks, vec!["React", "Rust"]);
    assert_eq!(document.experiences[1].stacks, vec!["Rust", "SQL"]);
    let catalog: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM skills")
        .fetch_one(&pool)
        .await
        .expect("count");
    assert_eq!(catalog, 3, "rust/Rust share one catalog entry");

    // Atualiza Alpha, remove Beta, adiciona Gamma.
    let updated_alpha = Experience {
        role: "Engenheiro".into(),
        visibility: "no_ai".into(),
        stacks: vec!["TypeScript".into()],
        ..alpha.clone()
    };
    save(
        &pool,
        1,
        ProfileSection::Experiences(vec![experience("Gamma", &[]), updated_alpha]),
    )
    .await
    .expect("sync");
    let document = load(&pool).await;
    assert_eq!(document.revision, 2);
    assert_eq!(document.experiences.len(), 2);
    assert_eq!(document.experiences[0].company, "Gamma");
    assert_eq!(
        document.experiences[1].id, alpha.id,
        "id preserved on update"
    );
    assert_eq!(document.experiences[1].role, "Engenheiro");
    assert_eq!(document.experiences[1].visibility, "no_ai");
    assert_eq!(document.experiences[1].stacks, vec!["TypeScript"]);
    // Conquistas viram linhas da descrição ao salvar.
    assert!(document.experiences[1].achievements.is_empty());
    assert_eq!(
        document.experiences[1].description.as_deref(),
        Some("• Reduziu o tempo de build")
    );
}

#[tokio::test]
async fn migration_moves_old_achievements_into_description() {
    let options = SqliteConnectOptions::new()
        .filename(":memory:")
        .foreign_keys(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .expect("memory database");
    let mut before = sqlx::migrate!("./migrations");
    before.migrations = std::borrow::Cow::Owned(
        before
            .migrations
            .iter()
            .filter(|migration| migration.version < 15)
            .cloned()
            .collect(),
    );
    before.run(&pool).await.expect("old migrations");
    sqlx::query("INSERT INTO profiles (id, revision, created_at, updated_at) VALUES (1, 1, 0, 0)")
        .execute(&pool)
        .await
        .expect("profile");
    for (company, description, achievements) in [
        ("Vazia", None, r#"["Entregou o app","Liderou o time"]"#),
        ("Com texto", Some("Next, React"), r#"["Reduziu custos"]"#),
        ("Sem conquistas", Some("Só descrição"), "[]"),
    ] {
        sqlx::query("INSERT INTO experiences (profile_id, company, role, start_date, end_date, description, achievements_json, sort_order, created_at, updated_at) VALUES (1, ?, 'Dev', '2021-01', '2022-01', ?, ?, 0, 0, 0)")
            .bind(company)
            .bind(description)
            .bind(achievements)
            .execute(&pool)
            .await
            .expect("old row");
    }
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("new migration");
    let rows: Vec<(String, Option<String>, String)> = sqlx::query_as(
        "SELECT company, description, achievements_json FROM experiences ORDER BY id",
    )
    .fetch_all(&pool)
    .await
    .expect("rows");
    assert_eq!(
        rows,
        vec![
            (
                "Vazia".into(),
                Some("• Entregou o app\n• Liderou o time".into()),
                "[]".into()
            ),
            (
                "Com texto".into(),
                Some("Next, React\n• Reduziu custos".into()),
                "[]".into()
            ),
            (
                "Sem conquistas".into(),
                Some("Só descrição".into()),
                "[]".into()
            ),
        ]
    );
}

#[tokio::test]
async fn unknown_item_id_is_rejected_and_transaction_rolls_back() {
    let pool = pool().await;
    let foreign = Experience {
        id: Some(999),
        ..experience("Fantasma", &[])
    };
    let section = validate_section(ProfileSection::Experiences(vec![foreign])).expect("valid");
    let mut tx = pool.begin().await.expect("tx");
    let result = repository::save_section(&mut tx, 0, &section, 1).await;
    assert!(matches!(
        result,
        Err(RepositoryError::UnknownReference { ref field, .. }) if field == "experiences[0].id"
    ));
    drop(tx);
    assert_eq!(load(&pool).await.revision, 0, "rolled back");
}

#[tokio::test]
async fn skill_evidence_links_experience_and_project_and_blocks_removal() {
    let pool = pool().await;
    save(
        &pool,
        0,
        ProfileSection::Experiences(vec![experience("Alpha", &["Rust"])]),
    )
    .await
    .expect("experience");
    save(
        &pool,
        1,
        ProfileSection::Projects(vec![Project {
            name: "Scout".into(),
            repo_url: Some("https://github.com/exemplo/scout".into()),
            stacks: vec!["Rust".into(), "React".into()],
            ..Project::default()
        }]),
    )
    .await
    .expect("project");
    let document = load(&pool).await;
    let experience_id = document.experiences[0].id;
    let project_id = document.projects[0].id;
    assert_eq!(document.projects[0].kind, "personal");

    save(
        &pool,
        2,
        ProfileSection::Skills(vec![Skill {
            name: "Rust".into(),
            level: Some("advanced".into()),
            years_experience: Some(2.5),
            visibility: "visible".into(),
            evidence: vec![
                SkillEvidence {
                    experience_id,
                    ..SkillEvidence::default()
                },
                SkillEvidence {
                    project_id,
                    description: Some("Backend Tauri".into()),
                    ..SkillEvidence::default()
                },
            ],
            ..Skill::default()
        }]),
    )
    .await
    .expect("skills");
    let document = load(&pool).await;
    let skill = &document.skills[0];
    assert_eq!(skill.years_experience, Some(2.5));
    assert_eq!(skill.evidence.len(), 2);
    assert_eq!(skill.evidence[0].experience_id, experience_id);
    assert_eq!(skill.evidence[1].project_id, project_id);

    // Remover a experiência usada como evidência é bloqueado.
    let blocked = save(&pool, 3, ProfileSection::Experiences(vec![])).await;
    assert!(matches!(blocked, Err(RepositoryError::InUse { .. })));
    assert_eq!(load(&pool).await.experiences.len(), 1);

    // Evidência apontando para experiência inexistente é rejeitada.
    let dangling = save(
        &pool,
        3,
        ProfileSection::Skills(vec![Skill {
            name: "Go".into(),
            evidence: vec![SkillEvidence {
                experience_id: Some(4242),
                ..SkillEvidence::default()
            }],
            ..Skill::default()
        }]),
    )
    .await;
    assert!(matches!(
        dangling,
        Err(RepositoryError::UnknownReference { .. })
    ));

    // Após remover a evidência, a experiência pode ser removida.
    save(&pool, 3, ProfileSection::Skills(vec![]))
        .await
        .expect("clear skills");
    save(&pool, 4, ProfileSection::Experiences(vec![]))
        .await
        .expect("remove experience");
    assert!(load(&pool).await.experiences.is_empty());
}

#[tokio::test]
async fn languages_can_swap_names_and_other_sections_round_trip() {
    let pool = pool().await;
    save(
        &pool,
        0,
        ProfileSection::Languages(vec![
            Language {
                language: "Inglês".into(),
                level: "advanced".into(),
                ..Language::default()
            },
            Language {
                language: "Espanhol".into(),
                level: "basic".into(),
                visibility: "private".into(),
                ..Language::default()
            },
        ]),
    )
    .await
    .expect("languages");
    let document = load(&pool).await;
    let swapped = vec![
        Language {
            language: "Espanhol".into(),
            ..document.languages[0].clone()
        },
        Language {
            language: "Inglês".into(),
            ..document.languages[1].clone()
        },
    ];
    save(&pool, 1, ProfileSection::Languages(swapped))
        .await
        .expect("swap");
    let document = load(&pool).await;
    assert_eq!(document.languages[0].language, "Espanhol");
    assert_eq!(document.languages[1].visibility, "private");

    save(
        &pool,
        2,
        ProfileSection::Educations(vec![Education {
            kind: "course".into(),
            institution: "Escola".into(),
            course: "Rust avançado".into(),
            status: "completed".into(),
            workload_hours: Some(40),
            ..Education::default()
        }]),
    )
    .await
    .expect("educations");
    save(
        &pool,
        3,
        ProfileSection::Certifications(vec![Certification {
            title: "Certificação".into(),
            issued_at: Some("2024-02".into()),
            expires_at: Some("2027-02".into()),
            ..Certification::default()
        }]),
    )
    .await
    .expect("certifications");
    save(
        &pool,
        4,
        ProfileSection::Directions(vec![CareerDirection {
            name: "Full Stack".into(),
            priority: 1,
            roles: vec![
                "Desenvolvedor Full Stack".into(),
                "Software Engineer".into(),
            ],
            focus_skills: vec!["React".into(), "Rust".into()],
            ..CareerDirection::default()
        }]),
    )
    .await
    .expect("directions");
    let document = load(&pool).await;
    assert_eq!(document.revision, 5);
    assert_eq!(document.educations[0].workload_hours, Some(40));
    assert_eq!(
        document.certifications[0].expires_at.as_deref(),
        Some("2027-02")
    );
    assert_eq!(document.directions[0].roles.len(), 2);
}

#[tokio::test]
async fn preferences_upsert_round_trip() {
    let pool = pool().await;
    let preferences = validate_preferences(JobPreferences {
        workplaces: vec!["remote".into(), "hybrid".into()],
        seniorities: vec!["mid".into(), "senior".into()],
        regions: vec!["Região configurada".into()],
        remote_brazil: true,
        contract_types: vec!["clt".into(), "pj".into()],
        salary_min: Some(800_000),
        salary_max: None,
        salary_currency: Some("BRL".into()),
        salary_period: Some("month".into()),
        exclusions: vec!["estágio".into()],
    })
    .expect("valid");
    for expected in [0, 1] {
        let mut tx = pool.begin().await.expect("tx");
        repository::save_preferences(&mut tx, expected, &preferences, 5)
            .await
            .expect("save");
        tx.commit().await.expect("commit");
    }
    let document = load(&pool).await;
    assert_eq!(document.revision, 2);
    assert_eq!(document.preferences, preferences);
    let rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM job_preferences")
        .fetch_one(&pool)
        .await
        .expect("count");
    assert_eq!(rows, 1);
}

/// Grava pelo mesmo caminho dos comandos IPC, fecha o banco, reabre como o
/// app faz ao iniciar e confere que o perfil continua lá.
#[tokio::test]
async fn profile_survives_closing_and_reopening_the_database() {
    use super::commands::{write_profile, Write};
    let root = tempfile::tempdir().expect("temp dir");
    let state = crate::bootstrap::initialize_at(root.path())
        .await
        .expect("first start");
    let basics = validate_basics(ProfileBasics {
        full_name: "Pessoa Exemplo".into(),
        headline: Some("Desenvolvedora".into()),
        ..ProfileBasics::default()
    })
    .expect("valid basics");
    let document = write_profile(&state, 0, Write::Basics(Box::new(basics)))
        .await
        .expect("save basics");
    assert_eq!(document.revision, 1);
    let section = validate_section(ProfileSection::Experiences(vec![experience(
        "Empresa Alfa",
        &["Rust"],
    )]))
    .expect("valid section");
    let document = write_profile(&state, 1, Write::Section(section))
        .await
        .expect("save section");
    assert_eq!(document.revision, 2);
    state.database.close().await;
    drop(state);

    let reopened = crate::bootstrap::initialize_at(root.path())
        .await
        .expect("second start");
    let document = load(&reopened.database).await;
    assert_eq!(document.revision, 2);
    assert_eq!(document.basics.full_name, "Pessoa Exemplo");
    assert_eq!(document.experiences.len(), 1);
    assert_eq!(document.experiences[0].stacks, vec!["Rust"]);
    reopened.database.close().await;
}

#[tokio::test]
async fn bundle_saves_every_changed_part_with_one_revision() {
    use super::commands::{validate_bundle, write_profile, Bundle, Write};
    let root = tempfile::tempdir().expect("temp dir");
    let state = crate::bootstrap::initialize_at(root.path())
        .await
        .expect("start");
    let bundle = validate_bundle(Bundle {
        basics: Some(ProfileBasics {
            full_name: "Pessoa Exemplo".into(),
            ..ProfileBasics::default()
        }),
        preferences: None,
        // Fora de ordem de propósito: competências antes de experiências.
        sections: vec![
            ProfileSection::Skills(vec![Skill {
                name: "Rust".into(),
                visibility: "visible".into(),
                ..Skill::default()
            }]),
            ProfileSection::Experiences(vec![experience("Empresa Alfa", &["Rust"])]),
        ],
    })
    .expect("valid bundle");
    let document = write_profile(&state, 0, Write::Bundle(Box::new(bundle)))
        .await
        .expect("save bundle");
    assert_eq!(document.revision, 1, "one save, one revision");
    assert_eq!(document.basics.full_name, "Pessoa Exemplo");
    assert_eq!((document.skills.len(), document.experiences.len()), (1, 1));

    // Segundo salvamento em sequência usa a revisão devolvida: sem falso conflito.
    let next = validate_bundle(Bundle {
        sections: vec![ProfileSection::Skills(vec![])],
        ..Bundle::default()
    })
    .expect("valid");
    let document = write_profile(&state, document.revision, Write::Bundle(Box::new(next)))
        .await
        .expect("second save");
    assert_eq!(document.revision, 2);

    // Revisão antiga continua sendo conflito real e não grava nada.
    let stale = validate_bundle(Bundle {
        basics: Some(ProfileBasics {
            full_name: "Outro Nome".into(),
            ..ProfileBasics::default()
        }),
        ..Bundle::default()
    })
    .expect("valid");
    let error = write_profile(&state, 1, Write::Bundle(Box::new(stale)))
        .await
        .expect_err("stale revision");
    assert_eq!(
        serde_json::to_value(&error).unwrap()["code"],
        "revision_conflict"
    );
    let document = load(&state.database).await;
    assert_eq!(
        (document.revision, document.basics.full_name.as_str()),
        (2, "Pessoa Exemplo")
    );

    assert!(
        validate_bundle(Bundle {
            sections: vec![
                ProfileSection::Skills(vec![]),
                ProfileSection::Skills(vec![])
            ],
            ..Bundle::default()
        })
        .is_err(),
        "duplicated section is rejected"
    );
    assert!(
        validate_bundle(Bundle::default()).is_err(),
        "empty bundle is rejected"
    );
    state.database.close().await;
}

#[tokio::test]
async fn migration_merges_directions_into_one_target_role_list() {
    let options = SqliteConnectOptions::new()
        .filename(":memory:")
        .foreign_keys(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .expect("memory database");
    let mut before = sqlx::migrate!("./migrations");
    before.migrations = std::borrow::Cow::Owned(
        before
            .migrations
            .iter()
            .filter(|migration| migration.version < 16)
            .cloned()
            .collect(),
    );
    before.run(&pool).await.expect("old migrations");
    sqlx::query("INSERT INTO profiles (id, revision, created_at, updated_at) VALUES (1, 1, 0, 0)")
        .execute(&pool)
        .await
        .expect("profile");
    for (name, objective, priority, roles, focus, order) in [
        (
            "Backend",
            None,
            2,
            r#"["Desenvolvedor Backend","Full Stack"]"#,
            r#"["Go"]"#,
            1,
        ),
        (
            "Full Stack",
            Some("Produto"),
            1,
            r#"["Desenvolvedor Full Stack","full stack"]"#,
            r#"["React","go"]"#,
            0,
        ),
    ] {
        sqlx::query("INSERT INTO career_directions (profile_id, name, objective, priority, roles_json, focus_skills_json, sort_order, created_at, updated_at) VALUES (1, ?, ?, ?, ?, ?, ?, 0, 0)")
            .bind(name)
            .bind(objective)
            .bind(priority)
            .bind(roles)
            .bind(focus)
            .bind(order)
            .execute(&pool)
            .await
            .expect("direction");
    }
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("new migration");
    let document = load(&pool).await;
    assert_eq!(document.directions.len(), 1);
    let only = &document.directions[0];
    assert_eq!(only.name, TARGET_ROLES_NAME);
    // Cargos e nomes, na ordem dos direcionamentos, sem repetir.
    assert_eq!(
        only.roles,
        vec![
            "Desenvolvedor Full Stack",
            "full stack",
            "Desenvolvedor Backend",
            "Backend"
        ]
    );
    assert_eq!(only.focus_skills, vec!["React", "go"]);
    assert_eq!(only.objective.as_deref(), Some("Full Stack: Produto"));
}
