/** Cálculo puro de posição e texto das dicas (testável sem DOM). */

export type Box = { top: number; left: number; width: number; height: number };
export type Placement = "top" | "bottom";

/** Distância mínima da borda da janela. */
export const VIEWPORT_MARGIN = 8;

/**
 * Posição fixa da dica perto do elemento: embaixo se couber, senão em cima;
 * centralizada e presa às bordas da janela. Sem espaço nos dois lados, usa o
 * lado com mais espaço e prende dentro da janela.
 */
export function placeTooltip(
  anchor: Box,
  size: { width: number; height: number },
  viewport: { width: number; height: number },
  gap = 6,
): { top: number; left: number; placement: Placement } {
  const below = viewport.height - (anchor.top + anchor.height) - gap;
  const above = anchor.top - gap;
  const fitsBelow = below >= size.height + VIEWPORT_MARGIN;
  const fitsAbove = above >= size.height + VIEWPORT_MARGIN;
  const placement: Placement =
    fitsBelow || (!fitsAbove && below >= above) ? "bottom" : "top";
  let top =
    placement === "bottom"
      ? anchor.top + anchor.height + gap
      : anchor.top - gap - size.height;
  top = clamp(
    top,
    VIEWPORT_MARGIN,
    viewport.height - size.height - VIEWPORT_MARGIN,
  );
  const centered = anchor.left + anchor.width / 2 - size.width / 2;
  const left = clamp(
    centered,
    VIEWPORT_MARGIN,
    viewport.width - size.width - VIEWPORT_MARGIN,
  );
  return { top: Math.round(top), left: Math.round(left), placement };
}

function clamp(value: number, min: number, max: number) {
  // Janela menor que a dica: fica colada na margem inicial.
  if (max < min) return min;
  return Math.min(Math.max(value, min), max);
}

/**
 * Texto da dica de um controle: `data-tooltip` sempre vale; sem ele, só
 * controles sem texto visível (só ícone) ganham dica, com o aria-label ou,
 * na falta dele, o title.
 */
export function tooltipText(control: {
  dataTooltip: string | null;
  ariaLabel: string | null;
  title: string | null;
  visibleText: string;
}): string | null {
  const explicit = control.dataTooltip?.trim();
  if (explicit) return explicit;
  if (control.visibleText.trim() !== "") return null;
  const label = control.ariaLabel?.trim() || control.title?.trim();
  return label ? label : null;
}
