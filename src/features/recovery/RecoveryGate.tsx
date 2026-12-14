import { useMutation, useQuery } from "@tanstack/react-query";
import { AlertTriangle, FolderOpen, LifeBuoy } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Button } from "@/components/ui/button";
import {
  getIpcErrorMessage,
  getRecoveryStatus,
  openDataFolder,
  type RecoveryOption,
  restoreInRecovery,
} from "@/lib/tauri";

function formatDate(millis: number) {
  return new Intl.DateTimeFormat("pt-BR", {
    dateStyle: "short",
    timeStyle: "short",
  }).format(millis);
}

function formatBytes(bytes: number) {
  if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

function optionLabel(option: RecoveryOption) {
  return option.kind === "backup" ? "Backup" : "Cópia de segurança automática";
}

/**
 * Se o banco não abriu (danificado, migration com falha), o Rust sobe em modo
 * de recuperação e esta tela substitui o app inteiro. Nada é apagado: o banco
 * atual é guardado antes de restaurar uma cópia.
 */
export function RecoveryGate({ children }: { children: ReactNode }) {
  const status = useQuery({
    queryKey: ["recovery-status"],
    queryFn: getRecoveryStatus,
    retry: 0,
    staleTime: Number.POSITIVE_INFINITY,
  });
  const [chosen, setChosen] = useState<string | null>(null);
  const restore = useMutation({
    networkMode: "always",
    mutationFn: restoreInRecovery,
  });
  const folder = useMutation({
    networkMode: "always",
    mutationFn: openDataFolder,
  });

  if (!status.data?.active) return <>{children}</>;
  const { reason, options } = status.data;

  return (
    <main className="recovery-page">
      <div className="diagnostic-card recovery-card">
        <div className="card-heading">
          <div className="heading-icon">
            <LifeBuoy size={15} />
          </div>
          <div>
            <h1>Modo de recuperação</h1>
            <p>
              O Scout não conseguiu abrir seus dados com segurança e não criou
              um banco novo por cima. Coletas e lembretes estão parados.
            </p>
          </div>
        </div>
        {reason && (
          <p className="recovery-reason" role="alert">
            <AlertTriangle size={14} />
            <span>{reason}</span>
          </p>
        )}
        {options.length === 0 ? (
          <p>
            Não há backups nem cópias de segurança nesta pasta. Se você tiver um
            arquivo .scoutbackup em outro lugar, guarde-o; a pasta de dados pode
            ser aberta abaixo para enviar ao suporte ou copiar o banco.
          </p>
        ) : (
          <fieldset className="recovery-options">
            <legend>Escolha de onde restaurar</legend>
            {options.map((option) => (
              <label key={option.name} className="settings-toggle">
                <input
                  type="radio"
                  name="recovery-option"
                  className="settings-toggle-input"
                  checked={chosen === option.name}
                  onChange={() => setChosen(option.name)}
                />
                <span>
                  {optionLabel(option)} · {formatDate(option.createdAt)} ·{" "}
                  {formatBytes(option.bytes)}
                </span>
              </label>
            ))}
          </fieldset>
        )}
        <p className="resume-hint">
          Ao restaurar, o banco atual é movido para a pasta de recuperação (não
          é apagado) e o Scout reinicia com a cópia escolhida.
        </p>
        {(restore.error || folder.error) && (
          <p className="query-error inline-error" role="alert">
            {getIpcErrorMessage(restore.error ?? folder.error)}
          </p>
        )}
        <div className="settings-actions">
          <Button
            className="secondary-button primary"
            type="button"
            disabled={chosen === null || restore.isPending}
            onClick={() => chosen && restore.mutate(chosen)}
          >
            {restore.isPending ? "Restaurando…" : "Restaurar e reiniciar"}
          </Button>
          <Button
            className="secondary-button"
            type="button"
            onClick={() => folder.mutate()}
          >
            <FolderOpen size={14} /> Abrir pasta de dados
          </Button>
        </div>
      </div>
    </main>
  );
}
