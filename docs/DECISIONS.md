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

## Registro — Fase 5, currículo otimizado por vaga (primeira entrega) — 12/12/2026
- PDF com Typst como biblioteca (`typst`, `typst-layout`, `typst-pdf`, `typst-svg` 0.15.1, Apache-2.0), escolhido após a PoC pedida em AI.md: compila sem DLL nem processo externo no Windows, uma página A4, acentos corretos, texto selecionável e extraível com `lopdf`, links clicáveis e fontes embutidas no PDF (cerca de 9 ms e 18–29 KB por currículo na PoC). O modelo `.typ` é fixo e lê o currículo de um JSON (`json("/data.json")`): texto do perfil ou da vaga nunca é interpretado como marcação (teste com `#`, `$`, `*`, `[`). O "mundo" Typst só lê esse JSON: sem disco, rede ou pacotes.
- Custo no executável: a PoC isolada (Typst + cerca de 10 MB de fontes do `typst-assets`) gerou um `.exe` de 50 MB, ou 40 MB com `strip`/LTO/`opt-level="s"`; o app de release antes da Fase 5 tinha cerca de 24 MB. O acréscimo real no Scout (só 1,2 MB de fontes) ainda não foi medido. Aceito por ser local, sem DLL e sem custo; medir e otimizar o perfil de release na Fase 10.
- Fonte do currículo: Libertinus Serif (SIL OFL 1.1, quatro estilos, cerca de 1,2 MB), copiada de `typst-assets` para `src-tauri/fonts/` com a licença ao lado e embutida com `include_bytes!`. Não usamos o pacote `typst-assets` inteiro (≈10 MB de fontes). Fontes do sistema não são lidas, para o PDF sair igual em qualquer computador.
- Um layout por enquanto: `ats-classic` v1, uma coluna, títulos de seção convencionais, sem tabelas nem ícones. A prévia na tela é SVG gerado pelo mesmo Typst e exibido como `<img>` com URL `data:` (sem scripts, sem links ativos), então prévia e PDF são o mesmo layout.
- Uma página: o ajuste corta, nesta ordem, destaques das experiências mais antigas (até 2 por experiência), projetos, competências além de 10, fonte de 10,5 até 9,5 pt (mínimo legível) e, por último, os destaques da experiência mais antiga. Se ainda não couber, a tela mostra quantas páginas ocupa e "Salvar versão" fica bloqueado; o backend também recusa salvar mais de uma página. O que foi cortado é listado para revisão.
- Template sem IA sempre disponível: usa só fatos do perfil, nunca itens `private`. Ordena competências pelo que a vaga exige, depois pelo desejável, sobe as conquistas que citam o que a vaga pede e escolhe até 3 projetos. Título vem do cargo-alvo mais próximo do título da vaga (ou do headline). Requisitos da vaga que o perfil não comprova são listados à parte e não entram no currículo. Idioma PT/EN detectado pelo texto da vaga ou escolhido.
- IA só local (Ollama em `127.0.0.1:11434`); qualquer endereço que não seja loopback é recusado, sem proxy e sem redirecionamento. O contexto leva só itens `visible`: contato nunca vai (o renderizador o insere), `no_ai` e `private` ficam fora; a descrição da vaga vai marcada como conteúdo não confiável. A saída é JSON restrito por esquema e validada contra o perfil: título precisa ser um cargo-alvo/headline, competências só do perfil, e cada destaque só pode citar tecnologias e números que aparecem naquela experiência. Uma tentativa de correção; se falhar, o currículo sai do template e a tela diz o motivo. Datas, empresas, cargos e contato sempre vêm do perfil. Prompt versionado (`PROMPT_VERSION = 1`).
- Revisão obrigatória: gerar só devolve um rascunho; nada é salvo nem exportado sozinho. "Salvar versão" grava uma versão imutável (editar e salvar cria a próxima), com cópia do perfil (`profile_snapshots`, deduplicada por hash) e da vaga usados. Exportar PDF exige uma versão salva e sem edições pendentes; o arquivo vai para onde a pessoa escolher pelo diálogo nativo aberto pelo Rust e só o registro (nome, SHA-256, data) fica no banco: arquivos exportados nunca são apagados. Vaga com currículo salvo não pode ser apagada (`ON DELETE RESTRICT`).
- Tela: botão "Otimizar currículo para esta vaga" em cada vaga leva a `/resumes/<vaga>`. Na primeira visita abre a versão mais recente ou gera um rascunho sem IA. Edição de título, resumo, competências, destaques, descrição de projetos, formação, certificações, idiomas e tamanho da fonte; experiências e projetos podem sair da versão. Prévia atualiza 0,6 s após editar.
- Pendências da primeira entrega (as cinco primeiras resolvidas no registro seguinte): importação manual de vaga, DOCX, cartas e respostas, métrica ATS, cancelar geração com IA; ainda abertos: cache de geração por hash, modelos visuais e teste no app Tauri com Ollama real e com o perfil real.

## Registro — Fase 5, restante (13/12/2026)

