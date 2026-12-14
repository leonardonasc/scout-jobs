import type { UpdateProgress } from "@/lib/tauri";

function mebibytes(bytes: number) {
  return (bytes / (1024 * 1024)).toLocaleString("pt-BR", {
    minimumFractionDigits: 1,
    maximumFractionDigits: 1,
  });
}

/** Linha de progresso da instalação. */
export function progressText(progress: UpdateProgress | null): string | null {
  if (!progress) return null;
  if (progress.stage === "backup") return "Fazendo backup dos seus dados…";
  if (progress.stage === "install")
    return "Instalando. O Scout vai fechar e abrir de novo na versão nova.";
  const done = mebibytes(progress.downloaded);
  if (progress.total && progress.total > 0) {
    const percent = Math.min(
      100,
      Math.round((progress.downloaded / progress.total) * 100),
    );
    return `Baixando: ${done} de ${mebibytes(progress.total)} MB (${percent}%)`;
  }
  return `Baixando: ${done} MB`;
}

/** "Última verificação" em texto curto. */
export function lastCheckText(lastCheckMs: number | null, nowMs: number) {
  if (lastCheckMs === null) return "Ainda não verificado.";
  const minutes = Math.max(0, Math.round((nowMs - lastCheckMs) / 60_000));
  if (minutes < 1) return "Verificado agora.";
  if (minutes < 60) return `Verificado há ${minutes} min.`;
  const hours = Math.round(minutes / 60);
  if (hours < 24) return `Verificado há ${hours} h.`;
  const days = Math.round(hours / 24);
  return days === 1 ? "Verificado há 1 dia." : `Verificado há ${days} dias.`;
}
