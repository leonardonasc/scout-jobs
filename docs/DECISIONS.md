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
  - Atualização 12/12/2026: fontes incluídas via Fontsource (OFL 1.1), ver registro da Fase 3 (correções e UI).
- Os controles da Fase 1 identificam o ambiente como `Local`; troca de workspace, perfil e estado de rede seguem fora do escopo enquanto não houver comportamento implementado.

## Registro da implementação — início da Fase 2
- A branch de trabalho foi avançada por fast-forward até `7df38ab`, o merge já existente do PR #3 em `main`; nenhuma alteração local foi descartada e nenhum commit novo foi criado.
- A migration `0002` é incremental e atualiza `schema_epoch` para 2. Implementa somente tabelas mínimas de fontes, configuração, vagas, origens, duplicatas e execuções/erros de coleta; preserva dados anteriores e usa timestamps UTC em milissegundos.
- Leituras locais de saúde, fontes e vagas usam `networkMode: "always"` no TanStack Query; a consulta ao SQLite não depende do estado de rede do navegador.
- Cadastro Greenhouse começa como rascunho inativo e não faz requisição externa. O parser recebe JSON do formato documentado, remove markup/script e mantém campos ausentes desconhecidos. Não existe board autorizado nesta issue; teste e coleta reais seguem bloqueados até aprovação explícita.
- Escritas de fonte usam mutex local e transação curta. O filtro de lista usa SQL parametrizado. A cota de crescimento ainda precisa ser ligada ao StorageManager quando existir; nenhuma coleta que aumente o banco está habilitada neste incremento.
- Lever/Ashby, transporte HTTP, validação SSRF/redirect/DNS, persistência transacional da coleta, deduplicação, paginação, estados completos/parciais, detalhe/origens e filtros persistidos ainda não estão implementados. Sem scheduler.

## Incremento autorizado da Fase 2 — Greenhouse local-first
- O pré-voo de crescimento consulta a cota local de 5 GB e o espaço físico antes de gravar fonte, execução e vagas; nenhuma limpeza automática foi adicionada.
- O HTTP Greenhouse fica restrito ao host e caminho documentados, resolve e valida IPs públicos, fixa o IP resolvido, exige HTTPS, não segue redirects nem proxy do sistema, limita conexão/requisição/resposta a 10 s/30 s/10 MiB e serializa chamadas no domínio. Trata 429/5xx com até três retentativas, respeita `Retry-After` dentro do teto de 30 s e não registra corpo nem credenciais.
- A validação online exige confirmação explícita na UI por board, retorna amostra transitória e grava estado/histórico; fontes começam inativas e só podem ser ativadas após validação completa e revisão das condições de acesso. Nenhuma consulta a board real foi executada. Testes de transporte usam somente WireMock local.
- Filtros configuráveis por cargo, senioridade, região e remoto no Brasil preservam campos incertos. A lista local permite filtrar por senioridade, modalidade e localização. A persistência é transacional, deduplica por origem e URL canônica reconhecida e conserva vagas ausentes sem marcá-las fechadas. O detalhe mostra descrição e origens; o comando de abertura valida a URL e usa o navegador padrão.
- Estados completos/parciais/falhos, histórico sanitizado, limites de payload e testes de repetição/rollback estão implementados para Greenhouse. Erros de cota/persistência tentam fechar a execução com falha quando o banco ainda permite gravação.
- Pendências da Fase 2: paginação quando a resposta exceder o retorno do endpoint; adapters Lever e Ashby e verificação de documentação/condições; regras de board real; matches suspeitos; validar visualmente no Windows e cobrir migration de banco preexistente com backup em integração. Greenhouse segue sem autorização para acesso real. Scheduler, IA e fases posteriores continuam fora deste incremento.

