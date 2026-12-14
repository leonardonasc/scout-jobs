# Coletores e fontes

## Estratégia
Prioridade: adapter conhecido/API pública documentada e permitida -> RSS/Atom -> JSON-LD JobPosting -> HTML configurável autorizado -> navegador opcional autorizado -> manual. Descobrir não equivale a permissão. Respeitar termos, robots quando aplicável, autenticação, CAPTCHA, limites, escopo e direitos; não contornar restrições. Nenhuma fonte real foi validada neste pacote.

## Catálogo inicial a verificar
Greenhouse Job Board API, Lever Postings API e Ashby public job board API são primeiros candidatos; testar boards concretos e documentação. Páginas de carreiras com JobPosting; Remotar, TechTrampos, Sólides, GeekHunter, Get on Board, Remotive, Remote OK, Himalayas, Jobicy: verificar acesso permitido, limites, localização e disponibilidade antes de ativar. Gupy: integração autorizada ou manual; LinkedIn manual inicialmente. Não prometer integração só por URL. Priorizar Brasil e empresas locais. Descoberta diária via links de carreiras e plataformas autorizadas ou catálogo público; sugestões revisáveis, sem crawlear web indiscriminadamente ou usar buscador pago. Fontes exatas serão escolhidas/testadas na implementação.

## Mapeamento conservador dos adapters da Fase 2

- O board Greenhouse atual pode usar `job-boards.greenhouse.io`; ele é normalizado para a identidade canônica `boards.greenhouse.io`. `updated_at` não é tratado como data de publicação.
- Lever guarda `createdAt`, compromisso, modalidade, país e locais estruturados quando presentes. Ashby guarda `publishedAt`, tipo de emprego, modalidade, endereço e locais secundários. A ausência desses campos permanece desconhecida.
- As respostas públicas desses feeds não confirmam o nome da empresa. O Scout mantém a empresa desconhecida; o slug do board e o título não são usados como substitutos.
- A conversão de HTML usa parser HTML e remove nós de script, estilo, template e noscript; conteúdo puro permanece texto, com parágrafos preservados.
- Identificadores repetidos ou limites agregados de bytes encerram a coleta como parcial. Respostas 429/503 com `Retry-After` persistem o prazo em `next_run_at` sem retry em memória, impedindo retry manual antes do prazo. URLs Lever global e EU mantêm hosts canônicos distintos para evitar deduplicação entre namespaces sem evidência de identidade compartilhada.
- Senioridades selecionadas na configuração da fonte são combinadas por OR; os demais filtros de coleta continuam combinados por AND. Lista vazia significa todas as senioridades. O filtro de visualização da tela Vagas é independente e usa a mesma semântica.

## Configuração
Nome, URL, método, intervalo (60min padrão), escopo/filtros, política exaustiva, headers permitidos sem segredos, paginação, selectors/JSON paths, limites e estado. Detectar por hostname/path, metadados/feed, JSON-LD e amostra; preview e teste antes de ativar. HTML: item selector, title/company/link/detail/next selectors; API: array path, mapping e paginação; validar schema, URLs e tamanhos. Exportar JSON versionado com campos permitidos; importar somente após revisão; sem credenciais, scripts ou permissões implícitas.

## Contrato conceitual
```rust
#[async_trait::async_trait]
pub trait JobCollector: Send + Sync {
    fn supports(&self, source: &JobSource) -> bool;
    async fn validate(&self, source: &JobSource) -> Result<ValidationResult, CollectorError>;
    async fn collect(&self, source: &JobSource) -> Result<CollectionResult, CollectorError>;
}
```
Resultado: raw_jobs, pages_scanned, is_complete, warnings, scope_revision, evidence_of_end_of_listing. Cancelamento, limites e client compartilhado por contexto de execução. Registry e detector; adapters separados; fixtures por origem.

## Pipeline
Descobrir IDs/links -> filtro preliminar de cargos apenas quando certo -> extrair detalhes -> normalizar (título, empresa, tipo, localização, restrições, senioridade, salário, data, descrição plain, URL) -> validar -> filtro definitivo -> deduplicar -> persistência transacional -> enfileirar matching -> notificar/gerar currículo conforme configuração. Campos ausentes ficam desconhecidos; preservar localização não confirmada. Primeira descoberta não é publicação. Repetir coleta idempotente, não reprocessar descrição cujo hash relevante não mudou. Nunca armazenar tokens ou HTML bruto permanente.

