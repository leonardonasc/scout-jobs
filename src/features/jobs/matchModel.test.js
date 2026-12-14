import { describe, expect, test } from "bun:test";
import {
  classificationLabel,
  DEFAULT_MIN_SCORE,
  groupJobs,
  hiddenText,
  minScoreLabel,
  outsideBrazilText,
  readMinScore,
  readSort,
  scoreTone,
} from "./matchModel.ts";

const storage = (value) => ({ getItem: () => value });

describe("readMinScore", () => {
  test("usa 70% por padrão", () => {
    expect(readMinScore(storage(null))).toBe(DEFAULT_MIN_SCORE);
    expect(readMinScore(null)).toBe(70);
  });
  test("respeita valor salvo válido, inclusive 0 (todas)", () => {
    expect(readMinScore(storage("0"))).toBe(0);
    expect(readMinScore(storage("90"))).toBe(90);
  });
  test("ignora valor inválido", () => {
    expect(readMinScore(storage("abc"))).toBe(70);
    expect(readMinScore(storage("33"))).toBe(70);
  });
});

test("rótulos e tons", () => {
  expect(minScoreLabel(0)).toBe("Mostrar todas");
  expect(minScoreLabel(80)).toBe("80% ou mais");
  expect(classificationLabel("muito baixa")).toBe("Muito baixa");
  expect(classificationLabel(null)).toBe("Sem nota");
  expect(scoreTone(90)).toBe("high");
  expect(scoreTone(60)).toBe("mid");
  expect(scoreTone(10)).toBe("low");
  expect(scoreTone(null)).toBe("none");
});

describe("job sorting and hidden count", () => {
  test("sort preference falls back to best match first", () => {
    expect(readSort(null)).toBe("score_desc");
    expect(readSort({ getItem: () => "recent" })).toBe("recent");
    expect(readSort({ getItem: () => "bogus" })).toBe("score_desc");
  });

  test("only the recent order is grouped by day; others keep backend order", () => {
    const a = { id: "a", firstSeenAt: new Date(2026, 11, 14, 10).getTime() };
    const b = { id: "b", firstSeenAt: new Date(2026, 11, 13, 10).getTime() };
    const c = { id: "c", firstSeenAt: new Date(2026, 11, 14, 8).getTime() };
    const byScore = groupJobs([b, a, c], "score_desc");
    expect(byScore).toHaveLength(1);
    expect(byScore[0].day).toBeNull();
    expect(byScore[0].jobs.map((j) => j.id)).toEqual(["b", "a", "c"]);
    const recent = groupJobs([a, c, b], "recent");
    expect(recent.map((g) => g.day)).toEqual(["2026-12-14", "2026-12-13"]);
    expect(groupJobs([], "score_desc")).toEqual([]);
  });

  test("hidden text", () => {
    expect(hiddenText(0, 0)).toBeNull();
    expect(hiddenText(1, 0)).toBe("1 vaga oculta pela compatibilidade mínima.");
    expect(hiddenText(5, 2)).toBe(
      "5 vagas ocultas pela compatibilidade mínima (2 com análise incompleta ou sem nota).",
    );
  });
});

test("outsideBrazilText explains the Brazil-only filter", () => {
  expect(outsideBrazilText(0)).toBeNull();
  expect(outsideBrazilText(1)).toContain("1 vaga oculta");
  expect(outsideBrazilText(36)).toContain("36 vagas ocultas");
});