## Incremento de adapters Lever/Ashby e teste VTEX — 10/12/2026
- O fluxo IPC agora aceita apenas URLs HTTPS raiz dos boards Greenhouse, Lever global/EU e Ashby. O backend deriva host e slug de modo consistente com o adapter e mantém o cadastro inativo; filtros, validação manual, ativação e coleta manual usam um pipeline comum.
- Allowlist HTTP inclui somente `boards-api.greenhouse.io`, `api.lever.co`, `api.eu.lever.co` e `api.ashbyhq.com`, cada um com path e query exatos. A URL final de cada vaga também precisa corresponder a host/path público conhecido. Conexões verificam o socket remoto contra o IP público fixado.
- Lever usa `GET /v0/postings/{site}?mode=json&skip={n}&limit=100`, pagina até encontrar página menor que 100 e limita em 20 páginas/2.000 vagas por coleta; atingido o teto com página cheia, o resultado é parcial. Ashby usa somente `GET /posting-api/job-board/{slug}`, versão de resposta 1, omite postings `isListed=false` e falha fechado quando `isListed` está ausente. Nenhum campo de compensação ou endpoint de candidatura é consultado.
- Testes WireMock validam paginação Lever e feeds Ashby sem rede externa; persistência e filtros permanecem compartilhados com Greenhouse. O retry respeita `Retry-After` acima de 30 s encerrando a execução, sem retentar antecipadamente.
- Investigação documental VTEX/Greenhouse: os documentos encontrados não resolvem se as restrições gerais do User Agreement Greenhouse e dos termos VTEX Rise se aplicam a terceiros que consultam essa API pública. Como há incerteza material, o teste real autorizado condicionalmente não foi executado; é necessária confirmação oficial explícita da VTEX/Greenhouse ou termos aplicáveis claros. Não usar o consentimento da UI para contornar este bloqueio.
- Build Tauri release/NSIS passou e gerou instalador local em `src-tauri/target/release/bundle/nsis/Scout_0.1.0_x64-setup.exe`. Teste manual do app/instalador não executado: o bootstrap grava em `%LOCALAPPDATA%\\app.scout.jobs\\dev` e não há override de diretório temporário para isolamento; executar agora alteraria dados fora do workspace. Distribuição/instalação não foi feita.
- Fase 2 permanece aberta: análise de autorização de fontes reais, validação manual isolada, acessibilidade/visão do app, critérios de dedup entre boards e mais testes de falha de transporte/storage continuam pendentes. Nenhum scheduler, IA ou Fase 3.

## Regressão e preparação para revisão — 10/12/2026
- A regressão entre boards encontrou e corrigiu um caso em que uma vaga com URL canônica compartilhada atualizava a vaga, mas não gravava a origem da segunda fonte. A vaga agora permanece única e conserva ambas as origens; o teste usa somente SQLite em memória.
- Cobertura adicionada para retry após HTTP 503, limite Lever de 20 páginas cheias com resultado parcial, fronteira inclusiva/exclusiva da cota de 5 GB e reserva física de snapshot, preservando o arquivo local existente. A suíte Rust final passou com 33 testes; `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, typecheck, Biome e build Vite também passaram. `git diff --check` passou com avisos de conversão LF/CRLF do Git no Windows. Não há script de testes frontend separado no `package.json`.
- Alternativa candidata, ainda sem integração aprovada: API pública Remotive (`https://remotive.com/remote-jobs/api`). Os termos da API permitem compartilhar vagas, exigem atribuição explícita à Remotive e link de volta à vaga original, proíbem submeter vagas a sites terceiros de emprego, avisam atraso de 24 horas e vedam exibir listagens atrás de cadastro ou coleta de e-mail. Proposta de uso: exibição apenas local no Scout, com atribuição e link por vaga, sem redistribuição/sindicação e sem bloqueio por cadastro; rejeitar qualquer fluxo que não possa cumprir essas condições. Brasil aparece nas páginas públicas de software/desenvolvimento da fonte (`https://remotive.com/remote-jobs/i-software`, `https://remotive.com/remote-jobs/software-development`). Confirmar adequação ao desktop local antes de implementar; nenhum endpoint da API foi consultado nesta tarefa.
- Sem teste real de fonte: a autorização condicional VTEX permanece sem condição oficial esclarecida; nenhum board de produção foi acessado. Teste visual ainda não executado. Instruções para o Leonardo: abrir PowerShell na raiz e executar `bun run tauri dev`; o diretório de dados dev é `%LOCALAPPDATA%\app.scout.jobs\dev`. O teste visual não deve instalar o NSIS nem cadastrar/validar uma fonte real.
- Fase 2 continua aberta e pronta para revisão local. Nenhum commit, push, PR, merge ou release foi feito; a autorização específica de publicação segue pendente. Scheduler, IA e Fase 3 permanecem fora do escopo.

## Revisão técnica do PR #5 — correções locais

