import { describe, expect, test } from "bun:test";
import {
  defaultSelection,
  missingProfile,
  selectionSummary,
  senioritySummary,
} from "./findModel.ts";

const entry = (key, kind, active = false) => ({
  key,
  name: key,
  kind,
  url: `https://${key}.example`,
  description: "",
  terms: null,
  intervalSeconds: 3600,
  registered: active,
  active,
});

const catalog = {
  version: 1,
  checkedAt: "2026-12-14",
  roles: ["Desenvolvedor Full Stack"],
  searchTerms: ["full stack developer"],
  skills: ["React"],
  seniority: "junior",
  seniorities: ["trainee", "junior", "mid"],
  entries: [
    entry("himalayas", "api"),
    entry("remotive", "api", true),
    entry("gh-vtex", "company"),
    entry("gh-inter", "company"),
  ],
};

describe("assistente de fontes", () => {
  test("marca o que ainda não está ativo", () => {
    expect([...defaultSelection(catalog)]).toEqual([
      "himalayas",
      "gh-vtex",
      "gh-inter",
    ]);
  });

  test("resume o que será consultado", () => {
    expect(selectionSummary(catalog, defaultSelection(catalog))).toBe(
      "Vou consultar 1 site de vagas remotas e 2 páginas de empresas, guardar só as vagas com os seus cargos e ordenar pela compatibilidade com o seu perfil.",
    );
    expect(selectionSummary(catalog, new Set())).toBe(
      "Nenhuma fonte escolhida.",
    );
    expect(selectionSummary(catalog, new Set(["gh-vtex"]))).toContain(
      "1 página de empresa,",
    );
  });

  test("explica o filtro de senioridade", () => {
    expect(senioritySummary(catalog)).toBe(
      "Sua senioridade: Júnior. Entram vagas Trainee, Júnior e Pleno, além das que não dizem o nível.",
    );
    expect(
      senioritySummary({ ...catalog, seniority: null, seniorities: [] }),
    ).toContain("não informada");
  });

  test("sem cargos no perfil pede o currículo", () => {
    expect(missingProfile(catalog)).toBe(false);
    expect(missingProfile({ ...catalog, roles: [] })).toBe(true);
  });
});
