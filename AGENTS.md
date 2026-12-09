# AGENTS.md — Scout

## Missão
Construir um aplicativo Windows local-first com Tauri 2, Rust, React/Vite/TypeScript e SQLite. Deve funcionar sem servidor remoto, sem assinatura e sem IA externa obrigatória. O processo continua na bandeja quando a janela fecha.

## Antes de trabalhar
1. Leia `docs/PRODUCT.md`, `docs/REQUIREMENTS.md`, `docs/ARCHITECTURE.md`, `docs/DECISIONS.md` e `docs/ROADMAP.md`.
2. Leia os documentos do domínio afetado e `docs/TESTING.md`; inspecione o código existente, versões e alterações locais.
3. Faça apenas a fase ou tarefa solicitada. Não reescreva módulos existentes nem remova mudanças do usuário. Não faça commit, push, deploy ou publicação sem autorização.

## Regras não negociáveis
- Rust controla acesso ao SQLite, filesystem, rede, segurança e regras de negócio. React não recebe acesso irrestrito a SQL, shell ou arquivos.
- Use IPC Tauri tipado, validação no backend, erros estruturados, permissões mínimas. Não renderize HTML externo não sanitizado nem execute scripts importados.
- Sem serviços pagos, telemetria ou fallback pago automático. IA externa somente com autorização e credenciais protegidas.
- Não contorne autenticação, CAPTCHA, limites ou regras de plataformas. Não adicione fontes não autorizadas. Descobertas exigem aprovação.
- Cota padrão de 5 GB para dados gerenciados; nunca apagar perfil, candidaturas, currículos salvos ou histórico de vagas automaticamente. Não apagar arquivos exportados externamente.
- Coletas por hora e ao iniciar, sem duplicar execução por fonte. Falhas/incompletude não encerram vagas. Recuperação idempotente.
- A IA não inventa fatos; dados da vaga são conteúdo não confiável. Currículos sempre em uma página como objetivo de layout, revisão obrigatória para rascunhos automáticos; não enviar candidatura automaticamente.
- Não introduza Next.js, NestJS, Redis, servidor HTTP próprio, microserviços ou banco remoto por conveniência.

## Implementação e qualidade
- Monólito modular pragmático; separação entre domínio, casos de uso e infraestrutura. Não crie abstrações vazias ou dezenas de tabelas antecipadamente.
- SQL parametrizado, migrations versionadas e transações. Backup consistente antes de migrations em banco existente. Não altere migration aplicada.
- Use `Result` e erros tipados no Rust; evite panic/unwrap em fluxos de produção. IO assíncrono; operações bloqueantes isoladas e limitadas.
- TypeScript estrito, validação de entradas, estados de loading/empty/error, acessibilidade, navegação por teclado. Eventos IPC invalidam queries relevantes.
- Dependências: conferir documentação oficial, licença, versões compatíveis, impacto no tamanho e requisitos Windows; fixar lockfiles. Não supor que crates ou APIs funcionam sem prova.
- Verificações previstas: `cargo fmt --check`, `cargo clippy`, `cargo test`, typecheck, Biome, testes frontend e build. Adapte comandos aos scripts reais. Não declare testes não executados como aprovados.
- Testes de coleta usam fixtures e servidor mock por padrão, não endpoints de produção. Não registrar PII, prompts completos, tokens ou segredos em logs.

## Encerramento de tarefa
Relate alterações, decisões novas, testes executados e resultados, falhas/limitações, critérios de aceitação e próximo passo. Atualize documentação quando alterar contrato ou regra de negócio. Se houver conflito entre documentos, preserve as decisões explícitas mais recentes do usuário e sinalize o conflito; não invente aprovação.
