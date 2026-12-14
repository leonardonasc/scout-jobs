# Banco de dados — SQLite / SQLx

## Convenções
Um banco local em `app_local_data_dir()/database/career.db`. WAL, foreign_keys ON em cada conexão, busy timeout inicial 5s, pool pequeno (proposta 4), escrituras curtas e serialização onde necessário. Confirmar suporte a FTS5 na build distribuída. INTEGER PK, UUIDv7 público quando necessário para portabilidade; UTC epoch ms; valores monetários inteiros em unidades mínimas + moeda + período; boolean CHECK 0/1; enum CHECK; JSON validado em Rust. Campos nulos representam desconhecido. SQL parametrizado; transações; índices; migrations SQL embutidas. Não apagar WAL/SHM manualmente.

## Esquema lógico
Lista de campos essenciais, não DDL executável. `id` implícito salvo chaves compostas; timestamps created_at/updated_at onde mutável; FKs indicadas por `->`; aplicar NOT NULL, UNIQUE, CHECK e política de remoção explicitamente na migration. Implementar por fase, não todas as tabelas de uma vez.

### Perfil
Implementado na migration `0004_profile.sql` (Fase 3). Diferenças em relação à lista lógica abaixo: `profiles` usa `full_name`, `summary`, `city`/`region`/`country_code` e `seniority`, com `id = 1` (CHECK) e `revision` incrementada a cada save; cursos ficam em `educations.kind` (`degree`/`technical`/`course`) com `workload_hours`; `experiences` têm `is_current`, `location` e `achievements_json`; `projects` têm datas opcionais; `profile_skills` guardam `category`, `level`, `years_experience` (0–60, uma casa) e `context` (categoria fica no item do perfil, não no catálogo); `career_directions` têm `objective` e `sort_order`; `job_preferences` guardam modalidades, senioridades, regiões, `remote_brazil`, contratos, faixa salarial em centavos com moeda/período obrigatórios quando houver valor, e exclusões. Visibilidade por item: `visible` (currículo e IA local), `no_ai` (currículo, nunca contexto de IA) ou `private` (não sai do perfil); campos pessoais em `visibility_json` (contato `no_ai` por padrão). `skill_aliases`, `skill_relationships` e `profile_snapshots` ficam para Matching (4) e Documentos (5).
- profiles: id, name, headline, email, phone, location, links_json, free_context, visibility_json, revision; singleton.
- experiences: profile_id->profiles, company, role, employment_type, start_date, end_date nullable, description, visibility; validate end>=start.
- skills: name, normalized_key UNIQUE, category; skill_aliases: skill_id, alias_key UNIQUE; skill_relationships: from_skill_id, to_skill_id, kind, weight, unique pair+kind.
- profile_skills: profile_id, skill_id, level, context, notes, visibility, unique(profile_id,skill_id); skill_evidence: profile_skill_id, experience_id or project_id (or textual evidence), description, visibility; enforce referenced entities.
- experience_skills: experience_id, skill_id; project_skills: project_id, skill_id (composite PK).
- projects: profile_id, name, kind, description, features_json, repo_url, demo_url, imported_metadata_json, visibility.
- educations: profile_id, institution, course, status, start_date,end_date, visibility; certifications: profile_id,title,issuer,issued_at,credential_url,visibility; languages: profile_id,language,level,visibility.
- career_directions: profile_id, name, priority, roles_json, focus_skills_json; job_preferences: profile_id UNIQUE, roles_json, seniorities_json, geography_json, workplaces_json, salary_json, exclusions_json.
- profile_snapshots: profile_id, revision, content_json, content_hash, created_at; immutable, deduplicate identical snapshots.

### Vagas
- companies: name, normalized_name, canonical_domain nullable; do not merge by name alone if ambiguous.
- jobs: public_id UNIQUE, company_id nullable, title, description_plain, seniority, workplace, employment_type, salary_min/max/currency/period, canonical_url, content_hash, status, published_at, first_seen_at, last_seen_at, closed_at, updated_at. CHECK salary_min<=salary_max if both known. status active/unverified/suspected_closed/closed; reopening event returns active.
- job_locations: job_id, country, region, city, restriction_text, confidence; job_requirements: job_id, category, text, required_kind (required/preferred/unknown), normalized_value_json, source_excerpt; job_skills: job_id,skill_id, requirement_id nullable; indexes on job_id.
- job_source_entries: job_id,source_id, external_id, original_url, canonical_url, content_hash, first_seen_at,last_seen_at, missing_complete_count, availability, last_complete_run_id, scope_revision. UNIQUE(source_id,external_id) where nonnull; URL fallback per source. Never merge solely on job title.
- job_duplicates: ordered job pair, evidence_json, confidence, state pending/confirmed/rejected; unique pair; transactional merge preserves relations and audit.
- job_events: job_id, type, data_json, occurred_at; job_user_state: job_id unique, read_at, favorite, manual_archived_at.
- jobs_fts: FTS5 title, company, description, skills using rowid job id; maintain via transactional projection/triggers; test insert/update/delete/rebuild. Escape user query or provide explicit advanced syntax; do not pass arbitrary MATCH grammar unintentionally.