## Paginação e rede
Suportar offset/page/cursor/next URL conforme adapter; limites de páginas/itens/bytes/tempo, detectar ciclos e cursores repetidos; cancelamento e falhas marcam incompleto. Redirecionamentos validados, HTTPS por padrão, timeout inicial 30s, 1 requisição simultânea por domínio, 3 fontes simultâneas no equilibrado, até 3 retries adicionais com backoff/jitter, respeitar Retry-After e limites mais estritos da fonte. Não repetir 401/403/CAPTCHA automaticamente; sinalizar configuração. Cinco execuções consecutivas com falha (default) pausam fonte e notificam. Offline não conta como falha de fonte. Cache condicional ETag/Last-Modified quando suportado; 304 não equivale a lista vazia.

## Deduplicação
Nível 1: source_id + external_id ou URL confiável. Nível 2: canonical apply URL ou identificador comum verificável. Nível 3: empresa, cargo, localização, descrição semelhante, data/requisition; marcar suspeita, não merge por score textual sozinho. Canonicalização conserva parâmetros significativos e remove apenas tracking conhecido. Merge em transação preserva fontes, favoritos, candidatura e documentos; conflitos exigem revisão. Preferir dados da fonte oficial sem destruir observações de outras fontes.

## Disponibilidade
Contagem por entrada/fonte, não por vaga. Só incrementar se listagem completa, exaustiva, mesmo escopo e vaga ausente; reset ao reaparecer. Depois de 3 coletas qualificadas, marcar entrada encerrada; vaga encerra quando não houver fonte confiável ativa e evidências forem suficientes. Feeds limitados, 304, fonte desativada, filtros alterados, timeout, bloqueio e páginas incompletas não confirmam fechamento. Informação explícita de encerramento confiável pode antecipar, salvo fonte conflitante. Arquivar mantendo histórico; reabertura gera evento. Candidatura independe da disponibilidade.

## Browser
Opcional, um navegador por vez, desativado no econômico/modo jogo. `thirtyfour`/WebDriver é candidato, requer prova de conceito e dependências explícitas. Não exigir navegador automatizado para a versão base, não usar sessão pessoal, não contornar autenticação ou CAPTCHA. Exibir ação manual quando fonte não suportada.

## Plataformas pedidas pelo usuário (11/12/2026)
Fontes desejadas confirmadas: LinkedIn, Google Jobs, Indeed, Glassdoor, Gupy, Sólides, Remotar, Trabalha Brasil e InfoJobs; o usuário aceita sugestões brasileiras. Sem scraping, sem sessão pessoal e sem contornar login, CAPTCHA, limites ou termos. Importação manual (JOB-06) tem dois modos: (a) colar texto da vaga, sempre permitido; (b) URL da vaga com uma única requisição iniciada pelo usuário para ler JSON-LD `JobPosting`, somente em fontes cujos termos não proíbam acesso automatizado e sem login. Em fontes "só manual (texto)", a URL é guardada apenas como link, sem requisição. Pesquisa de 11/12/2026 em fontes públicas; termos não foram lidos integralmente e devem ser revalidados antes de qualquer integração.

