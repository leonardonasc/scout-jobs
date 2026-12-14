import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { AlertCircle, CalendarPlus, Download, X } from "lucide-react";
import { type FormEvent, useState } from "react";
import { Button } from "@/components/ui/button";
import { getIpcErrorMessage } from "@/lib/tauri";
import { useApplicationsEvents } from "./ApplicationsPage";
import {
  addReminder,
  type CalendarEvent,
  cancelEvent,
  exportIcs,
  listApplications,
  listEvents,
  listReminders,
  setReminderState,
} from "./api";
import { EventForm } from "./EventForm";
import {
  EVENT_KIND_LABELS,
  formatDate,
  formatDateTime,
  fromLocalInput,
  groupByDay,
} from "./model";

/** Agenda interna: compromissos, lembretes e exportação .ics. */
export function CalendarPage() {
  useApplicationsEvents();
  const queryClient = useQueryClient();
  const [adding, setAdding] = useState(false);
  const [editing, setEditing] = useState<CalendarEvent | null>(null);
  const [showPast, setShowPast] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const events = useQuery({
    queryKey: ["calendar-events", null],
    queryFn: () => listEvents(null),
    retry: 0,
  });
  const reminders = useQuery({
    queryKey: ["reminders", null],
    queryFn: () => listReminders(null, false),
    retry: 0,
  });
  const applications = useQuery({
    queryKey: ["applications", false],
    queryFn: () => listApplications(false),
    retry: 0,
  });
  const refresh = () => {
    for (const key of ["calendar-events", "reminders", "applications"]) {
      void queryClient.invalidateQueries({ queryKey: [key] });
    }
  };
  const cancel = useMutation({ mutationFn: cancelEvent, onSuccess: refresh });
  const resolve = useMutation({
    mutationFn: ({ id, done }: { id: string; done: boolean }) =>
      setReminderState(id, done ? "done" : "dismissed"),
    onSuccess: refresh,
  });
  const exportFile = useMutation({
    mutationFn: exportIcs,
    onSuccess: (result) =>
      setMessage(
        result
          ? `${result.events} compromisso(s) salvos em ${result.fileName}. Abra o arquivo para importar no seu calendário.`
          : null,
      ),
  });
  const now = Date.now();
  const visible = (events.data ?? []).filter(
    (event) => showPast || (event.endsAt ?? event.startsAt) >= now - 3_600_000,
  );
  const failure =
    events.error ??
    reminders.error ??
    cancel.error ??
    resolve.error ??
    exportFile.error;
  return (
    <div className="calendar-page">
      <div className="page-title-row">
        <div>
          <p className="eyebrow">ACOMPANHAMENTO</p>
          <h1>Agenda</h1>
          <p className="page-lede">
            Entrevistas, testes e prazos das candidaturas. Fica só neste
            computador; exporte um .ics para levar ao seu calendário.
          </p>
        </div>
        <div className="jobs-header-actions">
          <Button
            className="secondary-button"
            type="button"
            disabled={exportFile.isPending || (events.data?.length ?? 0) === 0}
            onClick={() => exportFile.mutate(null)}
          >
            <Download size={14} /> Exportar agenda (.ics)
          </Button>
          <Button
            className="secondary-button primary"
            type="button"
            aria-expanded={adding}
            onClick={() => {
              setEditing(null);
              setAdding((value) => !value);
            }}
          >
            <CalendarPlus size={14} /> Novo compromisso
          </Button>
        </div>
      </div>
      {message && (
        <p className="resume-hint" role="status">
          {message}
        </p>
      )}
      {failure && (
        <p className="inline-error" role="alert">
          <AlertCircle size={14} /> {getIpcErrorMessage(failure)}
        </p>
      )}
      {(adding || editing) && (
        <EventForm
          key={editing?.publicId ?? "new"}
          event={editing ?? undefined}
          applications={applications.data ?? []}
          onDone={() => {
            setAdding(false);
            setEditing(null);
          }}
        />
      )}

      <section aria-labelledby="reminders-title" className="calendar-section">
        <h2 id="reminders-title">Lembretes pendentes</h2>
        <NewReminder onAdded={refresh} />
        {reminders.data?.length === 0 && (
          <p className="resume-hint">Nenhum lembrete pendente.</p>
        )}
        <ul className="plain-list">
          {reminders.data?.map((reminder) => (
            <li
              key={reminder.publicId}
              className={reminder.dueAt <= now ? "due" : undefined}
            >
              <strong>{reminder.title}</strong> ·{" "}
              {formatDateTime(reminder.dueAt)}
              {reminder.origin === "suggested" && " · sugerido"}{" "}
              <Button
                type="button"
                className="link-button"
                onClick={() =>
                  resolve.mutate({ id: reminder.publicId, done: true })
                }
              >
                Feito
              </Button>{" "}
              <Button
                type="button"
                className="link-button"
                onClick={() =>
                  resolve.mutate({ id: reminder.publicId, done: false })
                }
              >
                Dispensar
              </Button>
            </li>
          ))}
        </ul>
      </section>

      <section aria-labelledby="events-title" className="calendar-section">
        <div className="calendar-heading">
          <h2 id="events-title">Compromissos</h2>
          <label className="checkbox-row">
            <input
              type="checkbox"
              checked={showPast}
              onChange={(event) => setShowPast(event.target.checked)}
            />
            Mostrar passados
          </label>
        </div>
        {events.isPending && <p role="status">Carregando agenda…</p>}
        {events.data && visible.length === 0 && (
          <p className="profile-empty">
            Nenhum compromisso {showPast ? "" : "futuro "}na agenda.
          </p>
        )}
        {groupByDay(visible).map(([day, items]) => (
          <div key={day} className="calendar-day">
            <h3>{formatDate(items[0]?.startsAt ?? 0)}</h3>
            <ul className="plain-list">
              {items.map((event) => (
                <li
                  key={event.publicId}
                  className={event.cancelledAt ? "cancelled" : undefined}
                >
                  <strong>
                    {new Intl.DateTimeFormat("pt-BR", {
                      timeStyle: "short",
                    }).format(event.startsAt)}{" "}
                    · {EVENT_KIND_LABELS[event.kind]}: {event.title}
                  </strong>
                  {event.cancelledAt && " (cancelado)"}
                  <br />
                  <span className="resume-hint">
                    {event.applicationId ? (
                      <Link
                        to="/applications"
                        search={{ open: event.applicationId }}
                      >
                        {event.applicationTitle}
                        {event.company ? ` · ${event.company}` : ""}
                      </Link>
                    ) : (
                      "Sem candidatura"
                    )}
                    {event.location ? ` · ${event.location}` : ""}
                  </span>
                  <div className="form-actions">
                    {!event.cancelledAt && (
                      <Button
                        type="button"
                        className="link-button"
                        onClick={() => {
                          setAdding(false);
                          setEditing(event);
                        }}
                      >
                        Editar
                      </Button>
                    )}
                    <Button
                      type="button"
                      className="link-button"
                      onClick={() => exportFile.mutate(event.publicId)}
                    >
                      <Download size={12} /> .ics
                    </Button>
                    {!event.cancelledAt && (
                      <Button
                        type="button"
                        className="link-button"
                        onClick={() => cancel.mutate(event.publicId)}
                      >
                        <X size={12} /> Cancelar
                      </Button>
                    )}
                  </div>
                </li>
              ))}
            </ul>
          </div>
        ))}
      </section>
    </div>
  );
}

