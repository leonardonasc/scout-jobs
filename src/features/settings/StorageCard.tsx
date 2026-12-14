import { useQuery } from "@tanstack/react-query";
import { AlertCircle, HardDrive } from "lucide-react";
import { useId } from "react";
import { getIpcErrorMessage, getStorageUsage } from "@/lib/tauri";
import { formatBytes, usedPercent } from "./storageFormat";

/** Espaço usado pelos dados do Scout em relação à cota. */
export function StorageCard() {
  const headingId = useId();
  const usage = useQuery({
    queryKey: ["storage-usage"],
    queryFn: getStorageUsage,
    retry: 0,
  });
  const data = usage.data;
  const percent = data ? usedPercent(data.total, data.limit) : 0;

  return (
    <section
      className="diagnostic-card settings-card"
      aria-labelledby={headingId}
    >
      <div className="card-heading">
        <div className="heading-icon">
          <HardDrive size={15} />
        </div>
        <div>
          <h2 id={headingId}>Armazenamento</h2>
          <p>
            Uma vez por dia o Scout apaga só o que é seguro: cópias de segurança
            além das 7 mais recentes, cópias interrompidas e cache vencido.
            Perfil, vagas, currículos e arquivos exportados nunca são apagados.
          </p>
        </div>
      </div>
      <div className="settings-body">
        {usage.isPending && (
          <div className="query-state" role="status">
            Medindo…
          </div>
        )}
        {usage.isError && (
          <p className="inline-error" role="alert">
            <AlertCircle size={14} /> {getIpcErrorMessage(usage.error)}
          </p>
        )}
        {data && (
          <>
            <p className="storage-total">
              {formatBytes(data.total)} de {formatBytes(data.limit)} usados
            </p>
            <meter
              className="storage-bar"
              aria-label="Cota usada"
              min={0}
              max={100}
              value={percent}
            />
            <ul className="storage-areas">
              {data.areas
                .filter((area) => area.bytes > 0)
                .map((area) => (
                  <li key={area.key}>
                    <span>{area.label}</span>
                    <span>{formatBytes(area.bytes)}</span>
                  </li>
                ))}
            </ul>
          </>
        )}
      </div>
    </section>
  );
}
