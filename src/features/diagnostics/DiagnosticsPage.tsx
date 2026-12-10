import { useQuery } from "@tanstack/react-query";
import {
  AlertCircle,
  Check,
  CircleHelp,
  Database,
  FolderOpen,
  RefreshCw,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import {
  getHealth,
  getIpcErrorMessage,
  type HealthResponse,
} from "@/lib/tauri";

function DiagnosticRow({
  label,
  value,
  status = "ok",
}: {
  label: string;
  value: string;
  status?: "ok" | "pending" | "stale";
}) {
  const Icon =
    status === "ok" ? Check : status === "stale" ? AlertCircle : CircleHelp;
  return (
    <div className="diagnostic-row">
      <div className={`diagnostic-icon ${status}`}>
        <Icon size={15} />
      </div>
      <div className="diagnostic-copy">
        <strong>{label}</strong>
        <span>{value}</span>
      </div>
      <span className={`diagnostic-state ${status}`}>
        {status === "ok"
          ? "Operacional"
          : status === "stale"
            ? "Desatualizado"
            : "Em preparação"}
      </span>
    </div>
  );
}

function HealthDetails({ health }: { health: HealthResponse }) {
  return (
    <div className="health-details">
      <div>
        <span>Versão do aplicativo</span>
        <strong>{health.appVersion}</strong>
      </div>
      <div>
        <span>Schema do banco</span>
        <strong>v{health.schemaVersion}</strong>
      </div>
      <div className="path-detail">
        <span>Diretório de dados</span>
        <code>{health.dataDirectory}</code>
      </div>
      <div className="path-detail">
        <span>Banco SQLite</span>
        <code>{health.databaseFile}</code>
      </div>
    </div>
  );
}

export function DiagnosticsPage() {
  const refreshInProgress = useRef(false);
  const successTimer = useRef<number | null>(null);
  const [refreshSucceededAt, setRefreshSucceededAt] = useState<number | null>(
    null,
  );
  const query = useQuery({
    queryKey: ["system", "health"],
    queryFn: getHealth,
    networkMode: "always",
    retry: 0,
  });

  useEffect(
    () => () => {
      if (successTimer.current !== null) {
        window.clearTimeout(successTimer.current);
      }
    },
    [],
  );

  async function refreshHealth() {
    if (refreshInProgress.current) return;
    refreshInProgress.current = true;
    setRefreshSucceededAt(null);
    if (successTimer.current !== null) {
      window.clearTimeout(successTimer.current);
      successTimer.current = null;
    }

    try {
      const result = await query.refetch();
      if (result.isSuccess) {
        setRefreshSucceededAt(result.dataUpdatedAt);
        successTimer.current = window.setTimeout(() => {
          setRefreshSucceededAt(null);
          successTimer.current = null;
        }, 4000);
      }
    } finally {
      refreshInProgress.current = false;
    }
  }

  function formatLocalTime(timestamp: number) {
    return new Intl.DateTimeFormat("pt-BR", {
      hour: "2-digit",
      minute: "2-digit",
      second: "2-digit",
    }).format(timestamp);
  }

  return (
    <div className="diagnostics-page">
      <div className="page-title-row">
        <div>
          <p className="eyebrow">SISTEMA</p>
          <h1>Diagnóstico</h1>
          <p className="page-lede">
            Estado do aplicativo e dos recursos locais neste dispositivo.
          </p>
        </div>
        <div className="refresh-controls">
          <Button
            className="secondary-button"
            disabled={query.isFetching}
            onClick={() => void refreshHealth()}
            type="button"
            aria-busy={query.isFetching}
          >
            <RefreshCw
              className={query.isFetching ? "spin" : undefined}
              size={15}
            />
            {query.isFetching ? "Atualizando…" : "Atualizar"}
          </Button>
          {query.dataUpdatedAt > 0 && (
            <span className="refresh-meta">
              Última verificação: {formatLocalTime(query.dataUpdatedAt)}
            </span>
          )}
          {refreshSucceededAt !== null && (
            <span className="refresh-success" role="status" aria-live="polite">
              <Check size={13} />
              Verificação concluída às {formatLocalTime(refreshSucceededAt)}
            </span>
          )}
        </div>
      </div>
      <section className="diagnostic-card">
        <div className="card-heading">
          <div className="heading-icon">
            <Database size={17} />
          </div>
          <div>
            <h2>Serviços locais</h2>
            <p>Verificação via canal seguro do aplicativo.</p>
          </div>
        </div>
        {query.isPending && (
          <div className="query-state" role="status" aria-live="polite">
            Verificando a inicialização local…
          </div>
        )}
        {query.isError && (
          <div className="query-error" role="alert">
            <AlertCircle size={17} />
            <div>
              <strong>Não foi possível consultar o diagnóstico</strong>
              <span>{getIpcErrorMessage(query.error)}</span>
            </div>
          </div>
        )}
        {query.data && (
          <>
            {query.isRefetchError && (
              <p className="stale-notice" role="status">
                A última resposta válida está sendo exibida; a consulta mais
                recente falhou.
              </p>
            )}
            <div className="diagnostic-list">
              <DiagnosticRow
                label="Processo desktop"
                value="Tauri 2 ativo"
                status={query.isRefetchError ? "stale" : "ok"}
              />
              <DiagnosticRow
                label="Banco SQLite"
                value="Conexão e migrations disponíveis"
                status={query.isRefetchError ? "stale" : "ok"}
              />
              <DiagnosticRow
                label="Armazenamento local"
                value="Diretórios gerenciados preparados"
                status={query.isRefetchError ? "stale" : "ok"}
              />
            </div>
            <HealthDetails health={query.data} />
          </>
        )}
      </section>
      <section className="diagnostic-card storage-card">
        <div className="card-heading">
          <div className="heading-icon">
            <FolderOpen size={17} />
          </div>
          <div>
            <h2>Armazenamento</h2>
            <p>Os dados permanecem no computador.</p>
          </div>
        </div>
        <div className="storage-notice">
          <span className="notice-dot" />
          <span>
            A cota de dados será ativada junto aos recursos de armazenamento.
          </span>
        </div>
      </section>
      <p className="diagnostic-footnote">
        Nenhuma telemetria está habilitada.{" "}
        <span>O Scout funciona localmente.</span>
      </p>
    </div>
  );
}