- Endereçadas as observações da revisão: alias Greenhouse atual e Lever EU na identidade de boards; URLs de vaga seguras mantidas por origem/ID quando a canonicalização não é confiável; mapeamento de campos estruturados sem inferir empresa ou data de publicação; senioridade multisseleção; filtros de visualização paginados; edição/desativação de fontes preservando histórico; timeout cobrindo resolução/construção do cliente; retry limitado a falhas transitórias; cooldown 429 persistente; limite de bytes e IDs repetidos resultam em coleta parcial; reserva de espaço baseada no tamanho do conteúdo; conversão de HTML com parser e remoção de nós executáveis.
- A multi-seleção de senioridade combina OR entre itens selecionados; senioridade vazia inclui todas, inclusive desconhecidas. Outros filtros permanecem AND. Alterar filtros na tela Vagas não aciona coleta.
- Verificação local: `cargo check --offline`, `cargo test --offline` (40 passaram), `cargo fmt --check`, `cargo clippy --offline --all-targets --locked -- -D warnings`, typecheck, Biome, testes frontend (2 passaram), build Vite e instalador NSIS passaram. `git diff --check` passou; o Git alerta apenas sobre conversão LF/CRLF no Windows. Nenhum teste usa fonte real.
- Correções permanecem apenas no workspace local. Sem commit, push, merge, publicação de código, fonte real ou Fase 3; relatório será comentado no PR #5 e issue #4. A autorização de publicação de código continua pendente.

## Decisões de produto — 11/12/2026

| ID | Decisão | Estado |
|---|---|---|
| D16 | Lista de vagas esconde score < 70 por padrão; filtro de compatibilidade mínima (%) ajustável; score determinístico sem IA | confirmado |
| D17 | Score null/cobertura baixa (< 50) não ocultados, selo "análise incompleta" | confirmado |
| D18 | Vagas em cards; modal com descrição, stacks/requisitos e compatibilidade; botão "Otimizar currículo para esta vaga" gera currículo ATS e exporta PDF | confirmado |
| D19 | Currículo somente sob demanda; geração automática (85/70, 10/dia) removida do escopo | confirmado |
| D20 | IA apenas sob demanda (currículo por vaga e, possivelmente, busca de vagas); provedor decidido em D24; PC mínimo depois | confirmado (PC mínimo pendente) |
| D21 | LinkedIn, Google (vagas), Indeed e outros via importação manual ou API oficial autorizada; sem scraping/bypass | confirmado |
| D22 | Candidaturas, Kanban, agenda e cartas de apresentação seguem no MVP | confirmado |
| D23 | Ordem do ROADMAP: núcleo primeiro, ver D25 | confirmado |

Conflitos resolvidos pela decisão mais recente: D19 substitui o gatilho automático de AI.md/MATCHING.md e RES-03; D16 acrescenta corte de visualização à classificação de MATCHING.md. Escolha do "Google" como Google Jobs é interpretação a confirmar.

## Decisões de produto — 11/12/2026 (IA local e ordem)

| ID | Decisão | Estado |
|---|---|---|
| D24 | IA somente local: Ollama com modelo da família Llama; sem Gemini/provedor externo; template sem IA como reserva; sem download automático de modelo; referência Llama ~3B/8B quantizado; PC mínimo a medir | confirmado (PC mínimo pendente) |
| D25 | ROADMAP reordenado: 1 Fundação, 2 Coleta, 3 Perfil, 4 Matching, 5 Documentos/currículo otimizado, 6 Scheduler e recursos, 7 Candidaturas, 8 Expansão de fontes, 9 Robustez, 10 Polimento | confirmado (posição do Scheduler antes de Candidaturas é proposta) |

D24 substitui D13 e a proposta Gemini de D20; restrição mais forte que AGENTS.md ("IA externa somente com autorização"), sem conflito. A resposta do usuário ("manter só o lema local") foi interpretada como "Llama local" por erro de transcrição; confirmar. D25: Scheduler antes de Candidaturas porque coleta automática alimenta o fluxo principal de vagas e porque tray/limpeza/cota contínua não devem ser adiados (Cortes de escopo do ROADMAP); Candidaturas depende só de vagas e currículos, não do scheduler. Registros anteriores citam a numeração antiga (ex.: "Fase 3" = scheduler).