### Fontes e coleta
- job_sources (adapter `greenhouse|lever|ashby` e, desde `0011_api_sources.sql`, `himalayas|remotive|jobicy|remoteok`; fontes do catálogo têm `"catalog": true` no `config_json`): public_id, name, url, adapter, enabled, interval_seconds, next_run_at, last_success_at, consecutive_failures, pause_reason, exhaustive flag, scope_revision, status.
- source_configs: source_id UNIQUE, schema_version, config_json (no secrets), policy_reviewed_at; source_suggestions: url, origin, reason, status, detected_at, UNIQUE canonical URL.
- scan_runs: trigger, state, start/end, aggregate_counts_json; scan_source_runs: scan_run_id, source_id, state, started/finished, complete, scope_revision, pages_scanned, counts_json; scan_errors: source_run_id, code, sanitized_message, timestamp.

### Matching
- matching_configs: profile_id, version, weights_json, thresholds_json, eligibility_json, scoring_json; immutable version or snapshot.
- job_matches: job_id, profile_id, direction_id nullable, profile_revision, job_hash, config_version, algorithm_version, score nullable, coverage, eligibility, computed_at; unique logical match key (handle NULL explicitly); cache current match and invalidate stale.
- match_breakdowns: match_id, criterion, weight, score nullable, reason; match_requirements: match_id, requirement_id, state, evidence_refs_json, reason; ai_analyses: job_id, context_hash, provider/model/prompt_version, output_json, created_at, status.

### Documentos
- Implementado na Fase 5 (migration `0007_resumes.sql`): `profile_snapshots(revision, content_json, content_hash unique, created_at)`; `resumes(public_id, job_id unique, title, created_at, updated_at)`; `resume_versions(resume_id, version_no, profile_snapshot_id, job_snapshot_json, template_key, template_version, language pt/en, generator 'ats-classic' ou 'ollama:<modelo>', document_json, page_count, created_at, unique(resume_id, version_no))`; `resume_exports(version_id, format 'pdf'|'docx', file_name, sha256, created_at)` (formato `docx` aceito desde `0009_resume_exports_docx.sql`, que recria a tabela). Toda versão salva é imutável (não há rascunho no banco: o rascunho vive na tela até ser salvo). Chaves `ON DELETE RESTRICT`. `resume_templates`, `status` e `managed_file_id` ficam para quando houver mais modelos e arquivos gerenciados.
- resume_templates: key, version, category, layout metadata; resumes: profile_id, job_id nullable, title, status; resume_versions: resume_id, version_no, profile_snapshot_id, job_snapshot_json, template_key/version, language, document_json, status draft/saved/final, created_at, saved_at, unique(resume_id,version_no). Saved/final versions immutable; editing forks new version.
- resume_exports: version_id, format, managed_file_id nullable, hash, created_at; external path optional and never eligible for deletion.
- cover_letters: job_id, profile_snapshot_id, language, content, status, version; application_answers: job_id, profile_snapshot_id, question, answer, status; ai_generation_runs: task_id, provider/model, prompt_version, context_hash, status, timestamps, error_code, usage_metadata (no secrets/raw prompts).

### Candidaturas
- application_stages: name, sort_order, terminal_kind, active; default seed. Reorder transactionally; do not remove stage in use without remap.
- applications: public_id, job_id nullable, stage_id, title_snapshot, company_snapshot, applied_at nullable, resume_version_id nullable, cover_letter_id nullable, archived_at, closure_reason; external manual application supported even without collected job.
- application_events: application_id, event_type, old/new_state, occurred_at, data_json; application_notes: application_id, text; recruiter_contacts: application_id, name, contact details; calendar_events: application_id, title, start/end, timezone, description, uid; reminders: event_id/application_id, due_at, state, delivered_at, dedup_key.
- Implementado na Fase 7 (migration `0012_applications.sql`):
  - `application_stages(name, sort_order, terminal_kind hired|rejected|withdrawn, marks_applied, active)`, com as 10 etapas padrão. Etapas são renomeadas, reordenadas, criadas e desativadas (só sem candidatura nelas); nenhuma é apagada.
  - `applications(public_id, job_id único quando presente, stage_id, title/company/url/source_snapshot, applied_at, resume_version_id, cover_letter_id, archived_at, closure_reason)`. Candidaturas externas têm `job_id` nulo.
  - `application_events(event_type, old_value, new_value, occurred_at)`, `application_notes(text)` e `application_contacts(name, role, email, phone, link)` (no lugar de `recruiter_contacts`).
  - `calendar_events(public_id, application_id, kind interview|test|deadline|other, title, starts_at, ends_at, location, description, uid único, cancelled_at)`. Horários em UTC (ms); o .ics sai em UTC, sem `timezone` por evento.
  - `reminders(public_id, application_id, calendar_event_id, title, due_at, state pending|done|dismissed, origin manual|suggested, delivered_at, dedup_key único)`.
  - Todas as chaves são `ON DELETE RESTRICT`. Exportação e restauração de dados já incluem as tabelas (cópia por tabela); backups antigos sem elas continuam importando.

