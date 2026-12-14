import type {
  ApplicationSummary,
  Bucket,
  EventKind,
  HistoryItem,
  Stage,
  StageInput,
  TerminalKind,
} from "./api";

export const TERMINAL_LABELS: Record<TerminalKind, string> = {
  hired: "Encerra: contratado",
  rejected: "Encerra: reprovado",
  withdrawn: "Encerra: desistência",
};

export const EVENT_KIND_LABELS: Record<EventKind, string> = {
  interview: "Entrevista",
  test: "Teste técnico",
  deadline: "Prazo",
  other: "Outro",
};

export type Column = { stage: Stage; items: ApplicationSummary[] };

/**
 * Colunas do Kanban na ordem das etapas. Etapas desativadas só aparecem se
 * ainda houver candidatura nelas (nada some da tela).
 */
export function columns(
  stages: Stage[],
  applications: ApplicationSummary[],
): Column[] {
  return [...stages]
    .sort((a, b) => a.sortOrder - b.sortOrder || a.id - b.id)
    .map((stage) => ({
      stage,
      items: applications.filter((item) => item.stageId === stage.id),
    }))
    .filter((column) => column.stage.active || column.items.length > 0);
}

/** Etapa vizinha ativa (setas do teclado no Kanban). */
export function neighbourStage(
  stages: Stage[],
  currentId: number,
  direction: -1 | 1,
): Stage | null {
  const active = [...stages]
    .filter((stage) => stage.active || stage.id === currentId)
    .sort((a, b) => a.sortOrder - b.sortOrder || a.id - b.id);
  const index = active.findIndex((stage) => stage.id === currentId);
  if (index < 0) return null;
  const next = active[index + direction];
  return next?.active ? next : null;
}

export function stageName(stages: Stage[], id: number): string {
  return stages.find((stage) => stage.id === id)?.name ?? "Etapa removida";
}

const dateTime = new Intl.DateTimeFormat("pt-BR", {
  dateStyle: "short",
  timeStyle: "short",
});
const dateOnly = new Intl.DateTimeFormat("pt-BR", { dateStyle: "short" });

export function formatDateTime(ms: number): string {
  return dateTime.format(ms);
}

export function formatDate(ms: number): string {
  return dateOnly.format(ms);
}

/** Texto de uma linha do histórico. */
export function historyText(item: HistoryItem): string {
  switch (item.eventType) {
    case "created":
      return `Registrada em "${item.newValue ?? ""}"`;
    case "stage":
      return `Etapa: ${item.oldValue ?? "?"} → ${item.newValue ?? "?"}`;
    case "applied":
      return item.newValue
        ? `Data de envio: ${formatDate(Number(item.newValue))}`
        : "Data de envio removida";
    case "resume":
      return item.newValue
        ? "Versão do currículo enviada alterada"
        : "Currículo desvinculado";
    case "letter":
      return item.newValue ? "Carta enviada alterada" : "Carta desvinculada";
    case "details":
      return "Dados da candidatura editados";
    case "archived":
      return item.newValue ? `Arquivada: ${item.newValue}` : "Arquivada";
    case "unarchived":
      return "Desarquivada";
    default:
      return item.eventType;
  }
}

/** Percentual de retorno, ou "—" sem envios. */
export function responseRate(bucket: Pick<Bucket, "applied" | "responded">) {
  if (bucket.applied <= 0) return "—";
  return `${Math.round((bucket.responded / bucket.applied) * 100)}%`;
}

export function monthLabel(key: string): string {
  const [year, month] = key.split("-").map(Number);
  if (!year || !month) return key || "Sem data";
  return new Intl.DateTimeFormat("pt-BR", {
    month: "short",
    year: "numeric",
  }).format(new Date(year, month - 1, 1));
}

/** `<input type="datetime-local">` ↔ milissegundos no fuso local. */
export function toLocalInput(ms: number | null): string {
  if (ms === null) return "";
  const date = new Date(ms);
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

export function fromLocalInput(value: string): number | null {
  if (!value) return null;
  const ms = new Date(value).getTime();
  return Number.isNaN(ms) ? null : ms;
}

/** `<input type="date">` ↔ milissegundos (meio-dia local, sem virar o dia). */
export function toDateInput(ms: number | null): string {
  return ms === null ? "" : toLocalInput(ms).slice(0, 10);
}

export function fromDateInput(value: string): number | null {
  return value ? fromLocalInput(`${value}T12:00`) : null;
}

export function toStageInputs(stages: Stage[]): StageInput[] {
  return [...stages]
    .sort((a, b) => a.sortOrder - b.sortOrder || a.id - b.id)
    .map((stage) => ({
      id: stage.id,
      name: stage.name,
      terminalKind: stage.terminalKind,
      marksApplied: stage.marksApplied,
      active: stage.active,
    }));
}

export function moveItem<T>(list: T[], index: number, direction: -1 | 1): T[] {
  const target = index + direction;
  if (target < 0 || target >= list.length) return list;
  const next = [...list];
  [next[index], next[target]] = [next[target] as T, next[index] as T];
  return next;
}

/** Agrupa compromissos por dia local (ordem cronológica). */
export function groupByDay<T extends { startsAt: number }>(
  items: T[],
): [string, T[]][] {
  const groups = new Map<string, T[]>();
  for (const item of [...items].sort((a, b) => a.startsAt - b.startsAt)) {
    const key = toDateInput(item.startsAt);
    groups.set(key, [...(groups.get(key) ?? []), item]);
  }
  return [...groups.entries()];
}
