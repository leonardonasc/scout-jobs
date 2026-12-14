import type { SchedulerStatus } from "@/lib/tauri";

export type RefreshView =
  | { kind: "loading" }
  | { kind: "no-sources" }
  | { kind: "idle" }
  | { kind: "running"; label: string }
  | { kind: "done"; label: string }
  | { kind: "offline"; label: string }
  | { kind: "quota"; label: string };

const QUOTA_TEXT =
  "Espaço do Scout cheio: coletas e backups automáticos pausados. Libere espaço em Configurações → Armazenamento.";

function newJobsText(count: number): string {
  if (count <= 0) return "Nenhuma vaga nova";
  return count === 1 ? "1 vaga nova" : `${count} vagas novas`;
}

/**
 * Estado do botão "Atualizar vagas". `requestedAt` é quando a pessoa pediu a
 * atualização (null = ainda não pediu). A rodada pedida termina quando o
 * agendador registra uma rodada iniciada depois do pedido e não há fonte em
 * coleta.
 */
export function refreshView(
  status: SchedulerStatus | undefined,
  requestedAt: number | null,
): RefreshView {
  if (!status) return { kind: "loading" };
  if (status.quotaFull && status.runningSource === null) {
    return { kind: "quota", label: QUOTA_TEXT };
  }
  if (requestedAt === null) {
    return status.activeSources === 0
      ? { kind: "no-sources" }
      : { kind: "idle" };
  }
  const finished =
    status.runningSource === null && (status.lastCycleAt ?? 0) >= requestedAt;
  if (!finished) {
    if (status.cycleTotal > 0 && status.runningSource !== null) {
      const current = Math.min(status.cycleDone + 1, status.cycleTotal);
      return {
        kind: "running",
        label: `Atualizando… ${current} de ${status.cycleTotal} ${status.cycleTotal === 1 ? "fonte" : "fontes"}`,
      };
    }
    return { kind: "running", label: "Atualizando…" };
  }
  if (status.offline) {
    return {
      kind: "offline",
      label:
        "Sem conexão: não consegui falar com as fontes. As vagas já coletadas continuam aqui; tento de novo em alguns minutos.",
    };
  }
  return { kind: "done", label: newJobsText(status.lastCycleNew) };
}
