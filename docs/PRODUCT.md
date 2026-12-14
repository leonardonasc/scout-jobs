# Produto — Scout

## Visão
Central pessoal de inteligência de carreira: coleta vagas enquanto o computador está ligado e o aplicativo em execução, identifica oportunidades relevantes, explica compatibilidade, produz documentos personalizados e acompanha processos seletivos. Não é SaaS nem serviço de candidatura automática.

## Persona e contexto inicial
Desenvolvedor Full Stack com interesse também em Frontend e Backend. Preferência por remoto no Brasil e presencial/híbrido em sua região, configurável (Grande Florianópolis/SC é sugestão inicial). Todas as senioridades são armazenáveis para cargos desejados e filtráveis; o perfil real será importado e confirmado pelo usuário, não fixado em código. Experiência profissional, projetos pessoais, formação e conhecimentos precisam permanecer distinguíveis.

## Módulos
1. Vagas: lista em cards por dia, lidas/não lidas, favoritos, pesquisa e filtros (inclusive compatibilidade mínima), modal de detalhe, arquivamento.
2. Fontes: catálogo inicial verificado, cadastro URL, detecção e configuração, coleta manual/automática, descoberta e sugestões.
3. Contexto: perfil principal, cargos-alvo (lista única; antes direcionamentos), experiências, competências com evidências, projetos, formação, cursos, idiomas e texto livre.
4. Matching: pontuação determinística sem IA, cobertura, elegibilidade, explicação, filtro de compatibilidade mínima (70% padrão), IA complementar sob demanda e radar de estudos.
5. Currículos: modelos ATS e visuais de uma página, gerados somente sob demanda por vaga, edição, versões, exportação PDF/DOCX, cartas e respostas.
6. Candidaturas: tabela e Kanban, histórico, agenda, lembretes, estatísticas e exportação .ics.
7. Configurações: coletas, IA, segurança, desempenho, notificações, dados, backups, atualização.

## Fluxo principal (decisão 11/12/2026)
Coletar vagas das fontes autorizadas e importações manuais -> calcular compatibilidade com o perfil -> listar em cards as vagas com score >= limite (70% padrão, ajustável) -> clicar no card abre modal com descrição completa, stacks/requisitos e explicação da compatibilidade -> botão "Otimizar currículo para esta vaga" gera currículo ATS de uma página, revisável, exportado em PDF para o usuário enviar no site da vaga. Nada é gerado nem enviado automaticamente.

## Princípios
Local-first; inicialização automática; custo obrigatório zero (energia e internet excluídas); privacidade; controle humano; execução eficiente em segundo plano; integridade do histórico. Não vender promessa de aprovação ATS nem cobertura de todo o mercado.

## Não escopo inicial
Sincronização entre dispositivos, contas remotas, cadastro multiusuário, candidaturas automáticas, scraping de conteúdo restrito, proxy comercial, serviço Windows independente, marketplace, telemetria.

## Critérios de sucesso
Instalador executável e operação sem ferramentas de desenvolvimento; coleta e recuperação confiáveis; vagas sem duplicação indevida; pesquisa local rápida; currículo fiel e legível; backups restauráveis; limpeza segura e limite configurável; nenhum gasto de API inadvertido.
