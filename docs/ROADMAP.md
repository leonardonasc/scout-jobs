# Roadmap de implementação

Entregar incrementalmente; cada fase tem critérios de aceite. Não implementar todas de uma vez.

| Fase | Escopo | Aceitação |
|---|---|---|
| 1 — Fundação | Tauri 2 + React/Vite/TS, Bun, Tailwind/shadcn, shell, router/query, IPC de health, bootstrap SQLite/migrations, diretórios, instância única, teste build | app abre em Windows; DB cria sozinho; tela de diagnóstico; smoke test offline; primeira build .exe quando ambiente permitir |
| 2 — Coleta vertical | schema mínimo jobs/sources/scans, Greenhouse/Lever/Ashby após validação, fixtures, normalização, filtro, dedup, lista básica, fonte testável | uma fonte autorizada ponta a ponta, sem duplicatas, status correto em falha |
| 3 — Perfil | CRUD, evidências, direções, preferências, PDF/DOCX import PoC, GitHub import revisável | editar perfil offline, sem sobrescrever campos, privacidade armazenada |
| 4 — Matching | parser, dicionário, critérios, cobertura, cache, FTS/filtros, filtro de compatibilidade mínima (70% padrão), radar básico | score reproduzível, lacunas, recálculo e cobertura; sem IA |
| 5 — Documentos | importação manual de vaga (colar texto ou URL com JSON-LD `JobPosting`, conforme COLLECTORS.md), cards de vagas + modal com descrição/stacks/compatibilidade, botão "Otimizar currículo para esta vaga", template engine, Ollama local (Llama) + template sem IA, JSON schema, validação, editor, versões, export PDF/DOCX PoC, cartas e respostas | currículo 1 página PDF fiel, DOCX testado, privado excluído, revisão obrigatória |
| 6 — Scheduler e recursos | queue, leases, hourly/startup, tray, autostart, pause/offline, activity, cota inicial e limpeza segura | UI fecha e coleta continua; restart recupera; cota e dados protegidos testados |
| 7 — Candidaturas | tabela/Kanban, etapas, snapshots, notas, agenda, ICS, lembretes, estatísticas | processo completo sem envio automático, versão exata preservada |
| 8 — Expansão fontes | primeira fonte nova: Get on Board (API pública, após validar termos); catálogo verificado, configuração HTML/JSON/RSS, discovery, import/export JSON, browser opcional | novas fontes revisáveis, condições e dependências explícitas, sem bypass |
| 9 — Robustez | backup/restore, recovery, quota completa, hardening (criptografia e PIN cancelados em 14/12/2026; updater movido para a Fase 10) | restauração e falhas testadas, dados preservados, sem gastos/telemetria |
| 10 — Polimento e distribuição | design final, acessibilidade, benchmarks, documentação usuário, NSIS/WebView2, versão assinada do updater | instalar/testar em Windows limpo, executar sem dev tools, medir recursos e publicar só com autorização |

Ordem decidida em 11/12/2026: núcleo (perfil, matching, currículo otimizado) antes do scheduler. Numeração anterior: Perfil era 4, Matching 5, Documentos 6 e Scheduler 3; registros históricos em DECISIONS.md usam a numeração anterior. Até a Fase 6, a coleta é manual (botão por fonte/global); cota e backup pré-migration já existentes continuam valendo para novos arquivos.

## Cortes de escopo
MVP utilizável após fases 1–7, com segurança básica, quota e backup mínimo desde fases iniciais (não adiar controles críticos). Browser, modelos visuais adicionais e updater completo podem esperar. Não introduzir infraestrutura remota. Não hardcode de dados pessoais; usuário cadastra/importa.

## Primeira tarefa
Inspecionar repositório, iniciar app Tauri 2 com frontend React/TS, setup Bun/Cargo, scripts de validação, shell vazio com rotas placeholder, IPC health e SQLite inicial, migrations incorporadas, diretórios do app, testes de bootstrap e build. Registrar versões e decisões. Não implementar scraping, IA ou todo o schema nessa tarefa.
