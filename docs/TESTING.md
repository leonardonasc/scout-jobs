# Estratégia de testes e aceitação

## Pirâmide
Rust unit: normalização, regras, matching, quotas, retenção, URL, estado de tarefa; integration: SQLite temporário com migrations, FTS, transações, fixtures de coleta e mock HTTP, backup/restore, IPC; frontend: estados, filtros, formulários, acessibilidade e eventos; Windows e2e: binário/instalador, tray, autostart, shutdown, rede/suspensão, atualização. CI local primeiro, GitHub Actions opcional sem custo obrigatório. Testes de fontes reais opt-in com limites e autorização. Não usar credenciais reais em fixtures.

| Área | Casos mínimos |
|---|---|
| Bootstrap | instalação limpa sem Node/Rust/DB; dados persistem após reinstalação; single instance; falha de migration abre recovery |
| Coleta | paginação completa/parcial, loops, timeout, 429, 304, offline, cancelamento; idempotência; 3 ausências válidas; fonte concorrente ativa; reabertura |
| Segurança de fontes | URL privada, redirect para localhost, DNS rebinding simulado, HTML/script, tamanho excessivo, import JSON sem execução |
| SQLite | FK, unique, WAL leitura/escrita, FTS insert/update/delete, busca acentos, backup durante escrita, restore inválido preserva original |
| Matching | pesos 0, todos dados ausentes, 100% baixa cobertura, aliases, skill relacionada, experiência sobreposta, projeto pessoal não vira anos profissionais, regras eliminatórias |
| IA | indisponível/quota, JSON inválido, IDs inventados, injeção no texto, campos privados nunca enviados, sem fallback externo/pago, reprocessamento sem duplicar |
| Documentos | PDF/DOCX PT/EN, acentos, texto selecionável, uma página PDF, validação Word de referência, histórico imutável, exportação externa preservada |
| Scheduler | pausa, clock/suspensão, restart de running, lease/idempotência, tarefa manual prioridade, cancel e shutdown, modo jogo, sobrecarga |
| Storage | cotas 80/90/100%, disco cheio, concorrência/reservas, arquivo protegido/em uso, symlink/reparse, rascunho expirado, backup retenção, downgrade de cota |
| Candidaturas | link aberto não registra envio, etapa custom, versão exata, arquivamento de vaga não encerra processo, lembrete e ICS |
| UX | teclado, foco, contraste, scale DPI, light/dark, offline, estados vazios e erros, sem dados fictícios |

## Métricas a medir (não garantidas)
Startup frio/quente, RAM/CPU idle e durante coleta, disco em 10k/50k vagas, latência de pesquisa, duração de backup, renderização PDF, tamanho de instalador. Medir em Windows alvo e registrar hardware, dataset, método e resultados; ajustar modos e cota com dados. Nenhum benchmark realizado neste pacote.

## Definition of Done
Código e documentação alinhados, testes de regressão, `cargo fmt --check`, Clippy, cargo test, typecheck, lint e build aplicáveis; testar manualmente fluxos afetados em Windows, registrar lacunas. Sem secrets, sem dependências pagas obrigatórias, sem migração destrutiva. Não declarar pronto para distribuição sem teste do instalador em ambiente limpo.
