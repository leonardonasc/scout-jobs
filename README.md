# Scout

Aplicativo desktop local-first para descobrir vagas, comparar requisitos com o perfil profissional e preparar candidaturas personalizadas. Windows, uso pessoal, sem infraestrutura mensal obrigatória.

**Estado:** Fase 1 implementada localmente e pronta para revisão. Shell desktop, diagnóstico IPC, bootstrap SQLite, migrations e instalador NSIS foram gerados. Scout é nome provisório.

## Como usar este pacote

Copie `AGENTS.md` e a pasta `docs/` para a raiz do novo repositório. Este README pode ser usado como README inicial. Peça ao Codex para ler AGENTS.md, PRODUCT.md, REQUIREMENTS.md, ARCHITECTURE.md e ROADMAP.md antes de iniciar a fase 1. Leia os documentos específicos antes de alterar um domínio.

| Arquivo | Finalidade |
|---|---|
| AGENTS.md | Contrato de trabalho do agente |
| docs/PRODUCT.md | Visão, escopo e decisões |
| docs/REQUIREMENTS.md | Requisitos e regras de negócio |
| docs/ARCHITECTURE.md | Camadas, stack, IPC e distribuição |
| docs/DATABASE.md | Esquema lógico, integridade e migrations |
| docs/COLLECTORS.md | Integrações e pipeline de coleta |
| docs/SCHEDULER.md | Fila persistente e recursos |
| docs/MATCHING.md | Compatibilidade e tendências |
| docs/AI.md | IA, currículos e validação |
| docs/SECURITY.md | Proteção, cota e recuperação |
| docs/DESIGN_SYSTEM.md | Identidade e interface |
| docs/TESTING.md | Critérios e plano de testes |
| docs/ROADMAP.md | Ordem de implementação |
| docs/DECISIONS.md | Decisões, pressupostos e pontos em aberto |

## Primeiro comando para o Codex

> Leia AGENTS.md e a documentação indicada. Inspecione o repositório antes de alterar qualquer arquivo. Implemente somente a fase 1 do ROADMAP.md, com testes e build Windows quando disponíveis. Não implemente módulos posteriores, não faça commit ou push. Relate arquivos alterados, comandos, resultados e limitações. Se encontrar uma decisão técnica não especificada, documente-a e use a alternativa mais simples que respeite os requisitos.
