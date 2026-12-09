# Scheduler e processamento local

Tokio + fila SQLite. Sem serviço remoto, cron externo ou Redis. Processador de eventos acorda por timer/Notify; varredura de segurança 30s. Horários persistidos UTC, UI local. Coleta no startup e cada hora, respeitando pause, rate limit, cooldown e uma tarefa ativa por fonte. Após suspensão/desligamento coalescer atrasos em uma coleta por fonte; não reproduzir todas. Se app fechado ou PC dormindo não coleta.

## Tipos e cadências
CollectSource (60min), DiscoverSources (diária), CalculateMatch (evento), GenerateResume/CoverLetter/Answer (manual/elegível), Backup (diário/manual), Cleanup (diário e pressão de cota), DatabaseMaintenance (semanal/oportunista), Reminder (data), UpdateCheck (diário, opcional). Verificar cota a cada 15min e antes de escrita relevante.

## Fila e recuperação
Estados pending/running/completed/failed/cancelled; retry volta a pending com scheduled_at futuro. Claim atômico em transação, lease_token e heartbeat; atualizar apenas lease atual. Chaves de idempotência por fonte/scan, match (job_hash+profile_revision+config), geração (context_hash+prompt+template+provider/model), lembrete. Retry limitado com backoff e classificação de erros; não repetir operações externas cujo resultado não seja idempotente sem revisão. Na abertura, detectar tarefas interrompidas, requeue apenas seguras, limpar temporários pertencentes a tarefas abandonadas, registrar resultado. Cancelamento cooperativo via token; não abortar commit/restore/migration no meio. Shutdown sinaliza, aguarda prazo limitado e marca operações recuperáveis.

## Prioridade
P0 recuperação crítica, P1 manual, P2 coletas/lembretes, P3 matching em lote/IA automática, P4 manutenção/descoberta. Aging para evitar starvation. Operações críticas de armazenamento podem subir prioridade. Sem preempção perigosa.

## Recursos
| Modo | Coletores | Matching | IA | Browser |
|---|---:|---:|---:|---:|
| Econômico | 1 | 1 | 1 manual | 0 |
| Equilibrado (default) | 3 | 2 | 1 | 1 |
| Desempenho | 5 | 4 | 1 | 1 |
Semaphores globais e por domínio; IO async; CPU/bloqueante spawn_blocking com limite próprio. Monitor opcional sysinfo, thresholds a calibrar (histerese), reduzir concorrência, adiar não essenciais sob pressão. Modo jogo suspende IA, browser e tarefas pesadas, mantém operações leves se houver recursos. Não suspender indefinidamente manutenção crítica. IA local sob demanda e descarregamento quando suportado. Offline suspende rede, não operações locais; detectar retorno com backoff, não confundir falha de uma fonte com offline geral.

## UI e bandeja
Central de atividades com progresso real (indeterminado se não mensurável), erros sanitizados, cancelar/retry, fila, última/próxima coleta. Tray: abrir, atualizar todas, pausar por duração ou indefinido, modo econômico/jogo, silêncio, configurações, sair. Notificações agrupáveis, alta compatibilidade ou todas, resumo, falhas e lembretes; quiet hours, persistir notificações perdidas para leitura posterior. Single instance e autostart configurável.
