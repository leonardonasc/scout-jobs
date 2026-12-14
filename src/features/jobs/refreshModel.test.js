import { describe, expect, test } from "bun:test";
import { refreshView } from "./refreshModel";

const status = (over = {}) => ({
  pausedUntil: null,
  pausedIndefinitely: false,
  runningSource: null,
  lastCycleAt: 100,
  nextCheckAt: null,
  offline: false,
  activeSources: 3,
  cycleDone: 0,
  cycleTotal: 0,
  lastCycleNew: 0,
  quotaFull: false,
  ...over,
});

describe("refreshView", () => {
  test("loading and idle states", () => {
    expect(refreshView(undefined, null)).toEqual({ kind: "loading" });
    expect(refreshView(status(), null)).toEqual({ kind: "idle" });
    expect(refreshView(status({ activeSources: 0 }), null)).toEqual({
      kind: "no-sources",
    });
  });

  test("an older cycle does not count as the requested refresh", () => {
    expect(refreshView(status({ lastCycleAt: 100 }), 200)).toEqual({
      kind: "running",
      label: "Atualizando…",
    });
  });

  test("progress shows the source being collected", () => {
    const view = refreshView(
      status({ runningSource: "Remotive", cycleDone: 1, cycleTotal: 4 }),
      200,
    );
    expect(view).toEqual({
      kind: "running",
      label: "Atualizando… 2 de 4 fontes",
    });
    expect(
      refreshView(
        status({ runningSource: "X", cycleDone: 0, cycleTotal: 1 }),
        200,
      ).label,
    ).toBe("Atualizando… 1 de 1 fonte");
  });

  test("summary after the cycle", () => {
    expect(
      refreshView(status({ lastCycleAt: 250, lastCycleNew: 7 }), 200),
    ).toEqual({ kind: "done", label: "7 vagas novas" });
    expect(
      refreshView(status({ lastCycleAt: 250, lastCycleNew: 1 }), 200).label,
    ).toBe("1 vaga nova");
    expect(
      refreshView(status({ lastCycleAt: 250, lastCycleNew: 0 }), 200).label,
    ).toBe("Nenhuma vaga nova");
  });

  test("offline is reported clearly", () => {
    const view = refreshView(status({ lastCycleAt: 250, offline: true }), 200);
    expect(view.kind).toBe("offline");
    expect(view.label).toContain("Sem conexão");
  });

  test("full quota explains why nothing is collected", () => {
    const view = refreshView(status({ quotaFull: true }), null);
    expect(view.kind).toBe("quota");
    expect(refreshView(status({ quotaFull: true }), 50).kind).toBe("quota");
    // Uma coleta já em andamento continua mostrando o progresso.
    expect(
      refreshView(status({ quotaFull: true, runningSource: "X" }), 200).kind,
    ).toBe("running");
  });
});
