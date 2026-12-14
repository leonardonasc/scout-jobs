/** Corte padrão de compatibilidade (docs/MATCHING.md). */
export const DEFAULT_MIN_SCORE = 70;
export const MIN_SCORE_STORAGE_KEY = "scout-min-score";
export const MIN_SCORE_OPTIONS = [0, 50, 60, 70, 80, 90] as const;

/** Lê o corte salvo; valor ausente ou inválido volta ao padrão. */
export function readMinScore(storage: Pick<Storage, "getItem"> | null): number {
  const raw = storage?.getItem(MIN_SCORE_STORAGE_KEY);
  if (raw === null || raw === undefined) return DEFAULT_MIN_SCORE;
  const value = Number(raw);
  return (MIN_SCORE_OPTIONS as readonly number[]).includes(value)
    ? value
    : DEFAULT_MIN_SCORE;
}

export function minScoreLabel(value: number): string {
  return value === 0 ? "Mostrar todas" : `${value}% ou mais`;
}

const CLASSIFICATION_LABELS: Record<string, string> = {
  excelente: "Excelente",
  alta: "Alta",
  moderada: "Moderada",
  baixa: "Baixa",
  "muito baixa": "Muito baixa",
};

export function classificationLabel(value: string | null): string {
  return value === null ? "Sem nota" : (CLASSIFICATION_LABELS[value] ?? value);
}

/** Tom visual da nota: usado como atributo, nunca como único sinal. */
export function scoreTone(
  score: number | null,
): "high" | "mid" | "low" | "none" {
  if (score === null) return "none";
  if (score >= 75) return "high";
  if (score >= 50) return "mid";
  return "low";
}

export const STATUS_LABELS = {
  met: "Atende",
  partial: "Parcial",
  missing: "Não atende",
} as const;

export const TIER_LABELS = {
  required: "Obrigatório",
  desired: "Desejável",
} as const;

export type JobSort = "score_desc" | "score_asc" | "recent" | "company";
export const SORT_STORAGE_KEY = "scout-job-sort";
export const SORT_OPTIONS: { value: JobSort; label: string }[] = [
  { value: "score_desc", label: "Compatibilidade (maior primeiro)" },
  { value: "score_asc", label: "Compatibilidade (menor primeiro)" },
  { value: "recent", label: "Mais recentes" },
  { value: "company", label: "Empresa (A–Z)" },
];

/** Lê a ordenação salva; padrão: maior compatibilidade primeiro. */
export function readSort(storage: Pick<Storage, "getItem"> | null): JobSort {
  const raw = storage?.getItem(SORT_STORAGE_KEY);
  return SORT_OPTIONS.some((option) => option.value === raw)
    ? (raw as JobSort)
    : "score_desc";
}

/**
 * Grupos da lista na ordem recebida do backend. Só "Mais recentes" agrupa
 * por dia de descoberta; as outras ordens ficam num grupo único, sem título,
 * para não quebrar a ordenação.
 */
export function groupJobs<T extends { firstSeenAt: number }>(
  jobs: T[],
  sort: JobSort,
): { day: string | null; jobs: T[] }[] {
  if (sort !== "recent") return jobs.length ? [{ day: null, jobs }] : [];
  const groups = new Map<string, T[]>();
  for (const job of jobs) {
    const date = new Date(job.firstSeenAt);
    const day = `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
    groups.set(day, [...(groups.get(day) ?? []), job]);
  }
  return [...groups.entries()].map(([day, items]) => ({ day, jobs: items }));
}

/** Aviso de vagas escondidas pelo corte de compatibilidade. */
/** Aviso do filtro "Somente Brasil" (null quando nada foi escondido). */
export function outsideBrazilText(count: number): string | null {
  if (count <= 0) return null;
  return count === 1
    ? "1 vaga oculta por ser de fora do Brasil ou sem local claro."
    : `${count} vagas ocultas por serem de fora do Brasil ou sem local claro.`;
}

export function hiddenText(hidden: number, incomplete: number): string | null {
  if (hidden <= 0) return null;
  const jobs = hidden === 1 ? "1 vaga oculta" : `${hidden} vagas ocultas`;
  const detail =
    incomplete > 0 ? ` (${incomplete} com análise incompleta ou sem nota)` : "";
  return `${jobs} pela compatibilidade mínima${detail}.`;
}

/** "Cobertura 40%: 3 de 7 critérios avaliados" (sem contagem, só o %). */
export function coverageText(
  coverage: number | null,
  evaluated: number | null | undefined,
  total: number | null | undefined,
): string {
  if (coverage === null) return "Compatibilidade ainda não calculada";
  const base = `Cobertura ${coverage}%`;
  if (evaluated == null || total == null || total === 0) return base;
  return `${base}: ${evaluated} de ${total} ${
    total === 1 ? "critério avaliado" : "critérios avaliados"
  }`;
}

export type IncompleteReasons = {
  job: string[];
  profile: string[];
};

/**
 * Motivos separados entre vaga e perfil. Resultados calculados antes dessa
 * separação só têm a lista única: ela fica como motivos da vaga.
 */
export function incompleteReasons(
  missingInJob: string[] | undefined,
  missingInProfile: string[] | undefined,
  legacy: string[] = [],
): IncompleteReasons {
  const job = missingInJob ?? [];
  const profile = missingInProfile ?? [];
  if (job.length === 0 && profile.length === 0 && legacy.length > 0) {
    return { job: legacy, profile: [] };
  }
  return { job, profile };
}

export function workplaceLabel(value: string | null): string | null {
  switch (value) {
    case "remote":
      return "Remoto";
    case "hybrid":
      return "Híbrido";
    case "onsite":
      return "Presencial";
    case null:
    case "":
    case "unknown":
      return null;
    default:
      return value;
  }
}

export type ActiveFilter = {
  key: "search" | "seniority" | "workplace" | "location" | "minScore";
  value?: string;
  label: string;
};

/** Filtros ativos como chips removíveis (Somente Brasil fica no interruptor). */
export function activeFilters(input: {
  search: string;
  seniorities: string[];
  seniorityLabels: Record<string, string>;
  workplace: string;
  location: string;
  minScore: number;
}): ActiveFilter[] {
  const result: ActiveFilter[] = [];
  if (input.search.trim()) {
    result.push({ key: "search", label: `“${input.search.trim()}”` });
  }
  for (const value of input.seniorities) {
    result.push({
      key: "seniority",
      value,
      label: input.seniorityLabels[value] ?? value,
    });
  }
  if (input.workplace) {
    result.push({
      key: "workplace",
      label: workplaceLabel(input.workplace) ?? "Modalidade não informada",
    });
  }
  if (input.location.trim()) {
    result.push({ key: "location", label: input.location.trim() });
  }
  if (input.minScore > 0) {
    result.push({ key: "minScore", label: `Mínimo ${input.minScore}%` });
  }
  return result;
}

export type JobView = "list" | "grid";
export const VIEW_STORAGE_KEY = "scout.jobs.view";

export function readView(storage: Pick<Storage, "getItem"> | null): JobView {
  try {
    return storage?.getItem(VIEW_STORAGE_KEY) === "grid" ? "grid" : "list";
  } catch {
    return "list";
  }
}
