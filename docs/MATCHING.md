# Matching Engine

## Pipeline
Parser -> extrator de requisitos (obrigatórios, desejáveis, desconhecidos, responsabilidades) -> normalização -> comparação de evidências -> pontuação -> elegibilidade -> lacunas -> análise IA opcional separada. Extração baseada em seções, regex e dicionário com evidência textual; não inferir exigência sem sinal. Suportar PT/EN, aliases, boundaries para C/C++/C#/Go/JS etc. Dicionário inicial editável e versionado; aliases equivalentes, relações dependência/transferível/categoria não equivalem a domínio.

## Pesos padrão
Stack 35, experiência profissional 20, senioridade 15, cargo 10, local/modalidade 10, formação 5, idiomas 5. Ajustáveis, pesos não negativos e ao menos um positivo. Score = soma(w*s) / soma(w) dos critérios avaliáveis, s 0..100. Cobertura = soma dos pesos avaliáveis / soma de todos os pesos * 100. Sem critério avaliável => score null, cobertura 0. Informação ausente não penaliza nem conta como atendida. Exibir explicação, versão e cobertura; nunca apresentar como probabilidade de contratação.

## Requisitos
Default: obrigatório 3x desejável, configurável. Pontuação inicial 100 atendido, 60 parcial, 25 transferível, 0 não atendido; desconhecido excluído e reduz cobertura. Para itens compostos usar AND/OR quando explícito, não contar aliases em duplicidade. Não equiparar projetos pessoais a anos remunerados; evidência prática pode atender requisito de conhecimento. Tempo profissional calculado de períodos reais sem dupla contagem indevida de experiências sobrepostas; exigências de idioma/formação sem evidência são desconhecidas ou não atendidas conforme fatos. Senioridade/cargo/local com preferências explícitas; todas senioridades armazenáveis, filtros independentes. Elegibilidade: eligible/ineligible/unknown; critérios eliminatórios configuráveis e motivos, não apagar vagas antigas.

## Classificação
90–100 excelente, 75–89 alta, 50–74 moderada, 25–49 baixa, abaixo de 25 muito baixa; exibir cobertura e status. Geração automática de rascunho removida do escopo (11/12/2026); currículo só sob demanda. Score determinístico não é substituído pela IA; análise semântica complementar pode apontar requisitos implícitos e divergências para revisão.

## Listagem por compatibilidade
Padrão: esconder vagas com score < 70; filtro de compatibilidade mínima (%) ajustável pelo usuário, persistido como preferência local, 0 mostra todas. Filtro só de visualização: não apaga, não arquiva e não altera o score. Confirmado (11/12/2026): score null ou cobertura < 50 não são ocultados; exibir com selo "análise incompleta" e o motivo (dados ausentes na vaga ou no perfil). Vaga inelegível segue os critérios eliminatórios configurados.

## Cache e tendências
Chave job_hash + profile_revision + matching_config_version + dictionary_version + algorithm_version + direction. Perfil/alteração de vaga/regra agenda recálculo deduplicado; resultados stale sinalizados até concluir. Matching puro testável sem banco/Tauri. Radar de estudos: frequência por vaga única, peso de obrigatórios, nível atual, período/cargo/senioridade/modalidade, tamanho de amostra e filtros. Não extrapolar para mercado inteiro; contar por vaga, não ocorrências de palavras.

## Implementado (Fase 4, primeira entrega)
Módulo `src-tauri/src/matching/`: `text` (normalização e termos inteiros com símbolos: C++, C#, Node.js, .NET; "js" dentro de "node.js" não conta), `dictionary` (versão 1, ~75 competências com aliases; React Native não conta como React), `extract` (requisitos por seção: Requisitos → obrigatório, Diferenciais/Responsabilidades → desejável, Benefícios/Sobre ignorados; texto sem seções só gera desejáveis; competências do título contam como obrigatórias; anos de experiência só em linhas obrigatórias que falam de experiência, 1–15; formação superior; inglês/espanhol com nível), `mod` (critérios, pesos, cobertura, elegibilidade, motivos de análise incompleta) e `store` (cache).
- Ausência de dado não penaliza: critério sem informação na vaga ou no perfil (sem competências, sem formação, sem idiomas) fica fora da cobertura e vira motivo de "análise incompleta".
- Experiência profissional: períodos sobrepostos são unidos; projetos comprovam competências, mas não somam anos.
- Elegibilidade: termos de exclusão das preferências na vaga → "Fora das preferências" (escondida quando há corte; visível em "Mostrar todas").
- Cache `job_matches` (migration 0005): chave = SHA-256 de versões do algoritmo/dicionário, pesos, fatos normalizados do perfil (inclui o mês corrente, que muda a experiência) e campos/hash de conteúdo da vaga. Não usa a revisão do perfil (pode se repetir após "Recomeçar o perfil"). É descartável: recalculado sob demanda.
- Recálculo: antes de `list_jobs`/`get_job_match` (só itens desatualizados), após salvar o perfil e "Recomeçar o perfil" (em segundo plano, emite `jobs:changed`) e após cada coleta. Um recálculo por vez.
- Tela de Vagas: nota e classificação no cartão, selos "Análise incompleta" e "Fora das preferências", filtro "Compatibilidade mínima" (0/50/60/70/80/90, padrão 70, salvo em `localStorage` `scout-min-score`), painel com critérios, requisitos obrigatórios/desejáveis atendidos ou ausentes e de onde vem a evidência.
- Ainda não feito nesta entrega: direcionamento por vaga (`direction`), radar de estudos, FTS.
