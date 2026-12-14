import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import {
  AlertCircle,
  Archive,
  ArchiveRestore,
  CalendarPlus,
  Check,
  X,
} from "lucide-react";
import { type FormEvent, useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { getIpcErrorMessage } from "@/lib/tauri";
import {
  type ApplicationDetail,
  addContact,
  addNote,
  addReminder,
  archiveApplication,
  getApplication,
  listEvents,
  listReminders,
  type Stage,
  setReminderState,
  updateApplication,
} from "./api";
import { EventForm } from "./EventForm";
import {
  EVENT_KIND_LABELS,
  formatDateTime,
  fromDateInput,
  fromLocalInput,
  historyText,
  stageName,
  toDateInput,
} from "./model";

function useRefresh() {
  const queryClient = useQueryClient();
  return () => {
    for (const key of [
      "applications",
      "application",
      "application-stats",
      "calendar-events",
      "reminders",
    ]) {
      void queryClient.invalidateQueries({ queryKey: [key] });
    }
  };
}

function ErrorLine({ error }: { error: unknown }) {
  if (!error) return null;
  return (
    <p className="inline-error" role="alert">
      <AlertCircle size={14} /> {getIpcErrorMessage(error)}
    </p>
  );
}

export function ApplicationDetailPanel({
  applicationId,
  stages,
  onClose,
}: {
  applicationId: string;
  stages: Stage[];
  onClose: () => void;
}) {
  const detail = useQuery({
    queryKey: ["application", applicationId],
    queryFn: () => getApplication(applicationId),
    retry: 0,
  });
  const panel = useRef<HTMLElement>(null);
  useEffect(() => {
    panel.current?.scrollIntoView?.({ block: "start", behavior: "smooth" });
  }, []);
  return (
    <section
      ref={panel}
      className="application-detail"
      aria-labelledby="application-detail-title"
    >
      <div className="application-detail-head">
        <div>
          <p className="eyebrow">CANDIDATURA</p>
          <h2 id="application-detail-title">
            {detail.data?.summary.title ?? "Carregando…"}
          </h2>
          {detail.data && (
            <p className="resume-hint">
              {detail.data.summary.company ?? "Empresa não informada"} ·{" "}
              {stageName(stages, detail.data.summary.stageId)}
              {detail.data.summary.source
                ? ` · ${detail.data.summary.source}`
                : ""}
            </p>
          )}
        </div>
        <Button
          type="button"
          className="icon-button"
          aria-label="Fechar candidatura"
          onClick={onClose}
        >
          <X size={16} />
        </Button>
      </div>
      <ErrorLine error={detail.error} />
      {detail.data && <DetailBody detail={detail.data} />}
    </section>
  );
}

function DetailBody({ detail }: { detail: ApplicationDetail }) {
  const id = detail.summary.publicId;
  return (
    <div className="application-detail-grid">
      <DetailsForm detail={detail} />
      <div>
        <ArchiveBox detail={detail} />
        <Agenda applicationId={id} />
        <Notes detail={detail} />
        <Contacts detail={detail} />
        <section aria-labelledby="history-title">
          <h3 id="history-title">Histórico</h3>
          <ol className="history-list">
            {detail.history.map((item) => (
              <li key={item.id}>
                <span>{historyText(item)}</span>
                <time>{formatDateTime(item.occurredAt)}</time>
              </li>
            ))}
          </ol>
        </section>
      </div>
    </div>
  );
}

function DetailsForm({ detail }: { detail: ApplicationDetail }) {
  const refresh = useRefresh();
  const summary = detail.summary;
  const [title, setTitle] = useState(summary.title);
  const [company, setCompany] = useState(summary.company ?? "");
  const [url, setUrl] = useState(summary.url ?? "");
  const [appliedAt, setAppliedAt] = useState(toDateInput(summary.appliedAt));
  const [resume, setResume] = useState(detail.resumeVersionId);
  const [letter, setLetter] = useState(detail.coverLetterId);
  const [saved, setSaved] = useState(false);
  const save = useMutation({
    mutationFn: () =>
      updateApplication(summary.publicId, {
        title,
        company: company || null,
        url: url || null,
        appliedAt: fromDateInput(appliedAt),
        resumeVersionId: resume,
        coverLetterId: letter,
      }),
    onSuccess: () => {
      setSaved(true);
      refresh();
    },
  });
  const submit = (event: FormEvent) => {
    event.preventDefault();
    setSaved(false);
    save.mutate();
  };
  return (
    <form className="application-form flat" onSubmit={submit}>
      <h3>Dados e documentos enviados</h3>
      <label>
        <span>Cargo</span>
        <input
          required
          maxLength={300}
          value={title}
          onChange={(event) => setTitle(event.target.value)}
        />
      </label>
      <label>
        <span>Empresa</span>
        <input
          maxLength={300}
          value={company}
          onChange={(event) => setCompany(event.target.value)}
        />
      </label>
      <label>
        <span>Link da vaga</span>
        <input
          type="url"
          maxLength={2048}
          value={url}
          onChange={(event) => setUrl(event.target.value)}
        />
      </label>
      <label>
        <span>Data de envio</span>
        <input
          type="date"
          value={appliedAt}
          onChange={(event) => setAppliedAt(event.target.value)}
        />
      </label>
      {summary.jobPublicId ? (
        <>
          <label>
            <span>Versão do currículo enviada</span>
            <select
              value={resume ?? ""}
              onChange={(event) =>
                setResume(
                  event.target.value ? Number(event.target.value) : null,
                )
              }
            >
              <option value="">Nenhuma / outro arquivo</option>
              {detail.resumeVersions.map((option) => (
                <option key={option.id} value={option.id}>
                  {option.label} · {formatDateTime(option.createdAt)}
                </option>
              ))}
            </select>
          </label>
          <label>
            <span>Carta ou resposta enviada</span>
            <select
              value={letter ?? ""}
              onChange={(event) =>
                setLetter(
                  event.target.value ? Number(event.target.value) : null,
                )
              }
            >
              <option value="">Nenhuma</option>
              {detail.coverLetters.map((option) => (
                <option key={option.id} value={option.id}>
                  {option.label} · {formatDateTime(option.createdAt)}
                </option>
              ))}
            </select>
          </label>
          <p className="resume-hint">
            <Link to="/resumes/$jobId" params={{ jobId: summary.jobPublicId }}>
              Abrir os currículos desta vaga
            </Link>
          </p>
        </>
      ) : (
        <p className="resume-hint">
          Candidatura externa: os currículos do Scout ficam vinculados às vagas
          coletadas ou importadas.
        </p>
      )}
      <ErrorLine error={save.error} />
      <div className="form-actions">
        <Button
          type="submit"
          className="secondary-button primary"
          disabled={save.isPending || !title.trim()}
        >
          Salvar dados
        </Button>
        {saved && (
          <span className="resume-hint" role="status">
            <Check size={13} /> Salvo
          </span>
        )}
      </div>
    </form>
  );
}

function ArchiveBox({ detail }: { detail: ApplicationDetail }) {
  const refresh = useRefresh();
  const [reason, setReason] = useState("");
  const archived = detail.summary.archivedAt !== null;
  const toggle = useMutation({
    mutationFn: () =>
      archiveApplication(detail.summary.publicId, !archived, reason || null),
    onSuccess: () => {
      setReason("");
      refresh();
    },
  });
  return (
    <section className="archive-box" aria-label="Arquivar">
      {archived ? (
        <p className="resume-hint">
          Arquivada em {formatDateTime(detail.summary.archivedAt as number)}
          {detail.summary.closureReason
            ? ` · ${detail.summary.closureReason}`
            : ""}
        </p>
      ) : (
        <input
          className="grow-field"
          aria-label="Motivo do encerramento (opcional)"
          placeholder="Motivo do encerramento (opcional)"
          maxLength={300}
          value={reason}
          onChange={(event) => setReason(event.target.value)}
        />
      )}
      <Button
        type="button"
        className="secondary-button"
        disabled={toggle.isPending}
        onClick={() => toggle.mutate()}
      >
        {archived ? (
          <>
            <ArchiveRestore size={14} /> Desarquivar
          </>
        ) : (
          <>
            <Archive size={14} /> Arquivar
          </>
        )}
      </Button>
      <ErrorLine error={toggle.error} />
    </section>
  );
}

function Agenda({ applicationId }: { applicationId: string }) {
  const refresh = useRefresh();
  const [adding, setAdding] = useState(false);
  const [reminderTitle, setReminderTitle] = useState("");
  const [reminderDue, setReminderDue] = useState("");
  const events = useQuery({
    queryKey: ["calendar-events", applicationId],
    queryFn: () => listEvents(applicationId),
    retry: 0,
  });
  const reminders = useQuery({
    queryKey: ["reminders", applicationId],
    queryFn: () => listReminders(applicationId, false),
    retry: 0,
  });
  const add = useMutation({
    mutationFn: () => {
      const due = fromLocalInput(reminderDue);
      if (due === null) throw new Error("Escolha data e hora do lembrete.");
      return addReminder(applicationId, reminderTitle, due);
    },
    onSuccess: () => {
      setReminderTitle("");
      setReminderDue("");
      refresh();
    },
  });
  const resolve = useMutation({
    mutationFn: ({ id, done }: { id: string; done: boolean }) =>
      setReminderState(id, done ? "done" : "dismissed"),
    onSuccess: refresh,
  });
  return (
    <section aria-labelledby="agenda-title">
      <h3 id="agenda-title">Entrevistas, testes e lembretes</h3>
      <ul className="plain-list">
        {events.data?.map((event) => (
          <li key={event.publicId}>
            <strong>{EVENT_KIND_LABELS[event.kind]}</strong>: {event.title} ·{" "}
            {formatDateTime(event.startsAt)}
            {event.cancelledAt && " · cancelado"}
          </li>
        ))}
        {reminders.data?.map((reminder) => (
          <li key={reminder.publicId}>
            Lembrete: {reminder.title} · {formatDateTime(reminder.dueAt)}{" "}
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
        {events.data?.length === 0 && reminders.data?.length === 0 && (
          <li className="resume-hint">Nada agendado.</li>
        )}
      </ul>
      {adding ? (
        <EventForm
          applicationId={applicationId}
          onDone={() => setAdding(false)}
        />
      ) : (
        <Button
          type="button"
          className="secondary-button"
          onClick={() => setAdding(true)}
        >
          <CalendarPlus size={14} /> Agendar entrevista ou teste
        </Button>
      )}
      <form
        className="inline-form"
        onSubmit={(event) => {
          event.preventDefault();
          add.mutate();
        }}
      >
        <input
          className="grow-field"
          aria-label="Novo lembrete"
          placeholder="Novo lembrete"
          maxLength={200}
          value={reminderTitle}
          onChange={(event) => setReminderTitle(event.target.value)}
        />
        <input
          className="grow-field"
          aria-label="Quando lembrar"
          type="datetime-local"
          value={reminderDue}
          onChange={(event) => setReminderDue(event.target.value)}
        />
        <Button
          type="submit"
          className="secondary-button"
          disabled={add.isPending || !reminderTitle.trim() || !reminderDue}
        >
          Lembrar
        </Button>
      </form>
      <ErrorLine error={add.error ?? resolve.error ?? events.error} />
    </section>
  );
}

function Notes({ detail }: { detail: ApplicationDetail }) {
  const refresh = useRefresh();
  const [text, setText] = useState("");
  const add = useMutation({
    mutationFn: () => addNote(detail.summary.publicId, text),
    onSuccess: () => {
      setText("");
      refresh();
    },
  });
  return (
    <section aria-labelledby="notes-title">
      <h3 id="notes-title">Notas</h3>
      <form
        className="inline-form"
        onSubmit={(event) => {
          event.preventDefault();
          add.mutate();
        }}
      >
        <textarea
          className="grow-field"
          aria-label="Nova nota"
          rows={2}
          maxLength={4000}
          value={text}
          onChange={(event) => setText(event.target.value)}
        />
        <Button
          type="submit"
          className="secondary-button"
          disabled={add.isPending || !text.trim()}
        >
          Adicionar nota
        </Button>
      </form>
      <ErrorLine error={add.error} />
      <ul className="plain-list">
        {detail.notes.map((note) => (
          <li key={note.id}>
            <p className="note-text">{note.text}</p>
            <time className="resume-hint">
              {formatDateTime(note.createdAt)}
            </time>
          </li>
        ))}
      </ul>
    </section>
  );
}

function Contacts({ detail }: { detail: ApplicationDetail }) {
  const refresh = useRefresh();
  const [name, setName] = useState("");
  const [role, setRole] = useState("");
  const [email, setEmail] = useState("");
  const add = useMutation({
    mutationFn: () =>
      addContact(detail.summary.publicId, {
        id: 0,
        name,
        role: role || null,
        email: email || null,
        phone: null,
        link: null,
      }),
    onSuccess: () => {
      setName("");
      setRole("");
      setEmail("");
      refresh();
    },
  });
  return (
    <section aria-labelledby="contacts-title">
      <h3 id="contacts-title">Contatos</h3>
      <ul className="plain-list">
        {detail.contacts.map((contact) => (
          <li key={contact.id}>
            <strong>{contact.name}</strong>
            {contact.role ? ` · ${contact.role}` : ""}
            {contact.email ? ` · ${contact.email}` : ""}
          </li>
        ))}
      </ul>
      <form
        className="inline-form"
        onSubmit={(event) => {
          event.preventDefault();
          add.mutate();
        }}
      >
        <input
          className="grow-field"
          aria-label="Nome do contato"
          placeholder="Nome"
          maxLength={300}
          value={name}
          onChange={(event) => setName(event.target.value)}
        />
        <input
          className="grow-field"
          aria-label="Função do contato"
          placeholder="Função"
          maxLength={300}
          value={role}
          onChange={(event) => setRole(event.target.value)}
        />
        <input
          className="grow-field"
          aria-label="E-mail do contato"
          placeholder="E-mail"
          type="email"
          maxLength={300}
          value={email}
          onChange={(event) => setEmail(event.target.value)}
        />
        <Button
          type="submit"
          className="secondary-button"
          disabled={add.isPending || !name.trim()}
        >
          Adicionar contato
        </Button>
      </form>
      <ErrorLine error={add.error} />
    </section>
  );
}
