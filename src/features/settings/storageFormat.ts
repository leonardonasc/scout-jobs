/** Bytes em texto curto (unidades decimais, como a cota de 5 GB). */
export function formatBytes(bytes: number): string {
  if (bytes < 1_000) return `${bytes} B`;
  const units = ["KB", "MB", "GB"];
  let value = bytes;
  let unit = "B";
  for (const next of units) {
    if (value < 1_000) break;
    value /= 1_000;
    unit = next;
  }
  const digits = value < 10 ? 1 : 0;
  return `${value.toFixed(digits).replace(".", ",")} ${unit}`;
}

/** Percentual usado da cota, entre 0 e 100. */
export function usedPercent(total: number, limit: number): number {
  if (limit <= 0) return 0;
  return Math.min(100, Math.max(0, (total / limit) * 100));
}