### Catálogo de fontes
| Fonte | Status | Caminho de acesso | Observação |
|---|---|---|---|
| Greenhouse | implementada | API pública Job Board | Fase 2; boards de empresas brasileiras podem ser cadastrados |
| Lever | implementada | API pública Postings | Fase 2; idem |
| Ashby | implementada | API pública job board | Fase 2; idem |
| LinkedIn | só manual (texto) | colar texto/link | termos proíbem crawlers, bots e extensões de scraping ([ajuda LinkedIn](https://www.linkedin.com/help/linkedin/answer/a1341387)) |
| Google Jobs | só manual | URL do site original (JSON-LD) ou texto | agrega vagas de outros sites; sem API pública de busca para candidatos; Cloud Talent Solution é serviço pago para conteúdo do próprio empregador ([docs](https://docs.cloud.google.com/talent-solution/job-search/docs/apis)); o Google exige JSON-LD `JobPosting` na página original ([Search Central](https://developers.google.com/search/docs/appearance/structured-data/job-posting)), útil na importação por URL |
| Indeed | só manual (texto) | colar texto/link | API pública de busca (Publisher) encerrada; APIs atuais para parceiros/ATS, acesso a critério da Indeed ([termos API](https://docs-plus.indeed.com/legal-terms/additional-api-terms-and-guidelines)) |
| Glassdoor | só manual (texto) | colar texto/link | API pública encerrada; Jobs APIs só para parceiros ([developer](https://www.glassdoor.com/developer/jobsApiActions.htm)); termos tratam acesso automatizado não autorizado como violação ([termos](https://glassdoor.com/about/terms.htm)) |
| InfoJobs | só manual (texto) | colar texto/link | aviso legal proíbe expressamente cópia por "Robot/Crawler" ([aviso legal](https://www.infojobs.com.br/legal/aviso-legal-para-empresas__15726.aspx)) |
| Gupy | candidata a validar | manual; JSON-LD por URL a verificar | API oficial é para empresas clientes gerenciarem vagas ([integração](https://www.gupy.io/integracao/fluxo-criacao-vagas)); a busca do portal usada por terceiros não é documentada oficialmente: não usar sem autorização; ler termos do candidato |
| Sólides | candidata a validar | conector MCP oficial de vagas públicas, sem login ([Sólides MCP](https://solides.com.br/lp/mcp-solides-vagas/)); manual enquanto isso | sem termos específicos do MCP encontrados; avaliar transporte, limites e se o app pode atuar como cliente MCP |
| Remotar | só manual (a validar) | colar texto/URL | nenhuma API/RSS documentada encontrada; possível consulta ao contato oficial |
| Trabalha Brasil | só manual (a validar) | colar texto/URL | termos/API não encontrados na pesquisa |
| Get on Board (sugerida) | candidata a validar — prioridade | API pública documentada, sem setup para dados públicos ([API](https://www.getonbrd.com/user-manual/get-on-board-s-api), [referência](https://api-doc.getonbrd.com/?version=latest)) | vagas tech LatAm/Brasil; conferir termos e limites |
| Himalayas (sugerida) | candidata a validar | API JSON pública e gratuita, sem chave ([docs](https://himalayas.app/docs/remote-jobs-api)) | remoto global com filtro de país; terceiros relatam termos que proíbem redistribuição e pedem crédito/applyUrl ([termos](https://himalayas.app/terms#api)) |
| Remotive (sugerida) | candidata a validar | API pública ([API](https://remotive.com/remote-jobs/api)) | atribuição, atraso de 24 h, sem redistribuição ([termos](https://remotive.com/terms-of-use)); ver registro da Fase 2 em DECISIONS.md |
| Catho (sugerida) | só manual (a validar) | colar texto/URL | há termo de "APIs públicas" para integradores com token após aprovação (modelo não verificado); cláusula sobre robôs não confirmada |
| Vagas.com (sugerida) | só manual (a validar) | colar texto/URL | nenhuma API encontrada; termos exigem uso lícito ([termos](https://www.vagas.com.br/candidatos/termos-de-uso)) |
| BNE (sugerida) | candidata a validar | indício de API de vagas (plugin WordPress antigo), sem documentação oficial encontrada | contatar/validar antes de qualquer uso |
| Programathor, GeekHunter, TechTrampos, Revelo (sugeridas) | só manual (a validar) | colar texto/URL | sem API/feed verificado nesta pesquisa |

Prioridade confirmada (11/12/2026): (1) importação manual por texto/URL, no núcleo junto da Fase 5 do ROADMAP, que cobre LinkedIn, Google Jobs, Indeed, Glassdoor, InfoJobs e as demais desde já; (2) Get on Board como primeira fonte nova (Fase 8), após validar termos; depois Himalayas/Remotive; (3) mais boards Greenhouse/Lever/Ashby de empresas brasileiras; (4) consultar Sólides (MCP), Gupy, Remotar e BNE sobre acesso autorizado.

Revisão de 14/12/2026 (pedido do usuário): Gupy, Indeed, Google Jobs, Glassdoor e Trabalha Brasil foram rechecados em fontes primárias (termos, robots.txt e documentação de API). Nenhum entra de forma automática; todos ficam só por importação manual, e Google e Trabalha Brasil passaram a "só link". Evidências em DECISIONS.md. Depois, o usuário decidiu ler as páginas públicas de carreira de 7 empresas brasileiras na Gupy (adapter `gupy`, módulo `collectors_gupy.rs`), com robots.txt conferido a cada coleta, uma requisição por vez e pausa de 12 h em 429/403. Vêm desmarcadas no assistente; regras e lista em DECISIONS.md.
