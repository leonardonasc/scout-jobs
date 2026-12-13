import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { AlertCircle, MonitorCog } from "lucide-react";
import { useId } from "react";
import {
  getAutostart,
  getIpcErrorMessage,
  getNotificationsEnabled,
  setAutostart,
  setNotifications,
} from "@/lib/tauri";

/** Segundo plano: bandeja e abrir junto com o Windows. */
export function BackgroundCard() {
  const queryClient = useQueryClient();
  const headingId = useId();
  const checkboxId = useId();
  const notifyId = useId();
  const notify = useQuery({
    queryKey: ["notifications-enabled"],
    queryFn: getNotificationsEnabled,
    retry: 0,
  });
  const changeNotify = useMutation({
    mutationFn: setNotifications,
    onSuccess: (enabled) =>
      queryClient.setQueryData(["notifications-enabled"], enabled),
  });
  const autostart = useQuery({
    queryKey: ["autostart"],
    queryFn: getAutostart,
    retry: 0,
  });
  const change = useMutation({
    mutationFn: setAutostart,
    onSuccess: (enabled) => queryClient.setQueryData(["autostart"], enabled),
  });
  const failure =
    autostart.error ?? change.error ?? notify.error ?? changeNotify.error;

  return (
    <section
      className="diagnostic-card settings-card"
      aria-labelledby={headingId}
    >
      <div className="card-heading">
        <div className="heading-icon">
          <MonitorCog size={15} />
        </div>
        <div>
          <h2 id={headingId}>Segundo plano</h2>
          <p>
            Fechar a janela deixa o Scout no ícone da bandeja, coletando a cada
            hora. Para encerrar, use "Sair do Scout" no menu do ícone.
          </p>
        </div>
      </div>
      <div className="settings-body">
        <label className="settings-toggle" htmlFor={checkboxId}>
          <input
            id={checkboxId}
            className="settings-toggle-input"
            type="checkbox"
            checked={autostart.data ?? false}
            disabled={autostart.isPending || change.isPending}
            onChange={(event) => change.mutate(event.target.checked)}
          />
          <span>
            Abrir o Scout junto com o Windows, já na bandeja
            <small className="settings-toggle-note">
              Desligado por padrão. Vale só para o seu usuário.
            </small>
          </span>
        </label>
        <label className="settings-toggle" htmlFor={notifyId}>
          <input
            id={notifyId}
            className="settings-toggle-input"
            type="checkbox"
            checked={notify.data ?? false}
            disabled={notify.isPending || changeNotify.isPending}
            onChange={(event) => changeNotify.mutate(event.target.checked)}
          />
          <span>
            Avisar quando a coleta automática encontrar vagas novas
            <small className="settings-toggle-note">
              Notificação do Windows só com a contagem (sem dados da vaga).
            </small>
          </span>
        </label>
        {failure && (
          <p className="inline-error" role="alert">
            <AlertCircle size={14} /> {getIpcErrorMessage(failure)}
          </p>
        )}
      </div>
    </section>
  );
}