### Sistema e armazenamento
- settings: key PK, typed_json, schema_version; ai_providers: provider_key, endpoint, model, enabled, credential_reference only, limits_json, authorization state.
- task_queue: id, type, state, priority, payload_json, attempts,max_attempts, scheduled_at, started_at, finished_at, heartbeat_at, lease_token, dedup_key, last_error. Partial unique on active dedup keys; index(state, scheduled_at, priority). scheduled_tasks: key, interval, next_due, paused_until, enabled, last_run.
- notifications: type, related_id, content, created_at, read_at, delivery_state; managed_files: relative_path UNIQUE, kind, bytes, hash, retention_at, protected, state; backup_records: managed_file_id, version, checksum, integrity_status, created_at; maintenance_runs: kind,status,counts_json, started/finished,error.

- Migration `0013_brazil_scope.sql` (14/12/2026): `jobs.brazil_scope` (`br`, `outside` ou `unknown`), com índice. É preenchida pelo app (backfill ao abrir e a cada gravação) para o filtro "Somente Brasil". Nenhuma vaga é apagada; ver DECISIONS.

- Migration `0014_gupy_sources.sql` (14/12/2026): aceita `gupy` em `job_sources.adapter`, para as páginas públicas de empresas na Gupy (ver DECISIONS).
- Migration `0015_experience_description.sql` (14/12/2026): "Conquistas" saiu da tela de experiências. Cada conquista guardada vira uma linha `• ...` no fim de `experiences.description` (ou a descrição inteira, se estava vazia) e `achievements_json` fica `[]`. A coluna continua existindo para backups antigos; ao salvar, o backend faz a mesma junção.
- Formação (`educations.start_date`/`end_date`) e certificações (`issued_at`/`expires_at`) aceitam `AAAA-00` quando só o ano é conhecido (o CHECK de tamanho 7 já permitia). Experiências continuam exigindo `AAAA-MM`.

## Integridade e lifecycle
FK ON DELETE RESTRICT para dados históricos/protegidos; CASCADE apenas para dependentes descartáveis inequívocos. Soft/archive para vagas e candidaturas. Exclusão explícita de dados pessoais com aviso de referências e snapshots. Índices de filtros em jobs(status,first_seen_at), jobs(seniority,workplace), source_entries(job_id), jobs(company_id), matches(job_id), applications(stage_id,archived_at), reminders(state,due_at). Paginação por cursor (first_seen_at,id) ou offset inicialmente com limite. Estatísticas por query, sem duplicar descrições.

## Migrations e manutenção
Backup consistente antes de migrations pendentes em banco existente, validar espaço, parar tarefas; falha abre recuperação, não recria banco vazio. Novas migrations nunca reescrevem histórico aplicado. `quick_check` semanal, `foreign_key_check` em restauração/testes, checkpoint WAL e otimização oportunista. VACUUM somente com janela ociosa e espaço temporário suficiente; não em cada limpeza. Backup SQLite online ou VACUUM INTO validado, nunca cópia ingênua de arquivo ativo. Testar FTS, recuperação, importação e concorrência em banco temporário. Importação de backup (`data_transfer`): snapshot validado e migrado em `temp/`, `ATTACH` na conexão do pool, `BEGIN IMMEDIATE` com `defer_foreign_keys`, exclusão dos filhos para os pais (há `ON DELETE RESTRICT`), inserção dos pais para os filhos por lista de colunas, `foreign_key_check` antes do `COMMIT`; qualquer erro faz `ROLLBACK`. `_sqlx_migrations` não é copiada.

Implementado na migration `0005_job_matches.sql` (Fase 4): `job_matches` com `job_id` (PK, `ON DELETE CASCADE`), `match_key`, `score` (nulo quando nada é avaliável), `coverage`, `eligibility`, `incomplete`, `classification`, `result_json` (explicação completa) e `computed_at`; índice por `score`. Cache recalculável; diferente da lista lógica acima, a chave é um hash único (sem `profile_revision`/`direction` por enquanto). Backups antigos sem a tabela continuam importando (a restauração copia só tabelas presentes).
Implementado na migration `0006_jobs_search.sql` (Fase 4): tabela virtual FTS5 `jobs_fts(title, company, description)` com `tokenize = 'trigram remove_diacritics 1'`, `rowid = jobs.id`, preenchida a partir das vagas existentes e mantida por gatilhos de insert/update/delete em `jobs`. É derivada: a restauração de backup não copia `jobs_fts*` (os gatilhos a refazem ao reinserir as vagas).
- Implementado na Fase 5: `manual_job_entries(job_id PK, origin text|url, url, imported_at)` (`0008_manual_jobs.sql`, URL única quando presente) e `cover_letters(job_id, kind letter|answer, question, language, generator, content, profile_snapshot_id, created_at)` (`0010_cover_letters.sql`): cada linha é uma versão salva e imutável, chaves `ON DELETE RESTRICT`.
