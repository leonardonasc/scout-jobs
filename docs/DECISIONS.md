# Registro de decisões e pontos pendentes

Data: 09/12/2026. Estado: decisões de produto registradas; a Fase 1 foi implementada e está em revisão. Decisões explicitamente selecionadas pelo usuário são prioritárias. Respostas curtas de avanço foram interpretadas como aprovação dos defaults recomendados; valores técnicos são propostas a validar.

| ID | Decisão | Estado |
|---|---|---|
| D01 | Windows .exe, local-first, Tauri 2/Rust/React/SQLite | confirmado |
| D02 | 5 GB padrão, manutenção automática, preservar dados importantes | confirmado |
| D03 | Coleta startup/horária, tray, pausa, recuperação, catálogo e configuração | confirmado |
| D04 | Cargos desejados, todas senioridades filtráveis, Brasil remoto e região local, localização incerta retida | confirmado |
| D05 | Dedup confiável, suspeitas revisáveis, 3 ausências completas exaustivas | confirmado |
| D06 | Perfil único, evidências, importação e snapshots | confirmado |
| D07 | Matching determinístico + IA, pesos configuráveis, sem equiparar projetos à experiência profissional | confirmado |
| D08 | Currículo 1 página, ATS e visual, revisão automática/manual, PDF/DOCX, cartas/respostas | confirmado |
| D09 | Candidaturas manuais, tabela/Kanban, agenda/ICS, histórico e estatísticas | confirmado |
| D10 | Scheduler com modo jogo, limites, offline, recuperação e atividade | confirmado |
| D11 | Configurações recomendadas: tema sistema, PIN opcional, sem telemetria, backups, update confirmado | aprovação implícita |
| D12 | SQLite único, FTS/WAL, backup pré-migration, JSON de configuração, permissões Windows | aprovação implícita |
| D13 | IA local preferida, externa autorizada, templates, prompts versionados, limpeza rascunhos 30 dias | aprovação implícita |
| D14 | Segurança/recuperação recomendadas, backup exportável e criptografia opcional | aprovação implícita |
| D15 | Scout provisório, Linear + Raycast, Geist, neutro, compacta, PT-BR | aprovação implícita / nome não verificado |

## Resolução de inconsistências
Modelos de IA: em uma etapa foi sugerida cota separada; em outra, inclusão dos modelos gerenciados nos 5 GB foi apresentada como escolha do usuário sem confirmação específica. Para não presumir uma autorização de download, este pacote adota como interpretação provisória da última etapa: modelos gerenciados dentro da cota global com subcota, modelos externos separados. Nenhum modelo baixado automaticamente. Se o usuário preferir uma cota independente, ajustar SECURITY e UI antes do módulo IA.

Backups: meta de 7, não garantia quando espaço insuficiente; nunca remover último válido só para criar novo. 5 GB é cota operacional, não reserva nem garantia rígida durante WAL/crash. Preservação de dados supera automação; quando não couber, pausar crescimento e pedir ação. Uma página DOCX é objetivo verificável em ambiente de referência, não garantia universal. Login web original substituído por perfil local e PIN opcional. Currículos automáticos são rascunhos, não enviados. Todas as senioridades coletadas para cargos desejados, não apenas júnior.

## Antes de implementar os respectivos módulos
- Nas próximas fases, verificar versões/licenças dos novos crates e plugins antes de adicioná-los; o scaffold da Fase 1 foi compilado neste Windows.
- Verificar nomes/marca Scout e disponibilidade; não registrar domínio/marca sem autorização.
- Definir lista concreta de fontes e permissões, limites, escopos e testes. Catálogo não validado individualmente neste pacote.
- Confirmar esquema SQL definitivo e constraints em migrations incrementais; DATABASE é especificação lógica, não migration pronta.
- PoC PDF/DOCX, FTS5, backup e browser opcional; hardware e modelo local ainda desconhecidos.
- Definir estratégia de assinatura e atualização, thresholds de monitoramento e benchmarks. Limites propostos não são medições.
- Região e preferências de cargo/senioridade, quotas IA e parâmetros de storage serão editáveis; não fixar perfil do usuário no código.

## Registro da implementação — Fase 1
- Scaffold usa Tauri 2, React 19, Vite 7, TypeScript 5.9 e Bun; versões resolvidas e fixadas em `bun.lock` e `src-tauri/Cargo.lock`.
- Persistência inicial usa SQLx 0.8 sobre SQLite, pool limitado a quatro conexões, WAL e migrations SQL incorporadas. A primeira migration cria apenas `app_metadata`; migrations pendentes sobre banco existente geram snapshot SQLite em `recovery/` antes de executar.
- Estado visual usa CSS local e tokens do Design System; a preferência light/dark/system é local ao WebView. Componentes compatíveis com shadcn usam Base UI.
- Distribuição Windows configurada para NSIS. O build release e o instalador foram gerados. WebView2 Runtime 158.0.4370.61 está instalado; rustup está no alvo `stable-x86_64-pc-windows-msvc`.
- `vswhere` encontrou Visual Studio Build Tools 2022 como instalação incompleta/cancelada; `cl.exe` não foi encontrado. Mesmo assim, testes, build Tauri e bundle NSIS passaram neste ambiente. O componente segue como pré-requisito oficial a corrigir antes de depender de builds com crates nativos adicionais.
- Scripts de validação estão no `package.json`: typecheck, Biome, rustfmt, `cargo check`, Clippy e testes Rust.
- Correção de revisão da Fase 1: `typecheck` usa `tsc -b`; o app de desenvolvimento usa `%LOCALAPPDATA%\app.scout.jobs\dev`, isolado dos dados instalados. Falha de bootstrap mostra diálogo nativo e não abre a UI sem estado válido.
- Backup pré-migration usa pré-checagem de cota operacional de 5 GB e espaço físico com reserva de 64 MiB, snapshot em staging, `PRAGMA integrity_check` e promoção por rename no mesmo volume. Retenção/StorageManager e restauração completa continuam para as fases 3/9.
- Geist/Geist Mono locais não estão no repositório; o CSS mantém fontes de sistema como fallback. Inclusão das fontes licenciadas foi explicitamente adiada até confirmar e adicionar os arquivos/licenças; nenhuma fonte é baixada por CDN.
- Os controles da Fase 1 identificam o ambiente como `Local`; troca de workspace, perfil e estado de rede seguem fora do escopo enquanto não houver comportamento implementado.
