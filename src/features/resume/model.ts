// Funções puras do editor de currículo (sem React), testadas à parte.

/** Uma linha por item; linhas vazias somem. */
export function toLines(items: readonly string[]): string {
  return items.join("\n");
}

export function fromLines(text: string): string[] {
  return text
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter((line) => line.length > 0);
}

/** Competências separadas por vírgula ou linha. */
export function fromList(text: string): string[] {
  const seen = new Set<string>();
  const items: string[] = [];
  for (const raw of text.split(/[,\n]/)) {
    const item = raw.trim();
    const key = item.toLocaleLowerCase("pt-BR");
    if (item && !seen.has(key)) {
      seen.add(key);
      items.push(item);
    }
  }
  return items;
}

/** SVG renderizado pelo Rust exibido como imagem: sem scripts nem links ativos. */
export function svgSource(svg: string): string {
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
}

export function generatorLabel(generator: string): string {
  if (generator.startsWith("ollama:")) {
    return `IA local (${generator.slice("ollama:".length)})`;
  }
  return "Modelo sem IA";
}

export const FONT_SIZES = [9.5, 10, 10.5, 11, 11.5, 12] as const;
