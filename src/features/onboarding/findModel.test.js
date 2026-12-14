import { describe, expect, test } from "bun:test";
import {
  defaultSelection,
  missingProfile,
  selectionSummary,
} from "./findModel.ts";

const entry = (key, kind, active = false, brazilCoverage = "brazil") => ({
  brazilCoverage,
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
  entries: [
    entry("himalayas", "api", false, "mixed"),
    entry("remotive", "api", true, "global"),
    entry("gh-vtex", "company", false, "mixed"),
    entry("gh-inter", "company"),
    entry("gh-gitlab", "company", false, "global"),
  ],
};

describe("assistente de fontes", () => {
  test("marca o que ainda não está ativo, menos as fontes globais", () => {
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

  test("sem cargos no perfil pede o currículo", () => {
    expect(missingProfile(catalog)).toBe(false);
    expect(missingProfile({ ...catalog, roles: [] })).toBe(true);
  });
});
