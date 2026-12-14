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
