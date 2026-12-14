import { describe, expect, test } from "bun:test";
import { RevisionTracker, toBundle } from "./saveModel.ts";

describe("toBundle", () => {
  test("junta dados pessoais, preferências e seções num envio", () => {
    const basics = { fullName: "Pessoa Exemplo" };
    const bundle = toBundle([
      { kind: "basics", basics },
      { kind: "section", section: { kind: "skills", items: [] } },
      {
        kind: "section",
        section: { kind: "skills", items: [{ name: "Rust" }] },
      },
    ]);
    expect(bundle.basics).toBe(basics);
    expect(bundle.preferences).toBeUndefined();
    expect(bundle.sections).toEqual([
      { kind: "skills", items: [{ name: "Rust" }] },
    ]);
  });
});

describe("RevisionTracker", () => {
  test("salvamentos seguidos desta tela não geram falso conflito", () => {
    const tracker = new RevisionTracker();
    tracker.load(4);
    for (const revision of [5, 6, 7]) {
      tracker.start();
      // O backend emite o evento antes de responder ao salvamento.
      expect(tracker.observe(revision)).toBe(false);
      expect(tracker.finish(revision)).toBe(false);
      // Evento atrasado da própria gravação também é ignorado.
      expect(tracker.observe(revision)).toBe(false);
    }
    expect(tracker.known).toBe(7);
  });

  test("alteração de outra origem é detectada", () => {
    const tracker = new RevisionTracker();
    tracker.load(2);
    expect(tracker.observe(3)).toBe(true);
  });

  test("alteração externa durante um salvamento é avisada ao terminar", () => {
    const tracker = new RevisionTracker();
    tracker.load(2);
    tracker.start();
    expect(tracker.observe(3)).toBe(false);
    // Nosso salvamento falhou por conflito: a revisão 3 não é nossa.
    expect(tracker.finish()).toBe(true);
  });

  test("perfil recomeçado com revisão menor também conta como externo", () => {
    const tracker = new RevisionTracker();
    tracker.load(9);
    expect(tracker.observe(0)).toBe(true);
  });
});

describe("toBundle senioridade", () => {
  test("o seletor do topo vira um campo próprio do envio", () => {
    expect(toBundle([{ kind: "seniority", seniority: "junior" }])).toEqual({
      sections: [],
      seniority: { value: "junior" },
    });
    expect(
      toBundle([{ kind: "seniority", seniority: null }]).seniority,
    ).toEqual({ value: null });
  });
});
