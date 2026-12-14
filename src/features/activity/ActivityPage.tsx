import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { listen } from "@tauri-apps/api/event";
import { AlertCircle, Pause, Play, RefreshCw, WifiOff } from "lucide-react";
import { useEffect } from "react";
import { Button } from "@/components/ui/button";
import {
  collectAllNow,
  getIpcErrorMessage,
  getSchedulerStatus,
  listScanHistory,
  pauseCollections,
  resumeCollections,
  type SchedulerStatus,
} from "@/lib/tauri";
import { formatCounts, SCAN_STATE_LABEL } from "../sources/SourcesPage";

const TRIGGER_LABEL: Record<string, string> = {
  manual: "manual",
  startup: "ao abrir",
  scheduled: "automática",
};

function dateTime(value: number) {
  return new Intl.DateTimeFormat("pt-BR", {
    dateStyle: "short",
    timeStyle: "short",
  }).format(value);
}

function time(value: number) {
  return new Intl.DateTimeFormat("pt-BR", { timeStyle: "short" }).format(value);
}

function headline(status: SchedulerStatus): string {
  if (status.runningSource) return `Coletando ${status.runningSource}…`;
  if (status.pausedIndefinitely) return "Coletas automáticas pausadas";
  if (status.pausedUntil)
    return `Coletas pausadas até ${time(status.pausedUntil)}`;
  if (status.activeSources === 0) return "Nenhuma fonte ativa";
  return "Coletas automáticas ativas";
}

/** Central de atividade: agendador de coletas e histórico. */
export function ActivityPage() {
  const queryClient = useQueryClient();
  const status = useQuery({
    queryKey: ["scheduler-status"],
    queryFn: getSchedulerStatus,
    refetchInterval: 60_000,
  });
  const history = useQuery({
    queryKey: ["scan-history", 50],
    queryFn: () => listScanHistory(50),
  });

  useEffect(() => {
    const stops: Array<() => void> = [];
    let disposed = false;
    const keep = (stop: () => void) => {
      if (disposed) stop();
      else stops.push(stop);
    };
    void listen<SchedulerStatus>("scheduler:updated", (event) => {
      queryClient.setQueryData(["scheduler-status"], event.payload);
      void queryClient.invalidateQueries({ queryKey: ["scan-history"] });
    }).then(keep);
    void listen("scan:updated", () => {
      void queryClient.invalidateQueries({ queryKey: ["scan-history"] });
    }).then(keep);
    return () => {
      disposed = true;
      for (const stop of stops) stop();
    };
  }, [queryClient]);

  const onStatus = (next: SchedulerStatus) =>
    queryClient.setQueryData(["scheduler-status"], next);
  const pause = useMutation({
    mutationFn: (minutes?: number) => pauseCollections(minutes),
    onSuccess: onStatus,
  });
  const resume = useMutation({
    mutationFn: resumeCollections,
    onSuccess: onStatus,
  });
  const collect = useMutation({ mutationFn: collectAllNow });
  const failure = pause.error ?? resume.error ?? collect.error;
  const current = status.data;
  const paused = Boolean(current?.pausedUntil);

  return (
    <div className="activity-page">
      <div className="page-title-row">
        <div>
          <p className="eyebrow">SISTEMA</p>
          <h1>Atividade</h1>
          <p className="page-lede">
            O Scout coleta ao abrir e a cada hora enquanto estiver aberto, mesmo
            com a janela fechada na bandeja.
          </p>
        </div>
      </div>

      <section className="activity-card" aria-label="Coletas automáticas">
        {status.isPending && (
          <div className="query-state" role="status">
            Consultando o agendador…
          </div>
        )}
        {status.isError && (
          <div className="query-error" role="alert">
            <AlertCircle size={16} /> {getIpcErrorMessage(status.error)}
          </div>
        )}
        {current && (
          <>
            <div className="activity-status" role="status">
              <strong>{headline(current)}</strong>
              <span className="activity-meta">
                {current.activeSources} fonte(s) ativa(s)
                {current.lastCycleAt
                  ? ` · última rodada ${dateTime(current.lastCycleAt)}`
                  : ""}
              </span>
              {current.offline && (
                <span className="activity-offline">
                  <WifiOff size={14} /> Sem conexão na última rodada; tento de
                  novo em alguns minutos. As vagas já coletadas continuam
                  disponíveis.
                </span>
              )}
            </div>
            <div className="activity-actions">
              <Button
                className="secondary-button"
                type="button"
                disabled={collect.isPending || current.activeSources === 0}
                onClick={() => collect.mutate()}
              >
                <RefreshCw size={14} /> Atualizar todas agora
              </Button>
              {paused ? (
                <Button
                  className="secondary-button primary"
                  type="button"
                  disabled={resume.isPending}
                  onClick={() => resume.mutate()}
                >
                  <Play size={14} /> Retomar coletas
                </Button>
              ) : (
                <>
                  <Button
                    className="secondary-button"
                    type="button"
                    disabled={pause.isPending}
                    onClick={() => pause.mutate(60)}
                  >
                    <Pause size={14} /> Pausar 1 hora
                  </Button>
                  <Button
                    className="secondary-button"
                    type="button"
                    disabled={pause.isPending}
                    onClick={() => pause.mutate(undefined)}
                  >
                    <Pause size={14} /> Pausar até retomar
                  </Button>
                </>
              )}
            </div>
            {collect.isSuccess && !current.runningSource && (
              <p className="resume-hint">
                Pedido enviado; as fontes que pediram uma pausa ficam para
                depois.
              </p>
            )}
          </>
        )}
        {failure && (
          <p className="inline-error" role="alert">
            <AlertCircle size={14} /> {getIpcErrorMessage(failure)}
          </p>
        )}
      </section>

      <section className="activity-card" aria-label="Histórico de coleta">
        <h2 className="activity-title">Histórico de coleta</h2>
        {history.isPending && (
          <div className="query-state" role="status">
            Consultando histórico…
          </div>
        )}
        {history.isError && (
          <div className="query-error" role="alert">
            <AlertCircle size={16} /> {getIpcErrorMessage(history.error)}
          </div>
        )}
        {history.data?.length === 0 && (
          <div className="query-state">Ainda não há coletas.</div>
        )}
        {history.data?.map((item) => (
          <div
            className="scan-history-row"
            key={`${item.runId}-${item.sourceName}`}
          >
            <div>
              <strong>{item.sourceName}</strong>
              <span>
                {dateTime(item.startedAt)} ·{" "}
                {TRIGGER_LABEL[item.trigger] ?? item.trigger} ·{" "}
                {SCAN_STATE_LABEL[item.state] ?? item.state}
              </span>
            </div>
            {item.errorMessage ? (
              <span className="scan-error-text">{item.errorMessage}</span>
            ) : (
              <span>{formatCounts(item.countsJson)}</span>
            )}
          </div>
        ))}
      </section>
    </div>
  );
}
