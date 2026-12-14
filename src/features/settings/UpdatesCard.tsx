import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { listen } from "@tauri-apps/api/event";
import { AlertCircle, CheckCircle2, Download } from "lucide-react";
import { useEffect, useId, useState } from "react";
import { Button } from "@/components/ui/button";
import {
  checkForUpdates,
  getIpcErrorMessage,
  getUpdateSettings,
  installUpdate,
  setUpdateCheckOnStart,
  type UpdateProgress,
} from "@/lib/tauri";
import { lastCheckText, progressText } from "./updateModel";

/** Atualizações: só consulta o GitHub Releases do Scout; nunca instala sem clique. */
export function UpdatesCard() {
  const queryClient = useQueryClient();
  const headingId = useId();
  const toggleId = useId();
  const [confirming, setConfirming] = useState(false);
  const [progress, setProgress] = useState<UpdateProgress | null>(null);
  const settings = useQuery({
    queryKey: ["update-settings"],
    queryFn: getUpdateSettings,
    retry: 0,
  });
  const toggle = useMutation({
    mutationFn: setUpdateCheckOnStart,
    onSuccess: () =>
      void queryClient.invalidateQueries({ queryKey: ["update-settings"] }),
  });
  const check = useMutation({
    networkMode: "always",
    mutationFn: checkForUpdates,
    onSuccess: () => {
      setConfirming(false);
      void queryClient.invalidateQueries({ queryKey: ["update-settings"] });
    },
  });
  const install = useMutation({
    networkMode: "always",
    mutationFn: installUpdate,
    onError: () => setProgress(null),
  });

  useEffect(() => {
    let stop: (() => void) | undefined;
    let stopAvailable: (() => void) | undefined;
    listen<UpdateProgress>("updates:progress", (event) =>
      setProgress(event.payload),
    )
      .then((unlisten) => {
        stop = unlisten;
      })
      .catch(() => undefined);
    listen("updates:available", () => {
      void queryClient.invalidateQueries({ queryKey: ["update-settings"] });
    })
      .then((unlisten) => {
        stopAvailable = unlisten;
      })
      .catch(() => undefined);
    return () => {
      stop?.();
      stopAvailable?.();
    };
  }, [queryClient]);

  const data = settings.data;
  const available = data?.available ?? null;
  const upToDate = check.isSuccess && check.data === null;
  const busy = install.isPending || progress !== null;
  const failure =
    settings.error ?? toggle.error ?? check.error ?? install.error;

  return (
    <section
      className="diagnostic-card settings-card"
      aria-labelledby={headingId}
    >
      <div className="card-heading">
        <div className="heading-icon">
          <Download size={15} />
        </div>
        <div>
          <h2 id={headingId}>Atualizações</h2>
          <p>
            O Scout procura versões novas no GitHub do projeto. A consulta não
            envia nenhum dado seu, e nada é instalado sem o seu clique.
          </p>
        </div>
      </div>
      <div className="settings-body">
        <p className="settings-toggle-note">
          Versão instalada: {data?.currentVersion ?? "—"}.{" "}
          {data ? lastCheckText(data.lastCheckMs, Date.now()) : ""}
        </p>
        <label className="settings-toggle" htmlFor={toggleId}>
          <input
            id={toggleId}
            className="settings-toggle-input"
            type="checkbox"
            checked={data?.checkOnStart ?? true}
            disabled={settings.isPending || toggle.isPending}
            onChange={(event) => toggle.mutate(event.target.checked)}
          />
          <span>
            Verificar ao abrir o Scout
            <small className="settings-toggle-note">
              No máximo uma consulta por dia. Só avisa; não instala sozinho.
            </small>
          </span>
        </label>
        <div className="settings-actions">
          <Button
            type="button"
            variant="outline"
            disabled={check.isPending || busy}
            onClick={() => check.mutate()}
          >
            {check.isPending ? "Verificando…" : "Verificar atualizações"}
          </Button>
        </div>
        {upToDate && !available && (
          <p className="settings-toggle-note" role="status">
            <CheckCircle2 size={14} /> Você já está na versão mais nova.
          </p>
        )}
        {available && (
          <div className="update-available" role="status">
            <p>
              <strong>Versão {available.version} disponível</strong>
              {available.date ? ` (publicada em ${available.date})` : ""}.
            </p>
            {available.notes && (
              <pre className="update-notes">{available.notes}</pre>
            )}
            {!confirming && !busy && (
              <Button type="button" onClick={() => setConfirming(true)}>
                Baixar e instalar
              </Button>
            )}
            {confirming && !busy && (
              <div className="update-confirm">
                <p>
                  Antes de instalar, o Scout faz um backup dos seus dados.
                  Depois ele fecha, instala a versão {available.version} e abre
                  de novo. Seus dados continuam onde estão.
                </p>
                <div className="settings-actions">
                  <Button type="button" onClick={() => install.mutate()}>
                    Instalar agora
                  </Button>
                  <Button
                    type="button"
                    variant="outline"
                    onClick={() => setConfirming(false)}
                  >
                    Agora não
                  </Button>
                </div>
              </div>
            )}
            {busy && (
              <p className="settings-toggle-note" aria-live="polite">
                {progressText(progress) ?? "Preparando…"}
              </p>
            )}
          </div>
        )}
        {failure && (
          <p className="inline-error" role="alert">
            <AlertCircle size={14} /> {getIpcErrorMessage(failure)}
          </p>
        )}
      </div>
    </section>
  );
}
