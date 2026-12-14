# Requisitos funcionais e regras de negócio

IDs estáveis para rastrear implementação e testes. Defaults sugeridos sujeitos a testes, conforme DECISIONS.md.

## Vagas
- JOB-01: armazenar apenas cargos desejados; todas as senioridades podem ser armazenadas, filtráveis inclusive desconhecida. Remoto elegível no Brasil + híbrido/presencial na região configurada. Localização desconhecida é armazenada com aviso; remoto não implica Brasil automaticamente.
- JOB-02: título, empresa, descrição, senioridade, modalidade, localização/restrições, contratação, salário quando informado, fonte, link, publicação, descoberta e última verificação. Não inventar campos ausentes.
- JOB-03: lista em cards agrupada por data local de descoberta; clicar no card abre modal com descrição completa, stacks/requisitos, explicação da compatibilidade, link da vaga e botão "Otimizar currículo para esta vaga"; lida/não lida, favoritos, filtros, ordenação e busca textual. Datas persistidas em UTC. Abrir detalhe marca lida (default proposto), com reversão manual.
- JOB-04: deduplicar correspondências confiáveis, mostrar possíveis duplicatas. Preservar todas as fontes.
- JOB-05: arquivar vagas encerradas sem apagar histórico; distinguir arquivamento manual e disponibilidade. Reabertura registrada. Encerramento de vaga não encerra candidatura.
- JOB-06: importação manual de URL/descrição, mesmo fora dos coletores, mediante revisão. Caminho padrão para LinkedIn, Google (vagas), Indeed e outras plataformas sem API autorizada; ver COLLECTORS.md.

## Coleta
- COL-01: coleta na abertura e a cada hora por padrão; botão global atualiza todas fontes ativas, respeitando cooldown e limites; sem execução concorrente da mesma fonte.
- COL-02: catálogo verificado, cadastro de URL, detecção automática com configuração manual e teste de amostra antes da ativação.
- COL-03: APIs, RSS/Atom, JSON-LD, HTML permitido, adapter específico; browser opcional para fontes autorizadas; sem bypass de CAPTCHA ou login.
- COL-04: retries progressivos; pausa após falhas consecutivas (5 execuções como default proposto); avisar, permitir reativar/testar.
- COL-05: descoberta de fontes sugeridas, nunca ativação automática; import/export JSON sem credenciais, validação e revisão.
- COL-06: arquivar por ausência após 3 coletas completas consecutivas somente em fontes exaustivas e com confirmação de todas as fontes relevantes; não contar falhas, feeds truncados, escopo alterado ou coletas parciais. Encerramento explícito confiável pode antecipar, salvo conflito de fontes.

## Perfil
- PRO-01: perfil principal e cargos-alvo configuráveis (lista única desde 14/12/2026; antes direcionamentos); dados pessoais, experiências, projetos, tecnologias, formação, certificações, idiomas, preferências e texto livre.
- PRO-02: importar PDF/DOCX e complementar manualmente; mostrar proposta de importação para revisão antes de gravar.
- PRO-03: importar projetos públicos do GitHub sob demanda; editar; não sobrescrever campos editados sem aprovação; não inferir domínio a partir da linguagem do repo.
- PRO-04: competência com nível, contexto de uso e evidência; experiência profissional e pessoal distintas; campos privados/excluídos da IA.
- PRO-05: atualizar perfil e enfileirar recálculo de matches; snapshots imutáveis por versão de currículo, sem alterar versões antigas.