## Decisões de produto — 11/12/2026 (fontes)

| ID | Decisão | Estado |
|---|---|---|
| D26 | Selo "análise incompleta" (score null ou cobertura < 50) | confirmado |
| D27 | "Google" = Google Jobs | confirmado |
| D28 | Fontes desejadas: LinkedIn, Google Jobs, Indeed, Glassdoor, Gupy, Sólides, Remotar, Trabalha Brasil, InfoJobs; catálogo e caminho de acesso em COLLECTORS.md | confirmado |
| D29 | Sugestões (Get on Board, Himalayas, Remotive, Catho, Vagas.com, BNE, Programathor, GeekHunter, TechTrampos, Revelo) e prioridade de integração | confirmado (11/12/2026): importação manual na Fase 5; Get on Board primeira fonte nova após validar termos; demais sugestões seguem a validar |

LinkedIn, Indeed, Glassdoor e InfoJobs ficam só por texto colado, pois termos proíbem acesso automatizado ou a API é restrita a parceiros. Importação manual (JOB-06) passa a ser o caminho principal para essas fontes; antecipada para a Fase 5 (núcleo) por decisão do usuário.

## Registro da implementação — Fase 3 (Perfil) — 11/12/2026
- Branch `feat/fase-03-profile`, criada a partir de `feat/fase-02-collectors` após o commit das correções pendentes da Fase 2 (Retry-After 429/503, hosts Lever global/EU, `clippy::single_match`).
- Migration `0004_profile.sql` incremental (schema_epoch 4), sem alterar migrations aplicadas; o upgrade de banco v2 existente com backup pré-migration segue coberto pelo teste de bootstrap. Esquema e diferenças em DATABASE.md.
- Módulo Rust `src-tauri/src/profile/` separado em `domain` (DTOs e validação pura), `repository` (SQLx, transações) e `commands` (IPC). Comandos: `get_profile`, `save_profile_basics`, `save_job_preferences`, `save_profile_section` (seção com `kind` + `items`). Erros `{code, message, retryable, field}`; `field` aponta o caminho (ex.: `experiences[1].endDate`). Evento `profile:changed` só invalida cache.
- Não sobrescrever: todo save exige `expectedRevision`; divergência retorna `revision_conflict` sem gravar. A tela mantém a revisão sobre a qual os rascunhos foram montados, bloqueia saves concorrentes e oferece recarregar (descartando edições locais) quando há conflito ou alteração externa.
- Listas: experiências, projetos, formação, certificações e direcionamentos preservam ids em updates (referências futuras de matching/currículo); idiomas e competências do perfil são substituídos inteiros na seção (sem referências externas; evita conflito de UNIQUE ao trocar nomes). Catálogo `skills` é compartilhado por stacks e competências via chave normalizada e nunca é limpo automaticamente.
- Evidências: competência pode apontar para experiência ou projeto já salvos, ou ter só descrição; remover experiência/projeto usado como evidência é bloqueado com mensagem. Projetos permanecem separados de experiência profissional (MAT-03).
- Datas de carreira em `AAAA-MM`; experiência atual não tem data final e experiência encerrada exige data final. URLs só http(s) sem credenciais; e-mail e telefone validados no backend; texto com caracteres de controle rejeitado. Escritas fazem pré-checagem de cota/espaço e usam o mutex de escrita.
- Privacidade armazenada por item e por grupo de campos pessoais; a aplicação da regra no contexto de IA/currículo será implementada nas Fases 4–5.
- Frontend `src/features/profile/` substitui o placeholder de "Meu contexto": seções independentes com salvar/descartar, listas com adicionar/remover/reordenar, privacidade por item, navegação por âncoras, estados de carregamento/erro, tema claro/escuro e controles nativos acessíveis por teclado. Verificação visual feita no Vite com IPC simulado no navegador (sem Tauri real): salvar, conflito de revisão e recarregar funcionaram; teste no app Tauri/Windows ainda não executado.
- Pendências da Fase 3 após este incremento: snapshots imutáveis do perfil (PRO-05, junto da Fase 5), enfileirar recálculo de matches (Fase 4), exclusão total/exportação do perfil, OCR de PDF escaneado (fora do escopo) e teste manual no app Windows (importação incluída).

