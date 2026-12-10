import { useQuery } from "@tanstack/react-query";
import {
  AlertCircle,
  Check,
  CircleHelp,
  Database,
  FolderOpen,
  RefreshCw,
} from "lucide-react";
import { getHealth, type HealthResponse } from "../../lib/tauri";

function DiagnosticRow({
  label,
  value,
  status = "ok",
}: {
  label: string;
  value: string;
  status?: "ok" | "pending";
}) {
  const Icon = status === "ok" ? Check : CircleHelp;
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
        {status === "ok" ? "Operacional" : "Em preparação"}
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
  const query = useQuery({
    queryKey: ["system", "health"],
    queryFn: getHealth,
    retry: 0,
  });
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
        <button
          className="secondary-button"
          onClick={() => void query.refetch()}
          type="button"
        >
          <RefreshCw size={15} /> Atualizar
        </button>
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
              <span>
                {query.error instanceof Error
                  ? query.error.message
                  : "O processo Rust ainda não está conectado."}
              </span>
            </div>
          </div>
        )}
        {query.data && (
          <>
            <div className="diagnostic-list">
              <DiagnosticRow label="Processo desktop" value="Tauri 2 ativo" />
              <DiagnosticRow
                label="Banco SQLite"
                value="Conexão e migrations disponíveis"
              />
              <DiagnosticRow
                label="Armazenamento local"
                value="Diretórios gerenciados preparados"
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
