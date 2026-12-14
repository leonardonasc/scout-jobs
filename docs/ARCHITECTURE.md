# Arquitetura

## Stack
Tauri 2; Rust estável; React + Vite + TypeScript estrito; Tailwind CSS; shadcn/ui + Base UI (validar compatibilidade); TanStack Router e Query; SQLite/SQLx; Tokio; reqwest; scraper; feed-rs; serde; tracing; thiserror. Bun para scripts/pacotes frontend e Cargo para Rust; Biome, rustfmt, Clippy. Sem monorepo/Turborepo necessário. Versões exatas serão selecionadas e fixadas após verificar documentação e build.

## Camadas e fronteiras
React renderer (UI e cache de leitura) -> Tauri IPC (DTOs e autorização local) -> casos de uso -> domínio Rust -> portas e adapters de infraestrutura. O domínio não conhece WebView, SQLx, filesystem ou HTTP. Infra implementa dependências de I/O; composição em bootstrap. Evitar camadas sem função.

```mermaid
flowchart TD
 UI[React WebView] --> IPC[Tauri commands/events]
 IPC --> UC[Casos de uso Rust]
 UC --> D[Domínio e regras]
 UC --> PORT[Portas de persistência / rede / IA]
 PORT --> DB[(SQLite)]
 PORT --> HTTP[Fontes autorizadas]
 PORT --> AI[Ollama local - Llama / template sem IA]
 S[Scheduler Tokio] --> UC
 S --> DB
 S --> EV[Eventos IPC / notificações]
 EV --> UI
```

## Estrutura de repositório
```text
src/
  app/ routes/ components/ hooks/ lib/ types/
  features/{dashboard,jobs,sources,profile,matching,resumes,applications,calendar,settings,activity}/
src-tauri/
  src/{main.rs,lib.rs,app_state.rs}
  src/bootstrap/ src/commands/ src/shared/
  src/modules/{jobs,sources,collectors,profile,matching,resumes,applications,calendar,settings}/
  src/infrastructure/{database,scheduler,resources,desktop,storage,backup,recovery,ai,security,notifications,updater}/
  migrations/ capabilities/ tests/ Cargo.toml tauri.conf.json
docs/ AGENTS.md README.md package.json biome.json
```

## IPC
Comandos estreitos: `list_jobs`, `get_job`, `set_job_read`, `save_job`, `start_scan`, `pause_scans`, `list_sources`, `test_source`, `save_source`, `get_profile`, `save_profile_basics`, `save_job_preferences`, `save_profile_section`, `save_profile_bundle` (implementados na Fase 3, com `expectedRevision`; a tela usa só `save_profile_bundle`), `parse_resume_import` e `fetch_github_import` (Fase 3; só devolvem proposta revisável, não gravam), `get_job_match` e `study_radar` (Fase 4; `list_jobs` aceita `minScore` e devolve a nota e o cargo-alvo que mais combina), `resume_ai_status`, `generate_resume`, `preview_resume`, `save_resume_version`, `list_resume_versions`, `get_resume_version`, `export_resume_pdf`, `export_resume_docx`, `analyze_resume`, `cancel_ai_generation`, `list_resumes`, `generate_letter`, `save_letter`, `list_letters`, `export_letter_pdf`, `preview_manual_job`, `read_manual_job_url` e `save_manual_job` (Fase 5, módulo `src-tauri/src/resume/`: `build` template sem IA, `ai` Ollama local com validação, `render` Typst, `store` versões, `ats` métrica, `docx` exportação, `letters` cartas e respostas; importação manual em `manual_import.rs`), `get_scheduler_status`, `pause_collections`, `resume_collections`, `collect_all_now`, `get_notifications_enabled`, `set_notifications`, `get_autostart`, `set_autostart` e `get_storage_usage` (Fase 6, `scheduler.rs`, `autostart.rs`, `storage.rs`; bandeja em `tray.rs`), `get_source_catalog` e `activate_catalog_sources` (Fase 8, `catalog.rs` com o catálogo embutido; coletores de APIs públicas em `collectors_api.rs`), `list_application_stages`, `save_application_stages`, `list_applications`, `get_application`, `create_application`, `move_application`, `update_application`, `add_application_note`, `add_application_contact`, `archive_application`, `application_stats`, `list_calendar_events`, `save_calendar_event`, `cancel_calendar_event`, `list_reminders`, `add_reminder`, `set_reminder_state` e `export_calendar_ics` (Fase 7, módulo `src-tauri/src/applications/`; evento `applications:changed`), `list_activity`, `cancel_task`, `retry_task`, `get_storage_usage`, `run_cleanup`, `create_backup`, `restore_backup`. Nomes propostos. Implementados para troca de computador: `export_data`, `inspect_data_import`, `confirm_data_import`, `cancel_data_import` e `clear_profile` (diálogo nativo aberto pelo Rust; ver DECISIONS.md). DTOs serializados via serde; erros {code,message,retryable,details seguros}. Paginação e filtros explícitos. Progresso por eventos `scan:updated`, `task:updated`, `jobs:changed`, `storage:changed`, `profile:changed` (implementado); invalidar somente queries relevantes; reconsultar estado persistido após reconectar. Eventos não são fonte de verdade.

## Startup e encerramento
Instância única -> resolver diretório via API Tauri -> verificar cota/disco -> abrir/criar SQLite -> backup pré-migration se necessário -> migrations embutidas -> restaurar tarefas seguras -> abrir UI -> coleta inicial respeitando pausas e limites -> iniciar scheduler. Na Fase 1, falha do bootstrap aborta a abertura e exibe diálogo nativo com instruções para preservar dados; a UI/health não são marcados como prontos. Restauração guiada e modo de recuperação ficam para a Fase 9. Ao fechar janela ocultar/minimizar; ao sair sinalizar cancelamento, impedir tarefas novas, aguardar transações/encerrar com timeout. Persistir tarefas interrompidas.

Se SQLx detectar checksum diferente para uma migration aplicada, interromper a inicialização e preservar o banco. Não editar `_sqlx_migrations`, não apagar/recriar o banco e não reaplicar manualmente migrations. A variante publicada anteriormente da migration `0002` deve ser tratada como incompatibilidade de histórico: coletar diagnóstico read-only do ledger/checksum, validar snapshot de recuperação e só então propor restauração ou atualização por procedimento revisado; não tentar conciliar o checksum no banco. Na coleta, revalidar a estimativa de crescimento depois de adquirir o lock de escrita e antes de iniciar a transação, reduzindo a janela de corrida com outros escritores locais.

## Windows e distribuição
Instalador NSIS `.exe` e executável direto quando requisitos estiverem presentes. Incluir/configurar WebView2 runtime via estratégia de bundle validada. Usuário não instala Node, Bun, Rust ou servidor SQLite. Usar plugins Tauri oficiais quando adequados: tray, single-instance, autostart, notification, dialog, updater. Restringir capabilities. Sem shell arbitrário. Modelos IA e browser opcional não devem impedir o fluxo base; detectar dependências, explicar tamanho e configuração. A assinatura de updates Tauri difere da assinatura Authenticode; SmartScreen pode alertar em builds sem certificado.

## Critérios de arquitetura
Compilar em Windows alvo (arquitetura inicial x64 proposta), executar sem rede para CRUD e pesquisa, sem processos remotos obrigatórios, shutdown recuperável, build reproduzível com lockfiles. Provas de conceito para FTS5, backup consistente e browser opcional antes de fechar bibliotecas; leitura de PDF/DOCX fechada na Fase 3 com `lopdf`, `zip` e `quick-xml` (DECISIONS.md). Não há benchmark medido ainda.
