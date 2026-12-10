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
- Identificadores repetidos ou limites agregados de bytes encerram a coleta como parcial. Respostas 429 guardam `Retry-After` como `next_run_at`, impedindo retry manual antes do prazo.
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