- Importação manual de vaga (JOB-06, migration `0008_manual_jobs.sql`): texto colado ou link. O link é lido uma única vez pelo Rust (`SafeHttpClient::for_user_page`: só HTTPS, IP público fixado, sem proxy nem redirecionamento, até 3 MB) para extrair o JSON-LD `JobPosting`; LinkedIn, Indeed, Glassdoor, InfoJobs e Gupy nunca são lidos (só o link é guardado e a pessoa cola o texto). Tudo passa por uma prévia revisável (requisitos detectados, duplicata por hash de conteúdo ou URL) antes de `save_manual_job`; a vaga entra como as demais, com origem "Importada manualmente", e dispara o recálculo de compatibilidade.
- Tela "Currículos": lista de todas as vagas com currículo salvo (`list_resumes`), versões, origem da última e exportações.
- Cancelar geração com IA: `cancel_ai_generation` interrompe a chamada ao Ollama em andamento (uma por vez); nada é salvo e a tela volta ao estado anterior.
- Métrica ATS (`analyze_resume`): cobertura ponderada dos requisitos (obrigatórios 3×, desejáveis 1×), máximo alcançável só com o que o perfil comprova, requisitos presentes/omitidos/não comprovados e checagens (uma página, texto extraível do PDF com `lopdf`, e-mail, destaques, repetição excessiva). É estimativa local; não garante aprovação em nenhum sistema.
- DOCX (PoC): OOXML mínimo escrito à mão com `zip` e `quick-xml`, que o projeto já usa; `docx-rs` descartado para não adicionar dependência só para escrever ~6 partes XML. Uma coluna, estilos nativos Título/Título 1, marcadores em texto, links por relationships, A4 com as margens do PDF, Calibri. As fontes não são embarcadas, então caber em uma página depende do editor; a tela avisa e o PDF segue como versão fiel. Sem Word/LibreOffice nesta máquina: validado por teste (ZIP, XML bem formado, escape, links), não aberto em editor. Migration `0009_resume_exports_docx.sql` recria `resume_exports` para aceitar `docx` (a 0007 não foi alterada).
- Cartas de apresentação e respostas a perguntas (migration `0010_cover_letters.sql`, tela `/resumes/$jobId/letters`): mesmas regras do currículo. Sem IA, a carta é montada com frases fixas, resumo, competências comprovadas que a vaga pede e as duas conquistas mais ligadas a ela; a resposta reúne resumo e as conquistas mais ligadas à pergunta e à vaga, para a pessoa completar. Com IA local, o texto livre é checado (tecnologias e números precisam estar no perfil; título e empresa da vaga podem ser citados) com uma correção, e se ainda falhar volta ao texto sem IA com aviso. A pergunta é tratada como conteúdo, não instrução. Nome e contato da assinatura vêm do perfil, nunca da IA. Salvar cria versão imutável com cópia do perfil; exportar PDF (modelo Typst `letter.typ`) e copiar.
- Pendências da Fase 5: cache de geração por hash, modelos visuais, DOCX aberto em Word/LibreOffice, teste no app Tauri com Ollama real e perfil real, e leitura de link em site real (só testada com fixtures).

## Registro — Fase 6, scheduler (primeira entrega) — 13/12/2026