## Registro da implementação — Fase 3 (Importação de currículo e GitHub) — 12/12/2026
- Decisão do usuário: importação PDF/DOCX e GitHub feita ainda na Fase 3 (PRO-02, PRO-03), antes da Fase 4.
- Crates escolhidas, todas Rust puro, licença MIT, sem dependência nativa/DLL no Windows:
  - `lopdf` 0.48 (`default-features = false`): leitura de PDF e extração de texto por página com `LoadOptions::with_max_decompressed_size` e `extract_text_with_limit`; detecta PDF criptografado. Sem as features padrão (`chrono-clock`, `rayon`) não entram `chrono` nem `rayon`.
  - `zip` 9.9 (`default-features = false`, só `deflate-flate2`): DOCX é ZIP; sem AES, bzip2, zstd, lzma e time, reduzindo superfície e tamanho.
  - `quick-xml` 0.42 (já presente no lockfile): leitura em streaming de `word/document.xml`, sem DOM nem resolução de entidades externas.
  - Alternativas descartadas: `pdf-extract` (MIT, construído sobre o próprio `lopdf`, com mais dependências de fontes/codificação e sem expor limite de páginas ou de descompressão); `pdfium-render`/Poppler (exigem DLL nativa, fogem da distribuição em um executável); `docx-rs`/`docx-rust` (modelo completo de escrita, desnecessário para só ler texto). OCR não foi incluído.
- Limites (SECURITY.md): arquivo até 5 MiB (frontend e backend); PDF lê no máximo 6 páginas e 16 MiB descomprimidos; texto extraído até 60 mil caracteres; DOCX com no máximo 2.000 entradas no ZIP e `word/document.xml` lido com limite real de 16 MiB (não confia no tamanho declarado); `DOCTYPE` rejeitado; apenas `word/document.xml` é lido (macros, mídia e outros arquivos ignorados, nada é extraído para disco). Parsing em `spawn_blocking` com timeout de 15 s. Arquivo trafega pelo corpo bruto do IPC (`x-resume-kind: pdf|docx`), sem acesso do frontend ao filesystem e sem gravar o arquivo.
- Extração heurística sem IA (`resume_heuristics`): títulos de seção PT/EN, contatos (e-mail, telefone, LinkedIn, GitHub, portfólio), "Cidade - UF", períodos `mm/aaaa`, nome de mês, só ano (marcado como estimado, com aviso) e palavras de emprego atual; experiências, formação/cursos, idiomas, competências, projetos e certificações. Nada é inventado: campo não reconhecido fica vazio. PDF escaneado sem texto retorna erro orientando o preenchimento manual.
- GitHub: `api.github.com` incluído na allowlist HTTP apenas para `GET /users/{login}`, `GET /users/{login}/repos?per_page=100&type=owner&sort=pushed` e `GET /repos/{owner}/{repo}/languages`, com validação de login/repositório; sem token, sem paginação extra e sem contornar o limite público (403/429 viram erro `github_rate_limited`). Até 30 repositórios (forks ignorados com aviso) e chamadas de linguagens para no máximo 8; falha nessas chamadas usa a linguagem principal. Repositórios viram projetos `personal`, nunca experiência profissional; linguagem não é usada para inferir domínio (PRO-03). Bio curta vira título, longa vira resumo. Timeout total de 45 s. Testes com WireMock, sem rede real.
- Revisão antes de gravar: os comandos `parse_resume_import` e `fetch_github_import` só devolvem uma proposta (`ImportProposal`), sem tocar no banco. A tela mostra a prévia com caixas de seleção, avisos e o início do texto extraído. Campo pessoal já preenchido e diferente aparece desmarcado com o valor atual (substituir exige marcar); experiência/projeto equivalente (empresa+cargo+início ou URL/nome do repositório) só completa campos vazios e une listas; formação, certificação, idioma e competência já existentes ficam bloqueados. Itens aceitos entram apenas nos rascunhos das seções ("Não salvo"); gravar continua sendo "Salvar seção", com `expectedRevision` e conflito de revisão como antes.
- Verificação visual no Vite com IPC simulado (prévia, conflito de nome não sobrescrito, preenchimento da experiência existente, erro de limite do GitHub). Teste com arquivos reais no app Tauri/Windows ainda não executado.

