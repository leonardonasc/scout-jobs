import { describe, expect, test } from "bun:test";
import {
  classificationLabel,
  DEFAULT_MIN_SCORE,
  minScoreLabel,
  readMinScore,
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