function NewReminder({ onAdded }: { onAdded: () => void }) {
  const [title, setTitle] = useState("");
  const [due, setDue] = useState("");
  const add = useMutation({
    mutationFn: () => {
      const dueAt = fromLocalInput(due);
      if (dueAt === null) throw new Error("Escolha data e hora do lembrete.");
      return addReminder(null, title, dueAt);
    },
    onSuccess: () => {
      setTitle("");
      setDue("");
      onAdded();
    },
  });
  const submit = (event: FormEvent) => {
    event.preventDefault();
    add.mutate();
  };
  return (
    <form className="inline-form" onSubmit={submit}>
      <input
        className="grow-field"
        aria-label="Novo lembrete"
        placeholder="Novo lembrete"
        maxLength={200}
        value={title}
        onChange={(event) => setTitle(event.target.value)}
      />
      <input
        className="grow-field"
        aria-label="Quando lembrar"
        type="datetime-local"
        value={due}
        onChange={(event) => setDue(event.target.value)}
      />
      <Button
        type="submit"
        className="secondary-button"
        disabled={add.isPending || !title.trim() || !due}
      >
        Lembrar
      </Button>
      {add.isError && (
        <span className="inline-error" role="alert">
          {getIpcErrorMessage(add.error)}
        </span>
      )}
    </form>
  );
}