## Registro da implementação — Fase 3 (correções após teste no app e UI) — 12/12/2026
- Fontes Geist incluídas (resolve a pendência registrada na Fase 1): `@fontsource-variable/geist` e `@fontsource-variable/geist-mono` 5.3.1, versão exata no `bun.lock`, licença SIL OFL 1.1. Arquivos WOFF2 empacotados pelo Vite no bundle local (cerca de 180 KB por família com todos os subconjuntos), sem CDN nem download em tempo de execução. Fontes de sistema continuam como fallback.
- Tamanhos de texto aumentados em um passo (mínimo de 10 px para metadados, 12–13 px no corpo) por legibilidade; tokens semânticos `--warning`, `--danger`, `--info` e `--shadow` nos temas claro e escuro; `prefers-reduced-motion` respeitado.
- Paleta de comandos (Ctrl+K) no shell: navegação entre telas e troca de tema, com combobox/listbox acessível, setas, Enter, Esc e foco preso. Respeita o aviso de alterações não salvas do perfil. Sem busca em dados nesta fase.
- Meu contexto: navegação lateral destaca a seção visível (IntersectionObserver), mostra contagem de itens e marca seções com rascunho não salvo; importação aceita arrastar o arquivo (`dragDropEnabled: false` na janela para o WebView receber o drop HTML; o arquivo continua indo só pelo IPC com limite de tamanho).
- Telas ainda não implementadas mostram o que farão e a fase do roadmap, em vez da rota crua.
- Fontes: corrigido layout do card de fonte (regra `.source-row` sobrescrevia a grade), status traduzidos e contagens do histórico legíveis em vez de JSON.
- Exportar/importar dados (pedido do usuário em 12/12/2026, no lugar do sistema de login, que foi cancelado): botões em Configurações → Backup dos dados. Antecipa parte de SYS-07/SYS-08 (Fase 9) só no fluxo manual de arquivo; backups automáticos diários, retenção de 7, criptografia e modo de recuperação continuam na Fase 9.
  - Formato `.scoutbackup` v1: ZIP (deflate) com `manifest.json` (`format: "scout-backup"`, `formatVersion`, `appVersion`, `schemaVersion`, `createdAt`, tamanho e SHA-256 do banco, contagens) e `career.db` (snapshot `VACUUM INTO` validado). Documentos gerenciados ainda não existem (Fase 5); quando existirem, entram no mesmo arquivo com nova `formatVersion`. O tema (preferência da interface guardada no WebView) não entra.
  - Importação em duas etapas: `inspect_data_import` valida e devolve resumo (dados atuais × arquivo) sem alterar nada; `confirm_data_import` com o token de uso único faz snapshot de segurança e troca os dados numa transação; `cancel_data_import` descarta a cópia temporária. Recusada durante coleta em andamento. Restos de importação interrompida em `temp/` são limpos ao iniciar.
  - Troca por cópia transacional de tabelas sobre o banco aberto, em vez de substituir o arquivo `career.db`: evita fechar o pool e renomear arquivo em uso no Windows e dá rollback automático do SQLite.
  - Dependências: `tauri-plugin-dialog` 2.9.0 (Apache-2.0 OR MIT, oficial do Tauri; traz `rfd` 0.18 e `tauri-plugin-fs` 2.8 como dependências transitivas, sem registrar o plugin fs nem permissões JS) e `sha2` 0.10.9 (MIT OR Apache-2.0, já presente no lockfile). O diálogo é chamado só pelo Rust; a capability do frontend não ganhou permissões de diálogo ou de arquivo.
  - Testes com bancos temporários: exportar → banco diferente → importar → todas as tabelas idênticas e persistentes após reabrir; arquivo não-ZIP, hash adulterado, `formatVersion` futura, formato estranho e migration desconhecida recusados sem alterar dados; backup de schema v2 migrado; falha no meio da troca desfaz tudo; token de uso único.
- Recomeçar o perfil (pendência "exclusão total do perfil" da Fase 3): botão em Configurações com confirmação em duas etapas. Comando `clear_profile` grava antes o mesmo snapshot validado `recovery/pre-restore-*.db` e apaga, numa transação, dados pessoais, seções, evidências, direcionamentos e preferências; vagas, fontes, histórico e o dicionário `skills` (só nomes normalizados) ficam. Nunca é automático. "Exportação do perfil" ficou coberta pela exportação completa de dados.
- Pendências da Fase 3 após estas correções: snapshots imutáveis do perfil por versão de currículo (PRO-05, com a Fase 5), enfileirar recálculo de matches (Fase 4), OCR de PDF escaneado (fora do escopo), bullets desenhados como gráfico em PDF entram como texto da descrição, e teste manual no app Tauri/Windows com arquivos reais (importação, exportar/importar dados, apagar perfil).

