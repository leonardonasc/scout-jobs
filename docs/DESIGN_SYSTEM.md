# Identidade visual — Scout

Nome provisório: Scout. Conceito: radar de oportunidades. Direção Linear + Raycast, original, desktop profissional, monocromática, compacta, sem copiar interfaces. Idioma PT-BR inicial; documentos podem PT/EN. Tema light/dark/sistema, padrão sistema. Geist Sans e Geist Mono locais com licenças; Lucide; shadcn/ui + Base UI, verificar compatibilidade. Bordas 1px discretas, radius 4–8px, sombras mínimas, motion 120–180ms e reduced motion. Cor semântica apenas com texto/ícone, contraste WCAG AA como meta.

| Token | Light | Dark |
|---|---|---|
| background | #FAFAFA | #09090B |
| surface | #FFFFFF | #18181B |
| border | #E4E4E7 | #27272A |
| muted | #71717A | #A1A1AA |
| foreground | #09090B | #FAFAFA |
Accent neutro; sucesso/aviso/erro/info tons verde/amarelo/vermelho/azul, ajustar contraste por tema. Tipografia UI 13–14px, secundária 12px, títulos 20–24px, números tabulares. Grid 4px, padding 12–24px, rows 36–44px como referência. Não fixar tamanhos que prejudiquem escala do Windows.

## Shell
Preferir controles de janela nativos inicialmente (min/max/close); custom titlebar só se acessível e testada. Sidebar fixa recolhível com grupos Workspace (Visão geral, Vagas, Candidaturas, Currículos, Agenda, Meu contexto, Radar de estudos) e Sistema (Fontes, Atividade, Configurações). Rodapé status de coleta e próxima execução, botão atualizar global. Ctrl+K command palette, atalhos documentados, foco visível, navegação teclado, respeitar escala 100/125/150%. Janela redimensionável, layout compacto com overflow local, sem necessidade de browser externo.

## Telas
- Dashboard: novas hoje, alta compatibilidade, candidaturas, oportunidades recentes, últimas/próximas coletas; dados reais, nunca mock na produção.
- Vagas: cards agrupados por dia (título, empresa, local/modalidade, score e selo "análise incompleta" quando aplicável), busca FTS, filtros senioridade/modalidade/local/status/coverage e compatibilidade mínima (70% padrão), não lidas/favoritos. Card abre modal acessível (foco preso, Esc fecha, retorno de foco) com descrição completa, stacks/requisitos e evidências, explicação da compatibilidade, abrir link, marcar lida, salvar e botão "Otimizar currículo para esta vaga" com progresso e resultado em PDF.
- Fontes: catálogo, status, contagens, erro, última/próxima coleta, adicionar/testar URL, preview, sugestões, import/export JSON, pausar/revalidar.
- Perfil: seções editáveis, importação com diff, evidências e privacidade, cargos-alvo em chips, projetos em cartões pequenos com edição em diálogo, experiências recolhíveis.
- Dicas: botões só com ícone mostram o nome (aria-label) numa dica única em portal (`IconTooltips`); painéis flutuantes (Popover do Base UI) ficam em portal na camada `.floating-layer`, nunca presos dentro de cartões.
- Vagas: uma barra só (pesquisa, ordenação, lista/grade; filtros compactos; filtros ativos em chips), cartões com a nota em destaque, selos, fonte e data, ações em ícones com nome acessível; carregando com esqueleto.
- Currículos: editor e preview, ATS coverage/alertas, versões, escolha template/idioma, gerar/exportar, rascunhos revisáveis.
- Candidaturas: tabela e Kanban com drag opcional e alternativa teclado, filtros, histórico, notas, agenda e compromissos .ics.
- Atividade: fila, progresso real/indeterminado, erros, cancel/retry, modo desempenho, pausar.
- Configurações: geral, privacidade, coleta, matching, IA, notificações, armazenamento, backup, desempenho, sobre. Cota com breakdown e ação limpeza; aviso antes de reset/restore/delete.

## Estados
Loading, empty, error, offline, paused, stale, quota exceeded, recovery, partial result. Notificar ação concluída sem prometer sucesso antes da confirmação. UI de erro acionável, nunca ocultar falhas. Confirmações para ações irreversíveis. Nenhuma telemetria. A identidade não foi verificada como marca nem convertida em mockups finais.
