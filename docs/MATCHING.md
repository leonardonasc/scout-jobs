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
