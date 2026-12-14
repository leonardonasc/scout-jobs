import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate, useSearch } from "@tanstack/react-router";
import { listen } from "@tauri-apps/api/event";
import {
  AlertCircle,
  ChevronLeft,
  ChevronRight,
  Columns3,
  Plus,
  Settings2,
  Table2,
} from "lucide-react";
import { type DragEvent, type FormEvent, useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { getIpcErrorMessage } from "@/lib/tauri";
import { ApplicationDetailPanel } from "./ApplicationDetail";
import {
  type ApplicationSummary,
  createApplication,
  listApplications,
  listStages,
  moveApplication,
  type Stage,
} from "./api";
import {
  columns,
  formatDate,
  formatDateTime,
  neighbourStage,
  stageName,
} from "./model";
import { StagesEditor } from "./StagesEditor";
import { StatsPanel } from "./StatsPanel";

type View = "kanban" | "table";
const VIEW_KEY = "scout.applications.view";

function readView(): View {
  try {
    return window.localStorage.getItem(VIEW_KEY) === "table"
      ? "table"
      : "kanban";
  } catch {
    return "kanban";
  }
}

/** Ouve `applications:changed` e recarrega o que depende das candidaturas. */
export function useApplicationsEvents() {
  const queryClient = useQueryClient();
  useEffect(() => {
    let stop: (() => void) | undefined;
    let disposed = false;
    void listen("applications:changed", () => {
      for (const key of [
        "applications",
        "application",
        "application-stages",
        "application-stats",
        "calendar-events",
        "reminders",
      ]) {
        void queryClient.invalidateQueries({ queryKey: [key] });
      }
    })
      .then((unlisten) => {
        if (disposed) unlisten();
        else stop = unlisten;
      })
      .catch(() => undefined);
    return () => {
      disposed = true;
      stop?.();
    };
  }, [queryClient]);
}

export function ApplicationsPage() {
  useApplicationsEvents();
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const search = useSearch({ strict: false }) as { open?: string };
  const selected = search.open ?? null;
  const select = (id: string | null) =>
    void navigate({
      to: "/applications",
      search: id ? { open: id } : {},
    });
  const [view, setView] = useState<View>(readView);
  const changeView = (next: View) => {
    setView(next);
    try {
      window.localStorage.setItem(VIEW_KEY, next);
    } catch {
      // Sem armazenamento local a escolha vale só nesta sessão.
    }
  };
  const [archived, setArchived] = useState(false);
  const [adding, setAdding] = useState(false);
  const [editingStages, setEditingStages] = useState(false);
  const stages = useQuery({
    queryKey: ["application-stages"],
    queryFn: listStages,
    retry: 0,
  });
  const applications = useQuery({
    queryKey: ["applications", archived],
    queryFn: () => listApplications(archived),
    retry: 0,
  });
  const refresh = () => {
    void queryClient.invalidateQueries({ queryKey: ["applications"] });
    void queryClient.invalidateQueries({ queryKey: ["application"] });
    void queryClient.invalidateQueries({ queryKey: ["application-stats"] });
    void queryClient.invalidateQueries({ queryKey: ["reminders"] });
  };
  const move = useMutation({
    mutationFn: ({ id, stageId }: { id: string; stageId: number }) =>
      moveApplication(id, stageId),
    onSettled: refresh,
  });

  const items = applications.data ?? [];
  const stageList = stages.data ?? [];
  return (
    <div className="applications-page">
      <div className="page-title-row">
        <div>
          <p className="eyebrow">ACOMPANHAMENTO</p>
          <h1>Candidaturas</h1>
          <p className="page-lede">
            Registre aqui o que você enviou. O Scout nunca envia candidatura
            sozinho e abrir o link de uma vaga não conta como envio.
          </p>
        </div>
        <div className="jobs-header-actions">
          <Button
            className="secondary-button"
            type="button"
            aria-expanded={editingStages}
            onClick={() => setEditingStages((value) => !value)}
          >
            <Settings2 size={14} /> Etapas
          </Button>
          <Button
            className="secondary-button primary"
            type="button"
            aria-expanded={adding}
            onClick={() => setAdding((value) => !value)}
          >
            <Plus size={14} /> Candidatura externa
          </Button>
        </div>
      </div>

      {editingStages && stages.data && (
        <StagesEditor
          stages={stages.data}
          onClose={() => setEditingStages(false)}
        />
      )}
      {adding && (
        <ExternalForm
          stages={stageList}
          onCreated={(id) => {
            setAdding(false);
            refresh();
            select(id);
          }}
          onCancel={() => setAdding(false)}
        />
      )}

      <div className="applications-toolbar">
        <fieldset className="segmented">
          <legend className="sr-only">Visualização</legend>
          <Button
            type="button"
            className={view === "kanban" ? "segment active" : "segment"}
            aria-pressed={view === "kanban"}
            onClick={() => changeView("kanban")}
          >
            <Columns3 size={14} /> Kanban
          </Button>
          <Button
            type="button"
            className={view === "table" ? "segment active" : "segment"}
            aria-pressed={view === "table"}
            onClick={() => changeView("table")}
          >
            <Table2 size={14} /> Tabela
          </Button>
        </fieldset>
        <label className="checkbox-row">
          <input
            type="checkbox"
            checked={archived}
            onChange={(event) => setArchived(event.target.checked)}
          />
          Mostrar arquivadas
        </label>
      </div>

      {(applications.isPending || stages.isPending) && (
        <p role="status">Carregando candidaturas…</p>
      )}
      {(applications.isError || stages.isError || move.isError) && (
        <p className="inline-error" role="alert">
          <AlertCircle size={14} />{" "}
          {getIpcErrorMessage(applications.error ?? stages.error ?? move.error)}
        </p>
      )}
      {applications.data && stages.data && items.length === 0 && (
        <p className="profile-empty">
          Nenhuma candidatura {archived ? "" : "ativa "}ainda. Em Vagas, use
          "Registrar candidatura" na vaga em que você se candidatou, ou registre
          uma candidatura externa.
        </p>
      )}
      {items.length > 0 && stages.data && view === "kanban" && (
        <Kanban
          stages={stageList}
          items={items}
          selected={selected}
          onSelect={select}
          onMove={(id, stageId) => move.mutate({ id, stageId })}
          busy={move.isPending}
        />
      )}
      {items.length > 0 && stages.data && view === "table" && (
        <ApplicationsTable
          stages={stageList}
          items={items}
          selected={selected}
          onSelect={select}
          onMove={(id, stageId) => move.mutate({ id, stageId })}
          busy={move.isPending}
        />
      )}

      {selected && stages.data && (
        <ApplicationDetailPanel
          key={selected}
          applicationId={selected}
          stages={stageList}
          onClose={() => select(null)}
        />
      )}

      {stages.data && <StatsPanel stages={stageList} />}
    </div>
  );
}

type ListProps = {
  stages: Stage[];
  items: ApplicationSummary[];
  selected: string | null;
  onSelect: (id: string) => void;
  onMove: (id: string, stageId: number) => void;
  busy: boolean;
};

function StageSelect({
  stages,
  item,
  onMove,
  busy,
}: {
  stages: Stage[];
  item: ApplicationSummary;
  onMove: (id: string, stageId: number) => void;
  busy: boolean;
}) {
  return (
    <select
      aria-label={`Etapa de ${item.title}`}
      value={item.stageId}
      disabled={busy}
      onChange={(event) => onMove(item.publicId, Number(event.target.value))}
    >
      {stages
        .filter((stage) => stage.active || stage.id === item.stageId)
        .map((stage) => (
          <option key={stage.id} value={stage.id}>
            {stage.name}
          </option>
        ))}
    </select>
  );
}

function Kanban({
  stages,
  items,
  selected,
  onSelect,
  onMove,
  busy,
}: ListProps) {
  const [over, setOver] = useState<number | null>(null);
  const drop = (event: DragEvent, stageId: number) => {
    event.preventDefault();
    setOver(null);
    const id = event.dataTransfer.getData("text/plain");
    const item = items.find((candidate) => candidate.publicId === id);
    if (item && item.stageId !== stageId) onMove(id, stageId);
  };
  return (
    <div className="kanban">
      {columns(stages, items).map(({ stage, items: cards }) => (
        <section
          key={stage.id}
          className={over === stage.id ? "kanban-column over" : "kanban-column"}
          aria-label={`${stage.name}: ${cards.length}`}
          onDragOver={(event) => {
            if (!stage.active) return;
            event.preventDefault();
            setOver(stage.id);
          }}
          onDragLeave={() => setOver(null)}
          onDrop={(event) => stage.active && drop(event, stage.id)}
        >
          <header>
            <strong>{stage.name}</strong>
            <span className="kanban-count">{cards.length}</span>
          </header>
          <ul>
            {cards.map((item) => {
              const back = neighbourStage(stages, item.stageId, -1);
              const forward = neighbourStage(stages, item.stageId, 1);
              return (
                <li
                  key={item.publicId}
                  className={
                    selected === item.publicId
                      ? "kanban-card selected"
                      : "kanban-card"
                  }
                  draggable={!busy}
                  onDragStart={(event) =>
                    event.dataTransfer.setData("text/plain", item.publicId)
                  }
                >
                  <button
                    type="button"
                    className="kanban-open"
                    onClick={() => onSelect(item.publicId)}
                  >
                    <strong>{item.title}</strong>
                    <span className="kanban-sub">
                      {item.company ?? "Empresa não informada"}
                    </span>
                    {item.nextEventAt && (
                      <span className="kanban-next">
                        Próximo: {formatDateTime(item.nextEventAt)}
                      </span>
                    )}
                    {item.archivedAt && (
                      <span className="kanban-next">Arquivada</span>
                    )}
                  </button>
                  <div className="kanban-move">
                    <Button
                      type="button"
                      className="icon-button kanban-step"
                      disabled={!back || busy}
                      aria-label={
                        back
                          ? `Mover ${item.title} para ${back.name}`
                          : "Sem etapa anterior"
                      }
                      onClick={() => back && onMove(item.publicId, back.id)}
                    >
                      <ChevronLeft size={14} />
                    </Button>
                    <StageSelect
                      stages={stages}
                      item={item}
                      onMove={onMove}
                      busy={busy}
                    />
                    <Button
                      type="button"
                      className="icon-button kanban-step"
                      disabled={!forward || busy}
                      aria-label={
                        forward
                          ? `Mover ${item.title} para ${forward.name}`
                          : "Sem próxima etapa"
                      }
                      onClick={() =>
                        forward && onMove(item.publicId, forward.id)
                      }
                    >
                      <ChevronRight size={14} />
                    </Button>
                  </div>
                </li>
              );
            })}
          </ul>
        </section>
      ))}
    </div>
  );
}

function ApplicationsTable({
  stages,
  items,
  selected,
  onSelect,
  onMove,
  busy,
}: ListProps) {
  return (
    <div className="table-scroll">
      <table className="applications-table">
        <thead>
          <tr>
            <th scope="col">Cargo</th>
            <th scope="col">Empresa</th>
            <th scope="col">Etapa</th>
            <th scope="col">Enviada em</th>
            <th scope="col">Currículo</th>
            <th scope="col">Fonte</th>
            <th scope="col">Próximo compromisso</th>
          </tr>
        </thead>
        <tbody>
          {items.map((item) => (
            <tr
              key={item.publicId}
              className={selected === item.publicId ? "selected" : undefined}
            >
              <td>
                <button
                  type="button"
                  className="link-button"
                  onClick={() => onSelect(item.publicId)}
                >
                  {item.title}
                </button>
                {item.archivedAt && (
                  <span className="resume-hint"> · arquivada</span>
                )}
              </td>
              <td>{item.company ?? "—"}</td>
              <td>
                <StageSelect
                  stages={stages}
                  item={item}
                  onMove={onMove}
                  busy={busy}
                />
                <span className="sr-only">
                  {stageName(stages, item.stageId)}
                </span>
              </td>
              <td>{item.appliedAt ? formatDate(item.appliedAt) : "—"}</td>
              <td>
                {item.resumeVersionNo ? `Versão ${item.resumeVersionNo}` : "—"}
              </td>
              <td>{item.source ?? "—"}</td>
              <td>
                {item.nextEventAt ? formatDateTime(item.nextEventAt) : "—"}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function ExternalForm({
  stages,
  onCreated,
  onCancel,
}: {
  stages: Stage[];
  onCreated: (id: string) => void;
  onCancel: () => void;
}) {
  const [title, setTitle] = useState("");
  const [company, setCompany] = useState("");
  const [url, setUrl] = useState("");
  const firstActive = stages.find(
    (stage) => stage.active && stage.terminalKind === null,
  );
  const [stageId, setStageId] = useState<number | null>(
    firstActive?.id ?? null,
  );
  const create = useMutation({
    mutationFn: () =>
      createApplication({
        jobId: null,
        title,
        company: company || null,
        url: url || null,
        stageId,
      }),
    onSuccess: onCreated,
  });
  const submit = (event: FormEvent) => {
    event.preventDefault();
    create.mutate();
  };
  return (
    <form className="application-form" onSubmit={submit}>
      <h2>Candidatura externa</h2>
      <p className="resume-hint">
        Para vagas que não estão no Scout (indicação, site da empresa, etc.).
      </p>
      <div className="form-grid">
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
            placeholder="https://"
            value={url}
            onChange={(event) => setUrl(event.target.value)}
          />
        </label>
        <label>
          <span>Etapa</span>
          <select
            value={stageId ?? ""}
            onChange={(event) => setStageId(Number(event.target.value))}
          >
            {stages
              .filter((stage) => stage.active)
              .map((stage) => (
                <option key={stage.id} value={stage.id}>
                  {stage.name}
                </option>
              ))}
          </select>
        </label>
      </div>
      {create.isError && (
        <p className="inline-error" role="alert">
          <AlertCircle size={14} /> {getIpcErrorMessage(create.error)}
        </p>
      )}
      <div className="form-actions">
        <Button
          type="submit"
          className="secondary-button primary"
          disabled={create.isPending || !title.trim()}
        >
          Registrar
        </Button>
        <Button type="button" className="secondary-button" onClick={onCancel}>
          Cancelar
        </Button>
      </div>
    </form>
  );
}