## Matching
- MAT-01: algoritmo Rust determinístico, sem IA; IA complementar separada e somente sob demanda.
- MAT-02: pesos ajustáveis, obrigatórios com peso maior (default 3x), critérios eliminatórios configuráveis, ausência de dados neutra com cobertura separada.
- MAT-03: explicação por critério e requisito, conhecimento transferível parcial; projetos demonstram habilidade mas não contam como anos de experiência remunerada.
- MAT-04: dicionário e aliases editáveis, cache por versões, recálculo em mudança relevante.
- MAT-05: tendências e lacunas por período, cargo, senioridade e modalidade. Não generalizar para mercado inteiro.
- MAT-06: a lista de vagas esconde por padrão score < 70; filtro de compatibilidade mínima (%) ajustável pelo usuário, inclusive 0 para ver todas. Vagas ocultas não são apagadas. Score null ou cobertura abaixo do mínimo (proposta: 50) não são ocultados: aparecem marcados "análise incompleta" (confirmado 11/12/2026).

## Currículos e IA
- RES-01: IA somente local (Ollama, família Llama) e templates sem IA como reserva; sem provedor externo nem pago (decisão 11/12/2026). Idioma detectado da vaga, com override.
- RES-02: modelos ATS e visuais, uma página, resumo/competências/descrições/projetos adaptados sem mudar fatos. Priorizar relevância e legibilidade.
- RES-03: somente sob demanda, pelo botão "Otimizar currículo para esta vaga" no modal da vaga (ou ação equivalente no módulo Currículos); gera currículo ATS revisável e exporta PDF. Geração automática removida do escopo (11/12/2026). Revisão antes de finalizar.
- RES-04: editor, comparação ATS, versões salvas, snapshot do contexto e vaga; preservar versões vinculadas; limpar rascunhos não salvos após 30 dias se elegíveis.
- RES-05: PDF e DOCX internos e exportação para diretório escolhido; texto selecionável em ATS; verificar página PDF, DOCX com ressalva de renderização.
- RES-06: carta de apresentação e respostas a perguntas; sem envio automático. Nenhum requisito inexistente inserido só para melhorar score.

## Candidaturas
- APP-01: tabela e Kanban; etapas padrão personalizáveis, transições livres. Etapas: interessado, preparando, candidatado, em análise, entrevista, teste técnico, proposta, contratado, reprovado, desistência.
- APP-02: registro manual ou sugestão após abrir link; abrir link nunca implica candidatura enviada. Cadastro externo manual.
- APP-03: datas, status, notas, contatos, histórico completo, motivo de encerramento; preservar versão exata do currículo utilizado e documentos vinculados.
- APP-04: agenda interna, lembretes manuais e sugestões automáticas; exportação .ics sem integração obrigatória.
- APP-05: candidaturas encerradas arquivadas; estatísticas por cargo, fonte, stack, currículo e período, com denominadores definidos.

## Sistema
- SYS-01: Windows, executável direto quando pré-requisitos presentes e instalador .exe; bootstrap automático, banco local, instância única.
- SYS-02: fechamento da janela minimiza na bandeja; encerramento explícito seguro; autostart opcional; coleta só enquanto processo ativo e PC acordado.
- SYS-03: pausa temporária/indefinida, recuperação de uma coleta por fonte, suspensão offline, central de atividade e cancelamento seguro.
- SYS-04: modo econômico/equilibrado/desempenho, modo jogo, redução de concorrência quando sobrecarregado, IA sob demanda.
- SYS-05: tema light/dark/sistema, PT-BR inicial, sem PIN nem login (cancelados pelo usuário em 14/12/2026), sem telemetria.
- SYS-06: notificações nativas configuráveis (todas, alta compatibilidade, resumo, erros, lembretes), silêncio e pausa. Não prometer entrega quando aplicativo fechado/PC desligado.
- SYS-07: 5 GB de dados gerenciados, cota ajustável, retenção, backup automático diário e manual, meta de 7 backups, exportação/restauração e recuperação. Nunca remover dados protegidos automaticamente.
- SYS-08: JSON/CSV, backup completo, reset explícito com opção de backup; atualização confirmada e verificada, sem apagar dados.
- SYS-09: IA local sob demanda, uma geração por vez, sem provedor externo nem consumo pago; modo template funciona sem IA.
