# Scout

Aplicativo desktop local-first para descobrir vagas, comparar requisitos com o perfil profissional e preparar candidaturas personalizadas. Windows, uso pessoal, sem infraestrutura mensal obrigatória.

**Estado:** Fase 1 (fundação) concluída na `main`. Fase 2 (coleta vertical: Greenhouse, Lever e Ashby, normalização, dedup e lista de vagas) em revisão no PR #5. Fase 3 (Perfil: CRUD em seções, evidências, direcionamentos, preferências e privacidade) implementada na branch `feat/fase-03-profile`, com importação revisável de currículo PDF/DOCX (sem IA) e de projetos públicos do GitHub. Próximas: Matching (4) e Documentos/currículo otimizado (5); scheduler/bandeja vem depois (6). IA somente local via Ollama (Llama), com template sem IA de reserva. Scout é nome provisório; ver `docs/ROADMAP.md`.

## Requisitos de desenvolvimento

- Windows 10/11 x64, Rust stable com alvo MSVC, Microsoft C++ Build Tools (Desktop development with C++) e WebView2 Runtime.
- Bun para dependências e scripts; usuários do aplicativo instalado não precisam de Bun, Rust ou SQLite separados.

## Instalar e executar

Na raiz do repositório, no PowerShell:

```powershell
bun install --frozen-lockfile
bun run tauri dev
```

Validações e build do instalador NSIS:

```powershell
bun run typecheck
bun run lint
bun run fmt:rust
bun run check:rust
bun run lint:rust
bun run test:rust
bun run tauri build --bundles nsis
```

O instalador x64 é gerado em `src-tauri/target/release/bundle/nsis/`. Build do instalador requer o toolchain MSVC e o WebView2 Runtime no Windows.

## Dados e recuperação

- Instalação: `%LOCALAPPDATA%\app.scout.jobs\database\career.db`.
- Execução `tauri dev`: `%LOCALAPPDATA%\app.scout.jobs\dev\database\career.db`, isolada dos dados da instalação.
- Antes de migration em banco existente, o aplicativo verifica cota/espaço, grava snapshot em staging, valida `PRAGMA integrity_check` e só então promove o arquivo em `recovery/`.
- Se o bootstrap falhar, uma mensagem nativa orienta a preservar `%LOCALAPPDATA%\app.scout.jobs`. A restauração guiada e ferramentas completas de recuperação ficam para a Fase 9.

- Trocar de computador: em **Configurações → Backup dos dados**, "Exportar dados" grava um único arquivo `.scoutbackup` (perfil, vagas, fontes, filtros e histórico); no outro computador, "Importar dados" valida o arquivo, mostra um resumo comparando com os dados atuais e só substitui após confirmação, guardando antes um snapshot `recovery/pre-restore-*.db`.

Esta versão ainda não tem tray, coleta automática nem execução contínua ao fechar a janela (Fase 6); a coleta é manual por fonte. Backups automáticos diários e recuperação guiada ficam para a Fase 9.

## Documentação do projeto

Leia `AGENTS.md` e os documentos de `docs/` antes de alterar um domínio.

| Arquivo | Finalidade |
|---|---|
| AGENTS.md | Contrato de trabalho do agente |
| docs/PRODUCT.md | Visão, escopo e decisões |
| docs/REQUIREMENTS.md | Requisitos e regras de negócio |
| docs/ARCHITECTURE.md | Camadas, stack, IPC e distribuição |
| docs/DATABASE.md | Esquema lógico, integridade e migrations |
| docs/COLLECTORS.md | Integrações e pipeline de coleta |
| docs/SCHEDULER.md | Fila persistente e recursos |
| docs/MATCHING.md | Compatibilidade e tendências |
| docs/AI.md | IA, currículos e validação |
| docs/SECURITY.md | Proteção, cota e recuperação |
| docs/DESIGN_SYSTEM.md | Identidade e interface |
| docs/TESTING.md | Critérios e plano de testes |
| docs/ROADMAP.md | Ordem de implementação |
| docs/DECISIONS.md | Decisões, pressupostos e pontos em aberto |

## Primeiro comando para o Codex

> Leia AGENTS.md e a documentação indicada. Inspecione o repositório antes de alterar qualquer arquivo. Implemente somente a fase 1 do ROADMAP.md, com testes e build Windows quando disponíveis. Não implemente módulos posteriores, não faça commit ou push. Relate arquivos alterados, comandos, resultados e limitações. Se encontrar uma decisão técnica não especificada, documente-a e use a alternativa mais simples que respeite os requisitos.