## Registro — Fase 3 (simplificação de Meu contexto a pedido do usuário) — 12/12/2026
- Competências viram chips: um campo de uma linha (Enter ou "Adicionar", vírgula para várias), duplicatas ignoradas sem diferenciar maiúsculas/acentos, remoção pelo X. Nível, anos, contexto, categoria e evidências saíram da tela; no banco continuam opcionais e são preservados ao salvar itens existentes. A importação de currículo/GitHub já gera competências por nome, que entram como chips.
- Removidos da tela: "Contexto livre" (dados pessoais), "Outro site" (links) e "Carga horária" (formação). Sem migration: as colunas continuam no schema (backups `.scoutbackup` antigos seguem importando) e valores já gravados são preservados, não apagados. Na importação, o site encontrado (ex.: blog do GitHub) só é proposto como portfólio quando não há portfólio.
- Supera, para a tela, a parte de PRO-04 "competência com nível, contexto de uso e evidência": o dado ainda pode ser guardado, mas não é pedido ao usuário. O matching (Fase 4) usa só o nome da competência.
- Certificações: campo "Validade" removido da tela a pedido do usuário (12/12/2026). Coluna `expires_at` mantida e valores existentes preservados; backups antigos continuam importando.
- Salvamento global do perfil (12/12/2026, pedido do usuário): saem os botões "Salvar seção"/"Descartar" de cada seção. Uma barra flutuante no centro inferior aparece quando há edição ("N seções com alterações", "Descartar", "Salvar tudo" com Ctrl+S) e mostra "Salvando…"/"Tudo salvo". Autosave 1,5 s após a última edição e também ao trocar de tela ou fechar a janela; só pergunta antes de sair se algo não pôde ser salvo. Tudo vai num único comando `save_profile_bundle` (dados pessoais, preferências e seções alteradas) em uma transação com uma única revisão; seções gravadas em ordem fixa (experiências e projetos antes das competências). Campos inválidos adiam o autosave sem roubar o foco; Ctrl+S mostra os avisos. Edições feitas durante a gravação não se perdem: o rascunho é rebaseado e itens novos recebem o id criado (sem duplicar no próximo save).
- Falso "perfil alterado em outra janela" (corrigido): o backend emite `profile:changed` antes de responder ao save, então o evento da própria gravação chegava com a revisão antiga ainda na tela. Agora eventos recebidos durante um save desta tela só são julgados ao final (o da própria gravação é ignorado). Alteração externa real: sem edições pendentes a tela recarrega sozinha; com edições, mostra o aviso e recarregar pede confirmação. Conflito de revisão continua bloqueando sobrescrita.
- Reinício do app em `tauri dev` (investigado em 12/12/2026): o app não grava nada dentro de `src-tauri` (dados ficam em AppData); o build de release rodou estável. Os reinícios vêm do watcher do `tauri dev`, que recompila e reabre o app a cada arquivo alterado em `src-tauri` (edições de código, `cargo fmt`, troca de branch). Evite editar/trocar de branch com o dev aberto, ou rode o executável de release para uso contínuo.
- Fase 4, matching (12/12/2026): cálculo local e determinístico em Rust, sem IA. Chave de cache por hash de fatos do perfil + vaga + regras (não pela revisão). Filtro de compatibilidade mínima fica no frontend como preferência local (padrão 70%), aplicado no SQL do `list_jobs`; vagas sem nota ou com cobertura abaixo de 50% nunca são escondidas. Inelegível por exclusão só aparece com "Mostrar todas".
- Fase 4, segunda entrega (12/12/2026): busca com FTS5 trigram (exige 3+ caracteres; abaixo disso, busca por trecho); índice fora da cópia de restauração. Nota por direcionamento usa só os cargos-alvo de cada um (competências de foco são mostradas, não mudam a nota). Radar de estudos é calculado sob demanda a partir do cache de matches, sem tabela própria; mostra sempre a amostra e não se apresenta como tendência de mercado.
