import { useMutation, useQueryClient } from "@tanstack/react-query";
import { AlertCircle } from "lucide-react";
import { type FormEvent, useState } from "react";
import { Button } from "@/components/ui/button";
import { getIpcErrorMessage } from "@/lib/tauri";
import {
  type ApplicationSummary,
  type CalendarEvent,
  type EventKind,
  saveEvent,
} from "./api";
import { EVENT_KIND_LABELS, fromLocalInput, toLocalInput } from "./model";

/** Criar ou editar um compromisso (entrevista, teste, prazo). */
export function EventForm({
  event,
  applicationId,
  applications,
  onDone,
}: {
  event?: CalendarEvent;
  /** Fixa a candidatura (formulário dentro do detalhe). */
  applicationId?: string;
  /** Lista para escolher a candidatura (formulário na Agenda). */
  applications?: ApplicationSummary[];
  onDone: () => void;
}) {
  const queryClient = useQueryClient();
  const [kind, setKind] = useState<EventKind>(event?.kind ?? "interview");
  const [title, setTitle] = useState(event?.title ?? "");
  const [startsAt, setStartsAt] = useState(
    toLocalInput(event?.startsAt ?? null),
  );
  const [endsAt, setEndsAt] = useState(toLocalInput(event?.endsAt ?? null));
  const [location, setLocation] = useState(event?.location ?? "");
  const [description, setDescription] = useState(event?.description ?? "");
  const [linked, setLinked] = useState(
    applicationId ?? event?.applicationId ?? "",
  );
  const save = useMutation({
    mutationFn: () => {
      const start = fromLocalInput(startsAt);
      if (start === null) throw new Error("Escolha data e hora de início.");
      return saveEvent({
        publicId: event?.publicId ?? null,
        applicationId: linked || null,
        kind,
        title,
        startsAt: start,
        endsAt: fromLocalInput(endsAt),
        location: location || null,
        description: description || null,
      });
    },
    onSuccess: () => {
      for (const key of [
        "calendar-events",
        "reminders",
        "applications",
        "application",
      ]) {
        void queryClient.invalidateQueries({ queryKey: [key] });
      }
      onDone();
    },
  });
  const submit = (formEvent: FormEvent) => {
    formEvent.preventDefault();
    save.mutate();
  };
  return (
    <form className="application-form" onSubmit={submit}>
      <div className="form-grid">
        <label>
          <span>Tipo</span>
          <select
            value={kind}
            onChange={(change) => setKind(change.target.value as EventKind)}
          >
            {Object.entries(EVENT_KIND_LABELS).map(([value, label]) => (
              <option key={value} value={value}>
                {label}
              </option>
            ))}
          </select>
        </label>
        <label>
          <span>Título</span>
          <input
            required
            maxLength={200}
            value={title}
            onChange={(change) => setTitle(change.target.value)}
            placeholder="Entrevista com a equipe"
          />
        </label>
        <label>
          <span>Início</span>
          <input
            required
            type="datetime-local"
            value={startsAt}
            onChange={(change) => setStartsAt(change.target.value)}
          />
        </label>
        <label>
          <span>Fim (opcional)</span>
          <input
            type="datetime-local"
            value={endsAt}
            min={startsAt || undefined}
            onChange={(change) => setEndsAt(change.target.value)}
          />
        </label>
        <label>
          <span>Local ou link</span>
          <input
            maxLength={300}
            value={location}
            onChange={(change) => setLocation(change.target.value)}
          />
        </label>
        {applications && !applicationId && (
          <label>
            <span>Candidatura</span>
            <select
              value={linked}
              onChange={(change) => setLinked(change.target.value)}
            >
              <option value="">Nenhuma</option>
              {applications.map((item) => (
                <option key={item.publicId} value={item.publicId}>
                  {item.title}
                  {item.company ? ` · ${item.company}` : ""}
                </option>
              ))}
            </select>
          </label>
        )}
      </div>
      <label className="form-wide">
        <span>Observações</span>
        <textarea
          rows={2}
          maxLength={4000}
          value={description}
          onChange={(change) => setDescription(change.target.value)}
        />
      </label>
      <p className="resume-hint">
        Um lembrete é sugerido 24 horas antes do início.
      </p>
      {save.isError && (
        <p className="inline-error" role="alert">
          <AlertCircle size={14} /> {getIpcErrorMessage(save.error)}
        </p>
      )}
      <div className="form-actions">
        <Button
          type="submit"
          className="secondary-button primary"
          disabled={save.isPending || !title.trim() || !startsAt}
        >
          {event ? "Salvar compromisso" : "Adicionar compromisso"}
        </Button>
        <Button type="button" className="secondary-button" onClick={onDone}>
          Cancelar
        </Button>
      </div>
    </form>
  );
}