- Branch `feat/fase-06-scheduler`, criada a partir de `feat/fase-05-resume` depois do push e dos PRs empilhados das Fases 2 a 5 (#5 a #8), autorizados pelo usuário em 13/12/2026.
- Agendador (`src-tauri/src/scheduler.rs`): laço Tokio iniciado no `setup`, sem fila remota nem tabela nova. Coleta inicial 20 s após abrir e depois a cada intervalo da fonte (`interval_seconds`, padrão 1 h), enquanto o processo estiver aberto. Uma fonte por vez, reaproveitando a mesma rotina da coleta manual (`run_collection`, com `trigger` `startup`/`scheduled`), portanto mesmos limites, lease por fonte, cooldown de domínio, cota e pré-checagem de espaço. Varredura a cada 30 s; atrasos (app fechado ou PC dormindo) viram uma única coleta por fonte.
- Backoff: após falhas seguidas, a espera dobra até 8× o intervalo; pausas pedidas pela fonte (`next_run_at`, Retry-After) sempre são respeitadas, inclusive em "Atualizar todas". Sem rede em todas as fontes da rodada: estado "offline", nova tentativa em 5 min dobrando até 1 h; vagas não são encerradas.
- Pausa geral guardada em `app_metadata` (`scheduler_paused_until`, sem prazo = `i64::MAX`), por 1 hora ou até retomar; sobrevive a reinícios. "Atualizar todas agora" é pedido explícito e roda mesmo pausado.
- Recuperação: ao abrir, coletas que ficaram `running` viram `cancelled` com erro `interrupted` (idempotente); nenhuma vaga é encerrada por isso.
- Bandeja (feature `tray-icon` do Tauri, já presente no lockfile): fechar a janela só a esconde; menu com status, abrir, atualizar todas, pausar 1 h, pausar até retomar, retomar e sair. Clique esquerdo abre a janela; segunda instância também a mostra.
- Tela Atividade substitui o placeholder: status do agendador (fonte em coleta, última rodada, offline), atualizar todas, pausar/retomar e histórico com a origem (manual, ao abrir, automática). Evento `scheduler:updated`.
- Abrir com o Windows (`tauri-plugin-autostart` 2.7, Apache-2.0/MIT; no Windows só acrescenta `auto-launch` e `windows-registry`, MIT): opcional e desligado por padrão, grava só a entrada do usuário atual (HKCU Run) com `--minimized`, e assim o app abre escondido na bandeja. Ligado/desligado em Configurações > Segundo plano, lido do próprio Windows (sem cópia no banco).
- Notificações (`tauri-plugin-notification` 2.8, Apache-2.0/MIT; no Windows usa `notify-rust`/`tauri-winrt-notification`): só depois de rodada automática que trouxe vagas novas, com a contagem e quantas têm nota 70+ ("5 vagas novas, 1 com alta compatibilidade"); nenhum dado da vaga ou do perfil vai no texto. Ligadas por padrão, desligáveis em Configurações (`app_metadata.notify_new_jobs`). Coleta manual não notifica.
- Armazenamento (`storage.rs`): Configurações mostra o espaço usado por área em relação à cota de 5 GB (bytes reais, sem seguir links). Limpeza segura ao abrir e a cada 24 h pelo agendador, idempotente e só em arquivos internos conhecidos: snapshots `pre-migration-*`/`pre-restore-*` em `recovery/` além dos 7 mais recentes (o mais novo nunca sai; nomes desconhecidos ficam), cópias `*.partial` abandonadas há mais de 24 h em `recovery/staging/` e cache `cache/http` e `cache/collectors` com mais de 24 h. Banco, documentos, backups, temporários de exportação (já limpos por `data_transfer`) e exportações externas nunca são apagados.
- Fila genérica com leases não foi criada: hoje a única tarefa em segundo plano é a coleta, que já tem lease por fonte (`SourceLease`) e recuperação ao abrir. A fila entra quando houver outra tarefa automática (backup diário na Fase 9, por exemplo), sem tabela antecipada.
- Fase 6 fechada nesta entrega quanto ao ROADMAP (horária/ao abrir, bandeja, autostart, pausa/offline, atividade, cota e limpeza segura). Ficam para depois, do SCHEDULER.md: modos econômico/jogo e de recursos, horário de silêncio, avisos de cota a 80/90% com bloqueio a 100% na interface, e testes de suspensão do PC/relógio. Bandeja, autostart e notificação não foram testados no app Tauri real.

## Registro — Fase 8, fontes pré-cadastradas e busca pelo perfil — 14/12/2026

Pedido do usuário (14/12/2026): "o app recebe meu currículo e já busca vagas compatíveis com cargos e habilidades, sem preenchimento"; escolha "Catálogo + APIs públicas" (gratuito, sem scraping).

- Catálogo embutido versionado em `src-tauri/catalog/sources.json` (versão 1, conferido em 14/12/2026). Vem no app, mas nada é consultado até a pessoa confirmar no assistente "Encontrar vagas para o seu perfil" (`/sources/find`): um passo, resumo do que será consultado, termos de cada API e botão "Ativar e buscar". Essa confirmação substitui, para fontes do catálogo, a validação manual por amostra; fontes cadastradas à mão continuam com o fluxo antigo.
- Filtro das fontes do catálogo vem do perfil: cargos das direções de carreira (por prioridade) ou, sem direções, das experiências; senioridade só se o perfil disser (mantendo títulos sem senioridade); remoto no Brasil liberado. Rodar o assistente de novo atualiza só os filtros marcados como do catálogo; filtros feitos à mão são preservados.
- APIs incluídas (sem chave, termos lidos em 14/12/2026). Todas pedem crédito e link de volta: cada vaga mostra a fonte e abre a página original da vaga no site da fonte.
  - Himalayas (`himalayas.app/jobs/api/search?q=…`): busca pelo cargo; cache de 1 h respeitado (coleta por hora); não repassar a agregadores.
  - Remotive (`remotive.com/api/remote-jobs?limit=500`): máximo 4 consultas/dia → coleta a cada 6 h, uma requisição; vagas com 24 h de atraso; o feed público tinha só 12 vagas no teste; proibido repassar a Google Jobs e similares.
  - Jobicy (`jobicy.com/api/jobs?count=50&tag=…`): busca pelo cargo, até 3 termos por coleta; crédito ao Jobicy.
  - Remote OK (`remoteok.com/api`): feed completo filtrado localmente; mencionar Remote OK e linkar a vaga; não usar o logo.
- Descartadas: Arbeitnow (sem busca, quase só vagas na Alemanha, uso livre apenas não comercial) e Get on Board (API respondeu, mas a documentação não carregou e a página de termos deu 404; termos não verificáveis). **Conflito sinalizado:** D29 colocava Get on Board como primeira fonte nova "após validar termos"; como os termos não puderam ser validados, ela fica fora até o usuário decidir.
- Empresas (13), cada uma conferida com requisição real à API pública do ATS em 14/12/2026, inclusive que todos os links de vaga ficam no domínio do ATS e que a resposta cabe no limite de 10 MB: QuintoAndar, Wildlife Studios, VTEX, Wellhub (`gympass`), EBANX, Stone, Inter, C6 Bank, XP Inc., Jusbrasil, Agibank (Greenhouse), CI&T (Lever), GitLab (Greenhouse, remoto global). Fora: Nubank (board vazio), BTG Pactual (links de vaga em domínio próprio, o coletor rejeitaria a lista inteira), Neon (só banco de talentos) e dezenas de slugs que não existem nos três ATS.
- Termos de busca: cargos em português viram termos em inglês (desenvolvedor → developer, dados → data, etc.), no máximo 3 por coleta; só esses termos saem do computador. O filtro local por título casa cargos em português com títulos em inglês. Habilidades ordenam pelo matching existente; sem IA obrigatória.
- Migration `0011_api_sources.sql` amplia o CHECK de `job_sources.adapter`. Como `job_sources` tem filhas com `ON DELETE RESTRICT` e o sqlx 0.8.6 roda migrations sempre em transação (ignora `-- no-transaction` no SQLite), recriar a tabela falharia; foi usado o procedimento documentado do SQLite para mudanças que não alteram o conteúdo em disco (`writable_schema`), com trava que faz a migration falhar se a troca não ocorrer e DDL que força as outras conexões a relerem o esquema. Testado na atualização de um banco v2 com dados.
- Pendências que dependem do usuário: Adzuna e Jooble exigem cadastro e chave (não incluídas); Get on Board aguarda termos; ampliar a lista de empresas.

### Botão "Atualizar vagas" e senioridade (14/12/2026)
- Pedido do usuário: botão "Atualizar vagas" no cabeçalho de Vagas. Reaproveita `collect_all_now` (mesmas cotas, pausas pedidas pelas fontes e limites). `SchedulerStatus` ganhou `cycleDone`, `cycleTotal` e `lastCycleNew` para mostrar "Atualizando… N de M fontes" e, no fim, "X vagas novas" ou o aviso de sem conexão. Um pedido explícito sem fonte para coletar agora conta como rodada concluída sem vagas novas. Sem fonte ativa, o botão leva a "Encontrar vagas para o seu perfil".
- O seletor de senioridade no topo de "Meu contexto" foi desfeito a pedido do usuário ("já tem a opção de preferência de vagas na mesma tela"): a senioridade desejada continua em "Preferências de vagas", como antes.

## Registro — Fase 7, candidaturas — 14/12/2026
- **Registro sempre explícito.** "Registrar candidatura" na vaga, ou candidatura externa. Abrir o link da vaga não cria nem altera candidatura, e nada é enviado a ninguém. Uma candidatura por vaga coletada: um segundo pedido leva à existente.
- **Snapshots.** Cargo, empresa, link e fonte são copiados no registro e podem ser editados; mudanças posteriores na vaga não mexem neles. Vaga encerrada ou sumida não encerra nem arquiva a candidatura.
- **Versão exata.** A candidatura aponta para uma `resume_versions.id` (e uma carta) da mesma vaga, validado no Rust. As chaves RESTRICT impedem apagar a versão enviada.
- **Etapas.** As 10 etapas do APP-01 vêm como padrão. "Marca envio" (padrão: Candidatado) grava a data de envio na primeira vez e sugere um lembrete de follow-up em 7 dias. Etapas finais têm tipo (contratado, reprovado, desistência).
- **Retorno nas estatísticas.** Conta como retorno qualquer mudança de etapa depois da data de envio. Agrupamentos: fonte, mês do envio, currículo (com/sem versão do Scout) e cargo normalizado (sem senioridade).
- **Agenda e lembretes.** Os compromissos sugerem um lembrete 24 h antes, que acompanha mudanças de horário até ser entregue. Um laço leve (60 s) entrega os lembretes vencidos uma única vez enquanto o app está aberto, inclusive na bandeja. Respeita a opção de notificações.
  - A notificação traz só a contagem ("2 lembretes de candidaturas"), como a de vagas novas: a central do Windows guarda o texto.
- **ICS.** RFC 5545 com UID estável (reexportar atualiza o evento no calendário), horários em UTC, escape e dobra de linhas, e `STATUS:CANCELLED` para cancelados. O arquivo vai para o local escolhido no diálogo nativo. Não há integração com Google/Outlook.
- **Kanban acessível.** Arrastar e soltar com o mouse; pelo teclado, cada cartão tem botões de etapa anterior/próxima e uma lista de etapas. A tabela usa a mesma lista.
- "Apagar perfil" não apaga candidaturas: elas não são dados do perfil.

## Registro — correções após teste no app (14/12/2026)
- **Compatibilidade mínima vale sempre.** Causa do bug: pela regra da Fase 4, vagas sem nota ou com cobertura abaixo de 50% ("análise incompleta") nunca eram escondidas. Por isso apareciam vagas abaixo de 50% com o corte ligado. A pedido do usuário, a regra mudou: com corte, só aparecem vagas com nota calculada ≥ corte e não inelegíveis. A tela mostra "N vagas ocultas pela compatibilidade mínima (X com análise incompleta ou sem nota)" e um atalho "Mostrar todas". O filtro e a contagem são feitos no SQL (`list_jobs` e `count_hidden_jobs`) e compartilham as mesmas condições.
- **Ordenar vagas.** `list_jobs` aceita `sort`: compatibilidade maior primeiro (padrão), menor primeiro, mais recentes e empresa (A–Z). Vagas sem nota ficam no fim nas ordens por compatibilidade. O desempate é pela data de descoberta e pelo id. A escolha fica salva neste computador. Só "Mais recentes" agrupa a lista por dia.
- **Currículo em um idioma só.** Causa da mistura: o idioma escolhido (ou o da vaga) trocava só os rótulos do template, as datas e os níveis. O texto do perfil (cargo, resumo, conquistas, projetos, formação e nomes de idioma) ficava como foi escrito. Com a IA, ela só reescrevia resumo e alguns destaques, e o título precisava ser um dos cargos do perfil, em português. Regra nova:
  - O currículo tem um único idioma.
  - Sem IA local, ele sai no idioma do conteúdo do perfil (`profile_language`). Se outro idioma foi pedido, a tela avisa: "o conteúdo do seu perfil está em português; para gerar em inglês é preciso a IA local para traduzir".
  - Com IA local e idiomas diferentes, a IA precisa traduzir título, resumo, os destaques de todas as experiências, as descrições dos projetos e as linhas de formação. A validação continua sem permitir termos ou números novos e recusa tradução parcial.
  - Se a tradução falhar, o currículo volta ao idioma do conteúdo, com aviso.
  - Nomes de idiomas comuns (Inglês/English etc.) seguem o idioma do currículo.
  - Cartas não mudaram.

## Registro — Fase 9, Robustez (14/12/2026)
- **Backups automáticos** (`backups.rs`):
  - O agendador grava `backups/scout-auto-AAAAMMDD-HHMMSS.scoutbackup` uma vez a cada 24 h. Usa a mesma exportação validada (VACUUM INTO, `integrity_check`, manifesto com SHA-256). Fica ligado por padrão e pode ser desligado em Configurações (`app_metadata` `backup.auto_enabled`).
  - Retenção: só depois de um backup novo ser gravado e relido, saem os válidos além dos 7 mais novos. O mais novo nunca sai. Arquivos com nome desconhecido ou corrompidos não são tocados.
  - Uma falha (sem espaço, por exemplo) fica registrada, aparece em Configurações e é tentada de novo no dia seguinte.
  - Botões "Fazer backup agora" e "Restaurar…". "Restaurar…" aceita só nomes da lista, nunca caminhos vindos da tela, e reaproveita a conferência e o snapshot de segurança da importação.
- **Backup com senha: cancelado pelo usuário (14/12/2026).** Chegou a ser feito no PR #13 (Argon2id + ChaCha20-Poly1305), mas foi retirado junto com o PIN, a pedido do usuário: "cancela a ideia de pin/senha". As dependências `argon2` e `chacha20poly1305` saíram. Um arquivo com o cabeçalho `SCOUTENC` é recusado com a mensagem "exportado com senha, opção que foi retirada; exporte de novo sem senha". O arquivo exportado (`.scoutbackup`) continua sem criptografia e contém dados pessoais.
- **Modo de recuperação** (`recovery.rs`):
  - Entra no modo quando o banco existente não abre, falha no `PRAGMA quick_check` ou a migration falha. O app abre sem coletores e sem lembretes, mostra o motivo e lista os backups da pasta e os snapshots `pre-migration-*`/`pre-restore-*`.
  - Restaurar: a cópia é conferida (integridade, ledger de migrations, chaves estrangeiras) e migrada. O banco atual, com WAL e SHM, é movido para `recovery/broken-<n>/`, nunca apagado. A cópia entra no lugar e o app reinicia. Se a troca falhar, o original volta.
  - Nunca se cria um banco vazio por cima de um banco danificado.
- **Cota cheia:** com uso ≥ cota (5 GB), o agendador não coleta nem faz backup automático, e "Atualizar vagas" explica o motivo. Nada é apagado para abrir espaço.
- **Pendentes na Fase 9:**
  - **PIN opcional** (SYS-05/D11): cancelado pelo usuário em 14/12/2026 (respondeu "Deixar de fora" e depois "cancela a ideia de pin/senha"). O app não tem PIN nem login; os dados ficam protegidos pela conta do Windows.
  - **Updater:** passa para a Fase 10 como pendência a decidir com o usuário. Exige chave de assinatura fora do repositório e um canal de releases.
  - **Credenciais no Credential Manager:** sem API key externa hoje, nada a guardar.

## Registro — Fase 10, polimento e distribuição (14/12/2026)
- **Visão geral:** substitui o placeholder. Enquanto faltar algo, mostra "Primeiros passos" na ordem: perfil (nome e experiência ou competência), fontes ativas e vagas. Depois mostra as vagas mais compatíveis, as candidaturas em andamento com os próximos compromissos e a última coleta.
- **Sobre:** versão, "Abrir pasta de dados" e licenças de terceiros: 562 crates Rust (dependências normais para Windows x64) e 30 pacotes npm de produção. A lista é gerada por `scripts/third-party-licenses.ts` e carregada só nessa página. Não há licença copyleft (GPL/LGPL/AGPL) na lista.
- **Desempenho:** as páginas secundárias carregam sob demanda. O pacote inicial caiu de 702 kB para 533 kB (174 kB gzip); o resto é React, o roteador, o React Query e os ícones.
- **Acessibilidade:** link "Pular para o conteúdo" e `main` focável.
- **Instalador:** NSIS para o usuário atual (sem administrador), em português, com o bootstrapper do WebView2 só quando ele falta. O perfil release usa `strip` e LTO "thin".
  - Medido em 14/12/2026: `Scout_0.1.0_x64-setup.exe` com 17,9 MiB e `scout.exe` com 67,7 MiB. A maior parte do executável é o Typst, com as fontes embutidas para o PDF do currículo.
  - Build release de cerca de 11 min nesta máquina. O instalador não é assinado (aviso do SmartScreen) e nada foi publicado.
- **Pendente, decisão do usuário:** atualização automática (Tauri updater). Exige um par de chaves de assinatura guardado fora do repositório e um canal de publicação, como GitHub Releases. Até lá, a atualização é manual: rodar o instalador novo preserva os dados.
- **Não verificado:** instalação num Windows limpo e leitores de tela reais.

## Registro — Atualização automática (14/12/2026)
O usuário escolheu "Configurar atualização automática". O card dizia que publicar a versão continua sendo um passo dele.
- **Plugin:** oficial `tauri-plugin-updater` 2.14.1 (Apache-2.0 OR MIT). Acrescenta só `minisign-verify`, `tar`, `filetime` e alguns crates de sistema, sem telemetria.
- **Sem acesso pelo React:** o React não chama o plugin, então a capability do frontend não ganhou permissão nova. Ele usa quatro comandos Rust próprios: `get_update_settings`, `set_update_check_on_start`, `check_for_updates` e `install_update`.
- **CSP e allowlist HTTP:** a CSP não mudou, porque a rede passa pelo Rust.
- **Endpoint:** `https://github.com/leonardonasc/scout-jobs/releases/latest/download/latest.json` (repositório público). A requisição não leva dados do usuário.
- **Assinatura:** cada atualização precisa da assinatura minisign da chave do projeto. Com `requireSignedVersion`, a assinatura também precisa trazer a versão anunciada, o que bloqueia rebaixar para uma versão antiga assinada.
  - A chave privada fica em `C:\Users\Leonardo\.scout-signing\`, fora do repositório; só a chave pública está no `tauri.conf.json`.
  - Os artefatos do updater só são gerados com `tauri.release.conf.json`. Assim, o build comum não exige a chave.
- **Verificar ao abrir:** ligado por padrão, no máximo uma vez a cada 24 h (`app_metadata` `updates.check_on_start` e `updates.last_check_ms`). Desliga em Configurações. Falha nessa checagem fica em silêncio. Se achar versão nova, só mostra o aviso no topo e o card.
- **Instalar:** só pelo clique da pessoa, depois de uma confirmação. Antes, o app grava um backup de origem "update", que entra na retenção normal dos 7 mais recentes. Se o backup falhar, não instala. Depois baixa com progresso, confere a assinatura e roda o NSIS em modo passivo, que fecha e reabre o app.
- **Erros mostrados:** offline, sem release, assinatura inválida, plataforma não suportada e falha genérica. Os detalhes técnicos não aparecem na tela.
- **Não implementado:** rollback automático do binário. Para voltar, a pessoa reinstala a versão anterior; os dados ficam e o backup de antes da atualização está na lista.
- **Publicação:** passo a passo em `docs/RELEASING.md`. O workflow `.github/workflows/release.yml` é manual (workflow_dispatch), cria a release como rascunho e depende de secrets que o dono cadastra. Nenhuma release foi publicada e nenhum secret foi cadastrado.

## Registro — "Somente Brasil (estrito)" (14/12/2026)
Pedido do usuário: "quero só específico e estrito do Brasil por enquanto".
- **Causa das vagas de fora:** o filtro de coleta só reconhecia três países no local (Brasil, EUA e Canadá). "India", "Poland", "UK" e "Remote (worldwide)" ficavam sem país e passavam.
  - Diagnóstico no banco de desenvolvimento: 97 vagas, cerca de 26 do Brasil.
  - Himalayas: 36 de 41 de fora. GitLab: 16 de 16 de fora. Jobicy: 12 de 13 de fora.
- **Regra** (`brazil.rs`, versão 1). Cada vaga recebe `jobs.brazil_scope` (migration 0013):
  - `br`: o local cita o Brasil, uma cidade, um estado ou uma sigla de UF sem conflito com siglas dos EUA; ou o país estruturado da fonte é BR; ou o local é genérico e o texto cita Brasil, CLT, CNPJ ou vale-refeição.
  - `outside`: país estrangeiro, cidade ou região de fora, sigla de estado dos EUA, país estruturado diferente de BR, ou restrição explícita do tipo "US only".
  - `unknown`: o resto ("Remote (worldwide)", "LATAM", "Americas" sem citar o Brasil, local vazio).
  - O texto do local citando o Brasil vale mais que um país estruturado divergente.
  - A classificação roda ao abrir (backfill idempotente; refeita quando a versão da regra muda) e a cada gravação da coleta.
- **Preferência:** `app_metadata` `jobs.brazil_only`, ligada por padrão.
  - Na coleta, vaga `outside` não é gravada. A `unknown` é guardada e fica escondida.
  - Na lista, só aparecem as `br`. As vagas importadas à mão sempre aparecem.
  - Nada já salvo é apagado. A tela mostra quantas vagas ficaram ocultas e tem o atalho "Mostrar também as de fora", que desliga o filtro.
- **Assistente de fontes:** cada fonte do catálogo tem `brazilCoverage`.
  - `global` (Himalayas, Remotive, Jobicy, Remote OK, GitLab): não vem marcada e mostra aviso.
  - `mixed` (VTEX, Wellhub, EBANX, CI&T, QuintoAndar): mostra aviso de que só as vagas do Brasil aparecem.
  - As fontes globais continuam no catálogo para quem desligar o filtro; nenhuma fonte já ativa foi desligada.

## Registro — Gupy, Indeed, Google Jobs, Glassdoor e Trabalha Brasil (14/12/2026)
Pedido do usuário: adicionar vagas desses sites. Regra do projeto: só fonte gratuita, com API ou feed oficial, ou leitura permitida pelos termos e pelo robots.txt; sem scraping proibido e sem serviço pago (Apify etc.). Fontes primárias lidas em 14/12/2026:

| Site | Automático? | Motivo e evidência |
|---|---|---|
| Gupy | Não (só link) | A API oficial exige token: "The Gupy API is available to customers on the Premium and Enterprise plans" (developers.gupy.io/reference/authentication), e o token é da empresa contratante. Não há endpoint público documentado. Os termos de uso não foram encontrados (gupy.io/termos-de-uso → 404). Os robots.txt de portal.gupy.io e de páginas de empresa (ex.: ciandt.gupy.io) não bloqueiam vagas, mas robots.txt não é autorização. **Decisão pendente do usuário:** ler as páginas públicas de carreira de empresas brasileiras na Gupy. |
| Indeed | Não (só link) | robots.txt (br.indeed.com) tem "Disallow: /viewjob" e "Disallow: /rc/" para qualquer robô. Os termos limitam o uso a "personal, non-commercial purpose of seeking employment". Não foi encontrada API pública gratuita de busca: docs.indeed.com devolveu 403. |
| Google Jobs | Não (só link) | google.com/robots.txt tem "Disallow: /search", e os termos proíbem "using automated means to access content ... in violation of the machine-readable instructions". A Custom Search JSON API "is closed to new customers". Cloud Talent Solution serve para indexar vagas próprias, não para buscar as de terceiros. |
| Glassdoor | Não (só link) | robots.txt (glassdoor.com.br) bloqueia "/jobview/", "/search/" e "/job-listing/details.htm" para qualquer robô. Os termos e a página de API devolveram 403; não há API pública confirmada. |
| Trabalha Brasil | Não (só link, por ora) | Não tem API nem RSS. O robots.txt não bloqueia /vagas-de-emprego para robôs genéricos, mas bloqueia robôs de IA e de scraping ("BOTS DE TREINAMENTO DE IA E SCRAPING (Bloqueados para proteger dados)"). Os termos (26/03/2025) proíbem "qualquer tipo de uso ou reprodução, comercial ou não, do conteúdo" da plataforma sem consentimento; o conteúdo do usuário fica de fora dessa cláusula. Não há permissão clara. |

Em todos, a importação manual continua: colar o texto da vaga, ou o link, que fica guardado só como link (`LINK_ONLY_SITES` em `manual_import.rs`, agora com Google e Trabalha Brasil). A busca no navegador fica com a pessoa.

## Registro — Gupy: páginas públicas de uma lista curta de empresas (14/12/2026)
- **Decisão do usuário:** no card "Ler páginas públicas de empresas na Gupy, mesmo sem permissão escrita?", ele escolheu "Ler uma lista curta de empresas".
- **Risco aceito:**
  - A Gupy não tem API pública gratuita; a API oficial é paga e só para empresas clientes.
  - Os termos de uso não foram encontrados (gupy.io/termos-de-uso dá 404).
  - O robots.txt dos subdomínios não proíbe a listagem, mas não há autorização escrita, e a Gupy pode mudar a página ou bloquear a qualquer momento.
- **Empresas:** 7, validadas por requisição real em 14/12/2026, todas com página pública com vagas e robots.txt sem bloqueio.
  - Stefanini (192 vagas), Compass UOL (11), Softplan (5), Zenvia (3), Sicredi (805), Localiza&Co (779) e Globo (16).
  - Ficaram de fora as testadas sem página na Gupy (404): ciandt, totvs, zup, picpay, olist, dbserver, neoway, sinqia, locaweb, contaazul, rdstation, movile, ifood, senior, sankhya, cwi, dti, ilegra, involves, matera, luizalabs, magalu, btgpactual, unimed, natura, bry.
  - Também ficou de fora a Conductor, que tem página na Gupy mas nenhuma vaga aberta.
- **O que é lido**, só de `https://{empresa}.gupy.io`:
  - `/robots.txt`, conferido a cada coleta (proibiu `/`, não coleta; proibiu `/jobs`, não abre detalhes);
  - `/`, a listagem pública, usando o JSON que a própria página embute (`__NEXT_DATA__`): id, título, cidade, UF, país e modalidade;
  - `/jobs/{id}`, o detalhe com descrição, responsabilidades, requisitos e data. Só para vagas do Brasil cujo título bate com os cargos do perfil, no máximo 5 por empresa a cada coleta.
  - Os caminhos ficam numa allowlist no código. Nada de login, candidatura, `/candidates` ou `/companies`, nem endpoints internos.
- **Ritmo:**
  - uma requisição por vez para toda a Gupy (as empresas entram em fila) e 8 s entre requisições;
  - cada empresa a cada 6 horas, com no máximo 7 requisições por coleta;
  - com as 7 empresas ligadas, são até cerca de 49 requisições a cada 6 horas (cerca de 8 por hora);
  - descrições já lidas ficam em cache enquanto o app está aberto;
  - 429 ou 403 encerram a coleta sem nova tentativa e pausam todas as empresas da Gupy por 12 horas.
- **Não implementado:** ETag/If-Modified-Since. A listagem da Gupy responde `Cache-Control: private, no-store`, e o cliente HTTP do app ainda não guarda validadores. O cache de descrições cobre a maior parte do ganho.
- **Identificação:** o User-Agent é `Scout/<versão> (app local de busca de vagas; +https://github.com/leonardonasc/scout-jobs)`. Vale para todas as fontes.
- **Atribuição:** cada vaga guarda o link `https://{empresa}.gupy.io/jobs/{id}` e aparece com a fonte "Empresa (Gupy)".
- **Filtros:** cargos do perfil, "Somente Brasil" (vagas de outro país ficam com o país no local e são classificadas como de fora) e o resto da coleta, como as outras fontes.
- **No assistente:** as 7 empresas vêm desmarcadas (`optIn`), com o aviso "Sem API oficial…" e os termos "Gupy (páginas públicas de empresas) — sem API oficial".
- **Como desligar:**
  - `collectors_gupy::ENABLED = false` tira as empresas do catálogo e recusa a coleta;
  - remover uma entrada de `catalog/sources.json` tira uma empresa;
  - a pessoa pode pausar cada fonte na tela Fontes.
- **Importação manual:** um link `gupy.io` colado na importação manual continua guardado só como link.
- **Migration** `0014_gupy_sources.sql`: amplia o CHECK de `job_sources.adapter` com `gupy`, pelo mesmo procedimento da 0011.

## Ajustes no perfil e na lista de vagas (14/12/2026)

Pedido da pessoa testando o app instalado.

- **Experiência: "Conquistas" virou "Descrição".**
  - A tela tem só a descrição (texto livre, várias linhas, até 10 mil caracteres).
  - Conquistas antigas entram no fim da descrição, uma por linha com "• ", sem perda (migration 0015 para o banco; o backend repete a junção ao salvar, para backups e JSON antigos).
  - Currículo, cartas e matching passam a usar a descrição. A importação de currículo põe os itens com marcador na descrição.
- **Stacks detectadas na descrição.**
  - Usa o dicionário do matching (comando `detect_stacks`, só leitura), com as variações dele ("Node" → Node.js). "Next" sozinho vira Next.js só quando o texto também cita React, TypeScript, JavaScript ou Node.
  - Ao digitar, entram só as tecnologias que passaram a aparecer na descrição e ainda não estão nas stacks; nada é apagado nem repetido. Uma stack removida pela pessoa só volta se ela escrever a tecnologia de novo.
  - Ao abrir uma experiência já salva, nada muda sozinho: as detectadas que faltam aparecem como sugestão ("A descrição cita X. Adicionar às stacks").
  - A importação de currículo já traz as stacks detectadas. As stacks viraram chips (Enter adiciona, × remove); as detectadas têm borda tracejada e um aviso discreto.
- **Datas de cursos e certificações: mês e ano, ou só o ano.**
  - Tela com mês opcional ("Só o ano") e ano; a lista mostra "dezembro de 2023" ou "2023".
  - Só o ano é gravado como `AAAA-00`; o mês nunca é inventado. Antes, um ano sozinho virava janeiro (início) ou dezembro (fim) com aviso de estimativa; em formação isso deixou de acontecer.
  - A importação lê 12/2023, dez/2023, Dec 2023, "dezembro de 2023", 2023 e "concluído em 2023".
- **"Análise incompleta" explica o motivo** ao passar o mouse ou focar, separando vaga e perfil, com a cobertura e o link para Meu contexto (detalhes em MATCHING.md).
- **GitHub: projetos sem descrição.** A importação traz nome, link, linguagens e tópicos (como stacks); a descrição do repositório não é lida. Projetos já salvos não mudam.


## Migrations sempre em LF (14/12/2026)

- **Causa do problema:** o sqlx grava no banco o checksum dos bytes de cada migration. Um build feito num checkout do Windows com `core.autocrlf` (arquivos em CRLF) embutia checksums diferentes dos de um build com LF, com o mesmo SQL. Instalado por cima, o app abria em modo de recuperação ("checksum diferente") e recusava backups do build anterior ("histórico de versões não compatível").
- **Regra:** `.gitattributes` força `*.sql` em LF em qualquer checkout. Migration aplicada continua imutável.
- **Tolerância:** ao abrir o banco e ao importar um backup, um checksum que só difere no fim de linha (LF/CRLF do mesmo SQL) é aceito, e o histórico é alinhado ao do build atual. O schema e os dados não mudam. SQL realmente diferente continua recusado.
- **Mensagens:**
  - Backup mais novo informa a versão dos dados do arquivo e a do app.
  - Migration alterada informa qual etapa difere.

## Cargos-alvo, tela de Vagas e projetos compactos (14/12/2026)

Pedido do usuário: "Direcionamentos e cargos-alvo tá muito confuso", tela de Vagas melhor e projetos ocupando menos espaço.

- **Cargos-alvo em lista única.** A tela de direcionamentos (nome, prioridade, cargos, competências em foco e objetivo) virou um quadro como o de Competências: Enter ou Adicionar, vários por vírgula, sem repetir, chips removíveis e sugestões (título do perfil, cargos das experiências e alguns comuns). Os dados antigos são juntados pela migration 0016, sem perder cargos (DATABASE.md). Objetivo e competências em foco ficam guardados, mas fora da tela. A busca de vagas continua lendo os cargos do direcionamento. Importar currículo ou GitHub não cria cargos sozinho: os cargos das experiências aceitas aparecem como sugestão.
- **Matching v4.** O critério Cargo guarda o cargo-alvo que mais combina (`bestRole`). A nota "por direcionamento" saiu da tela (MATCHING.md).
- **Vagas.** Uma barra só para pesquisa, ordenação e lista/grade, com os filtros compactos (Somente Brasil, senioridade, modalidade, mínimo de %, local) e os filtros ativos como chips removíveis. Cartão compacto com a nota em destaque, selos, fonte e data, e ações em ícones (abrir, currículo, candidatura). A visualização escolhida fica no armazenamento local. Favoritar e ocultar vagas não existem no backend e não foram criados aqui.
- **Projetos e experiências.** Projetos viram cartões pequenos (nome, tipo, até 4 stacks, link curto, que não é clicável porque links externos só abrem pelo backend). Editar abre um diálogo modal nativo, e há busca a partir de 7 projetos. Experiências ficam recolhíveis (as novas abrem). Os campos continuam montados para a validação do formulário: um campo inválido abre o item ou o diálogo. O autosave global não mudou.

## Dicas flutuantes em portal (14/12/2026)

O usuário relatou que o painel de "Análise incompleta" ficava preso dentro do cartão e pediu que os botões só com ícone mostrassem o nome ao passar o mouse.

- **Análise incompleta.** O painel ficava em `position: absolute` dentro do cartão e era cortado pelos vizinhos. Agora usa o Popover do Base UI, que já era dependência: fica num portal no `body`, numa camada acima de tudo (`.floating-layer`), vira para cima ou para o lado quando falta espaço e tem largura máxima com quebra de linha. Abre ao passar o mouse, ao clicar ou com Enter/Espaço. Esc fecha. Pelo teclado, o foco vai para o link "Completar em Meu contexto".
- **Nome dos botões só com ícone.** Há um componente único, `IconTooltips`, montado uma vez no AppShell. Ele observa o documento e, em qualquer botão ou link sem texto visível, mostra o `aria-label` (ou o `title`, ou `data-tooltip`) numa dica em portal com posição fixa. A dica aparece depois de 350 ms ao passar o mouse e na hora no foco pelo teclado. Some com Esc, clique, rolagem ou redimensionamento. Enquanto a dica está visível, o `title` nativo sai do elemento, para não aparecerem duas dicas. Assim, todo botão só com ícone do app, inclusive os futuros, ganha a dica sem precisar de um envoltório em cada um.
- **Teste de varredura.** Um teste percorre o código e falha se algum botão ou link só com ícone ficar sem `aria-label`.
- **Barra lateral.** A barra lateral não tem modo recolhido. Os links de navegação já mostram o nome.

