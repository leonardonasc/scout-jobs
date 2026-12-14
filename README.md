# Scout

Aplicativo desktop local-first para descobrir vagas, comparar requisitos com o perfil profissional e preparar candidaturas personalizadas. Windows, uso pessoal, sem infraestrutura mensal obrigatória.

**Estado:** fases 1 a 9 implementadas em PRs empilhados (#5 a #14); Fase 10 (polimento e instalador) em andamento. IA somente local via Ollama, com modo template sem IA. Scout é nome provisório; ver `docs/ROADMAP.md`.

## Instalar (usuário)

1. Rode o instalador `Scout_<versão>_x64-setup.exe`. Ele instala só para o seu usuário do Windows, sem pedir permissão de administrador.
2. Se o computador não tiver o WebView2 (o Windows 11 já tem), o instalador baixa e instala o runtime da Microsoft. Para isso precisa de internet nessa hora.
3. Abra o Scout pelo menu Iniciar. A Visão geral mostra os primeiros passos: preencher o perfil (ou importar o currículo), escolher as fontes de vagas e ver as vagas compatíveis.

O instalador ainda não tem assinatura de código: o Windows SmartScreen pode avisar "editor desconhecido" ("Mais informações" → "Executar assim mesmo"). Atualizações: em Configurações > Atualizações, "Verificar atualizações" consulta o GitHub do projeto. Por padrão, o Scout também verifica ao abrir, no máximo uma vez por dia; dá para desligar. Quando há versão nova, ele mostra as notas e só instala depois do seu clique. Antes de instalar, faz um backup dos dados. Rodar o instalador novo por cima também funciona, e os dados são preservados. Como publicar uma versão: [docs/RELEASING.md](docs/RELEASING.md).

Para desinstalar, use "Aplicativos instalados" do Windows. O desinstalador do Tauri mantém os dados em `%LOCALAPPDATA%\app.scout.jobs`, a menos que você marque a opção de apagar os dados do aplicativo. Exporte um backup antes de marcar essa opção.

## Requisitos de desenvolvimento

- Windows 10/11 x64, Rust stable com alvo MSVC, Microsoft C++ Build Tools (Desktop development with C++) e WebView2 Runtime.
- Bun para dependências e scripts. Quem usa o aplicativo instalado não precisa de Bun, Rust ou SQLite.

## Executar em desenvolvimento

Na raiz do repositório, no PowerShell:

```powershell
bun install --frozen-lockfile
bun run tauri dev
```

Validações e build do instalador NSIS:

```powershell
bun run typecheck
bun run lint
bun run test:frontend
bun run fmt:rust
bun run lint:rust
bun run test:rust
bun run tauri build --bundles nsis
```

O instalador x64 é gerado em `src-tauri/target/release/bundle/nsis/`. Depois de mudar dependências, regenere a lista de licenças exibida em **Sobre**:

```powershell
bun scripts/third-party-licenses.ts
```

## Dados, backup e recuperação

- Instalação: `%LOCALAPPDATA%\app.scout.jobs\database\career.db`. Execução `tauri dev`: `%LOCALAPPDATA%\app.scout.jobs\dev\`, isolada dos dados da instalação.
- **Backup automático:** um por dia em `backups/` (guarda os 7 mais recentes). Também há "Fazer backup agora" e "Restaurar…" em **Configurações → Backup dos dados**.
- **Trocar de computador:** "Exportar dados" grava um único `.scoutbackup` (sem senha; contém dados pessoais, guarde com cuidado). "Importar dados" confere o arquivo, compara com os dados atuais e só substitui depois da confirmação, guardando antes uma cópia de segurança.
- **Banco danificado ou migration com falha:** o Scout abre em modo de recuperação, sem criar banco novo por cima. Dá para restaurar um backup ou uma cópia de segurança; o banco danificado é guardado em `recovery/broken-*`.
- **Cota:** 5 GB de dados gerenciados. Cheia, a coleta e o backup automático param até liberar espaço; nada é apagado automaticamente.

## Documentação do projeto

Leia `AGENTS.md` e os documentos de `docs/` antes de alterar um domínio.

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
