# Publicar uma versão do Scout

As atualizações chegam pelo plugin oficial `tauri-plugin-updater` (MIT/Apache-2.0).

- O app consulta só `https://github.com/leonardonasc/scout-jobs/releases/latest/download/latest.json`, sem enviar dado algum.
- Só instala um arquivo assinado com a chave do projeto e cuja assinatura carrega a mesma versão anunciada (`requireSignedVersion`). Isso impede que alguém volte o app para uma versão antiga.
- Nada é instalado sem o clique da pessoa, e o app faz um backup dos dados antes de instalar.

## Chave de assinatura (uma vez)
- **Chave privada:** `C:\Users\Leonardo\.scout-signing\scout-updater.key`, criada em 14/12/2026 com `tauri signer generate`. Fica fora do repositório e **nunca** deve ser commitada.
- **Senha:** está em `scout-updater.password.txt`, na mesma pasta. Copie a senha para um gerenciador de senhas e apague o arquivo.
- **Backup:** guarde uma cópia da chave e da senha em outro lugar (pen drive ou gerenciador de senhas). **Sem a chave, nenhuma atualização pode ser publicada.** Os apps já instalados só aceitam arquivos assinados por ela, e trocar a chave exige que todos reinstalem manualmente.
- **Chave pública:** fica em `src-tauri/tauri.conf.json` (`plugins.updater.pubkey`). Ela pode ser pública.

## Publicar a versão X.Y.Z (manual)
1. Atualize a versão em `package.json`, `src-tauri/Cargo.toml` e `src-tauri/tauri.conf.json`, rode `cargo check` para atualizar o `Cargo.lock` e faça o commit.
2. No PowerShell, defina a chave e a senha só nesta janela:
   ```powershell
   $env:TAURI_SIGNING_PRIVATE_KEY = "C:\Users\Leonardo\.scout-signing\scout-updater.key"
   $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = "<sua senha>"
   ```
3. Gere o instalador e os artefatos do updater:
   ```powershell
   bun run tauri build --bundles nsis --config src-tauri/tauri.release.conf.json
   ```
   Em `src-tauri/target/release/bundle/nsis/` ficam `Scout_X.Y.Z_x64-setup.exe` e `Scout_X.Y.Z_x64-setup.exe.sig`.
4. Monte o `latest.json` com `bun scripts/updater-manifest.ts X.Y.Z "Notas da versão"`. O arquivo sai na mesma pasta.
5. No GitHub, crie a release `vX.Y.Z` e anexe três arquivos: o instalador, o `.sig` e o `latest.json`. A release precisa ficar marcada como "Latest", porque o app lê `releases/latest/download/latest.json`.
6. Num computador com a versão anterior, abra Configurações > Atualizações > "Verificar atualizações".

A primeira release (v0.1.0) só serve de base: quem a instala recebe as próximas versões pelo app.

## Automático (opcional)
`.github/workflows/release.yml` faz os passos 3 a 5 quando você publica uma tag `v*`. Ele vem **desligado**: só roda pelo botão "Run workflow". Para usar:
1. No GitHub, em Settings > Secrets and variables > Actions, cadastre `TAURI_SIGNING_PRIVATE_KEY` (o **conteúdo** do arquivo `.key`) e `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
2. Rode o workflow pela aba Actions. Ele cria a release como **rascunho**; você confere e publica.

## Testar a atualização localmente, sem publicar
1. Gere a versão "antiga" (ex.: 0.1.0) apontando o endpoint para um servidor local. O updater exige HTTPS; para um teste local, use um arquivo de configuração extra:
   ```json
   { "plugins": { "updater": { "endpoints": ["http://127.0.0.1:8765/latest.json"], "dangerousInsecureTransportProtocol": true } } }
   ```
   Gere com `--config src-tauri/tauri.release.conf.json --config <esse arquivo>` e instale.
2. Mude a versão para 0.1.1 e gere de novo, com os mesmos dois arquivos de configuração.
3. Monte o `latest.json` da 0.1.1 com a URL `http://127.0.0.1:8765/Scout_0.1.1_x64-setup.exe` (opção `--base-url` do script) e sirva a pasta com `bunx serve -l 8765 <pasta>`.
4. Na 0.1.0 instalada, clique em "Verificar atualizações", depois em "Baixar e instalar". O backup aparece em Configurações > Backup como "antes de atualizar".

Essa configuração de teste nunca vai para uma release publicada.
