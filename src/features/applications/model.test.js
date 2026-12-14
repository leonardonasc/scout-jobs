import { describe, expect, test } from "bun:test";
import {
  columns,
  fromDateInput,
  fromLocalInput,
  groupByDay,
  historyText,
  moveItem,
  neighbourStage,
  responseRate,
  toDateInput,
  toLocalInput,
  toStageInputs,
} from "./model";

const stage = (id, sortOrder, over = {}) => ({
  id,
  name: `E${id}`,
  sortOrder,
  terminalKind: null,
  marksApplied: false,
  active: true,
  inUse: 0,
  ...over,
});
const app = (publicId, stageId) => ({ publicId, stageId, title: publicId });

describe("kanban", () => {
  const stages = [stage(2, 2), stage(1, 1), stage(3, 3, { active: false })];

  test("columns follow stage order and hide empty inactive stages", () => {
    const result = columns(stages, [app("a", 1), app("b", 2), app("c", 1)]);
    expect(result.map((c) => c.stage.id)).toEqual([1, 2]);
    expect(result[0].items.map((i) => i.publicId)).toEqual(["a", "c"]);
    const withInactive = columns(stages, [app("d", 3)]);
    expect(withInactive.map((c) => c.stage.id)).toEqual([1, 2, 3]);
  });

  test("keyboard moves only to active neighbours", () => {
    expect(neighbourStage(stages, 1, 1)?.id).toBe(2);
    expect(neighbourStage(stages, 1, -1)).toBeNull();
    expect(neighbourStage(stages, 2, 1)).toBeNull();
    expect(neighbourStage(stages, 3, -1)?.id).toBe(2);
  });
});

describe("helpers", () => {
  test("history lines", () => {
    expect(
      historyText({ eventType: "stage", oldValue: "A", newValue: "B" }),
    ).toBe("Etapa: A → B");
    expect(
      historyText({ eventType: "archived", newValue: "Vaga encerrada" }),
    ).toBe("Arquivada: Vaga encerrada");
    expect(historyText({ eventType: "resume", newValue: null })).toBe(
      "Currículo desvinculado",
    );
  });

  test("response rate", () => {
    expect(responseRate({ applied: 0, responded: 0 })).toBe("—");
    expect(responseRate({ applied: 3, responded: 1 })).toBe("33%");
  });

  test("local date inputs round-trip", () => {
    const ms = new Date(2026, 11, 14, 9, 30).getTime();
    expect(toLocalInput(ms)).toBe("2026-12-14T09:30");
    expect(fromLocalInput("2026-12-14T09:30")).toBe(ms);
    expect(fromLocalInput("")).toBeNull();
    expect(toDateInput(fromDateInput("2026-12-14"))).toBe("2026-12-14");
    expect(toLocalInput(null)).toBe("");
  });

  test("stage editing helpers", () => {
    const inputs = toStageInputs([stage(2, 2), stage(1, 1)]);
    expect(inputs.map((s) => s.id)).toEqual([1, 2]);
    expect(moveItem([1, 2, 3], 0, 1)).toEqual([2, 1, 3]);
    expect(moveItem([1, 2, 3], 0, -1)).toEqual([1, 2, 3]);
  });

  test("events grouped by day", () => {
    const a = new Date(2026, 11, 15, 10).getTime();
    const b = new Date(2026, 11, 14, 18).getTime();
    const c = new Date(2026, 11, 15, 8).getTime();
    const groups = groupByDay([
      { startsAt: a },
      { startsAt: b },
      { startsAt: c },
    ]);
    expect(groups.map(([day]) => day)).toEqual(["2026-12-14", "2026-12-15"]);
    expect(groups[1][1].map((e) => e.startsAt)).toEqual([c, a]);
  });
});
