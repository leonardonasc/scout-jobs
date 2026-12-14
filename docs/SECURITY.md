# Segurança, armazenamento e recuperação

## Diretórios e cota
Resolver caminho de dados locais via Tauri (Windows, normalmente %LOCALAPPDATA%/identificador). database/career.db e arquivos WAL/SHM; documents/{resumes,cover-letters,imports}; models; backups; cache/{http,collectors,ai}; logs; temp; config; recovery. Não escrever dados no diretório do executável. 5 GB decimais (5.000.000.000 bytes) por padrão, configurável, não pré-alocados. Contabilizar arquivos gerenciados, inclusive SQLite/WAL/SHM, temporários, backups, modelos gerenciados e recovery. Binário instalado, runtime WebView2, modelos de instalação externa e exportações externas fora da cota; mostrar separadamente quando possível. A cota de modelos gerenciados é uma subcota ajustável dentro da global (ver DECISIONS). Nunca apagar modelos externos.

## StorageManager
Contabilização por bytes reais de arquivos gerenciados + reservas para operações concorrentes; verificar espaço livre físico e margem para WAL, compactação, migrations, downloads e backups. Não seguir symlinks/reparse points para fora da raiz, validar caminhos canônicos e manifestos. Não apagar WAL/SHM diretamente. Limites propostos: abaixo de 80% normal, 80% limpeza preventiva, 90% limpeza prioritária e aviso, 100% bloquear operações de crescimento não essenciais; preservar operações necessárias a consistência e recuperação. Cota é limite operacional, não garantia de limite físico absoluto em crash/transações/WAL. Margem inicial 10% ajustável, testar. Ao diminuir cota abaixo do uso, não apagar protegidos; entrar em modo restrito e orientar liberação/aumento.

## Retenção
| Categoria | Default |
|---|---|
| Cache HTTP / HTML bruto | 24h |
| Temporários de processamento | ao concluir ou recuperar tarefa |
| Logs | 30 dias, rotacionados e limitados por bytes |
| Exportações temporárias | 7 dias |
| Rascunhos não salvos | 30 dias |
| Backups | meta de últimos 7 válidos, sujeitos a cota |
| Modelos gerenciados ociosos | sugestão e confirmação |
| Vagas arquivadas, contexto, candidaturas, versões salvas | preservar |
Limpeza diária e sob pressão; só arquivos internos conhecidos e não referenciados/não em uso. Verificar proteção/lease antes de excluir; tombstone e reconciliação filesystem/DB; exclusão idempotente. Não excluir exportações externas. Compactação manual de detalhes antigos sem candidatura somente mediante confirmação, preservando histórico. Não apagar último backup válido automaticamente para abrir espaço.

## Proteções
SQLx parametrizado; Tauri capabilities mínimas, CSP restritiva, sem conteúdo remoto no WebView privilegiado, sanitização e plain text para vagas; links externos em navegador padrão após validar protocolo. SSRF: somente http/https conforme política, bloquear localhost/privados/link-local/metadados, validar DNS/IP em cada conexão e redirect, proteger DNS rebinding, limites de resposta/descompressão; endpoint Ollama loopback é exceção explícita no adapter IA, nunca coletor. Config de fontes declarativa sem scripts. Importações PDF/DOCX/ZIP/JSON: limites de bytes/itens, parsing seguro, proteção zip-slip, zip bombs, rejeitar executáveis/macros e caminhos fora da raiz. Implementado para currículo (Fase 3): 5 MiB, 6 páginas de PDF, 16 MiB descomprimidos, 2.000 entradas ZIP, só `word/document.xml` lido em memória com limite real, `DOCTYPE` rejeitado, texto até 60 mil caracteres, timeout de 15 s; GitHub restrito a três rotas GET de `api.github.com`, sem token. Logs redigidos. Credenciais em Credential Manager/DPAPI (API keys não no banco ou config); PIN opcional com hash forte/salt e throttling, não equivale à criptografia do banco. Banco protegido por permissões da conta Windows; backups podem conter PII; sem telemetria. Criptografia integral não obrigatória no MVP.

## Backup
Implementado (exportar/importar dados, 12/12/2026): arquivo `.scoutbackup` (ZIP com `manifest.json` versionado e `career.db` gerado por `VACUUM INTO` com `integrity_check`). O caminho vem do diálogo nativo aberto pelo Rust; o frontend não recebe acesso ao filesystem nem permissão do plugin de diálogo. Na importação: no máximo 16 entradas no ZIP, só `manifest.json` (até 64 KiB) e `career.db` são lidos, banco até 4 GB com limite real de bytes e SHA-256 conferido, espaço verificado antes, `integrity_check` e `foreign_key_check`, ledger de migrations conferido (versão desconhecida = backup mais novo, recusado; checksum diferente = incompatível; versão anterior = migrada na cópia). A troca é uma única transação com rollback e é precedida de snapshot validado em `recovery/pre-restore-*.db`. O arquivo exportado contém PII do perfil e não é criptografado (criptografia opcional fica para a Fase 9).
Implementado (Fase 9, 14/12/2026): backups automáticos diários em `backups/` (retenção de 7 depois de um backup novo válido), restauração pela lista e modo de recuperação; ver DECISIONS. Criptografia do backup com senha e PIN foram cancelados pelo usuário em 14/12/2026: o arquivo exportado não é cifrado.
Diário/manual, consistente com SQLite Backup API ou VACUUM INTO; coordenar snapshot e arquivos referenciados, validar integridade, manifesto versionado e SHA-256, compressão, gravação temporária + rename atômico, retenção só depois de novo backup válido. Considerar espaço de pico; manter até sete conforme cota e avisar se menos. Incluir DB, configurações não secretas, documentos salvos; excluir cache, logs dispensáveis, segredos, modelos por padrão. Exportar para outro disco, opção de criptografia autenticada com senha via biblioteca auditada (KDF adequado, nonce aleatório; não inventar criptografia). Backup no mesmo disco não protege falha física.

## Recuperação
Modo recuperação sem coletores: preservar banco original, checar integridade e versão, validar manifesto, espaço e caminhos; restaurar em staging, fechar conexões, substituir atomicamente conforme Windows, rollback se falhar; nunca recriar silenciosamente banco vazio. Exportar dados legíveis quando possível. Backup pré-migration obrigatório em banco existente; falha entra em recuperação. Reset completo somente confirmação explícita e oferta de backup; não excluir arquivos externos nem modelos de terceiros. Exportar JSON/CSV com segurança (evitar formula injection em CSV) e sem credenciais.

## Atualizações
Verificar releases quando configurado, apresentar changelog, confirmar, verificar assinatura do updater e integridade, preparar backup e espaço, shutdown seguro, instalar e migrar. Se sem espaço/backup, adiar. Tauri updater com chave de assinatura guardada fora do repo; não confundir com Authenticode/SmartScreen. GitHub Releases candidato, sem depender de hospedagem paga; validar distribuição e acesso. Sem atualização silenciosa obrigatória. Não prometer rollback automático de binário até implementar e testar.
