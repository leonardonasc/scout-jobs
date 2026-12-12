import { describe, expect, test } from "bun:test";
import {
  describeField,
  evidenceToForm,
  experienceToForm,
  FormError,
  formatCents,
  formToEducation,
  formToEvidence,
  formToExperience,
  formToPreferences,
  formToSkill,
  moveItem,
  newEducation,
  newSkill,
  parseMoneyToCents,
  preferencesToForm,
  rebaseDraft,
  removeAt,
  sameDraft,
  splitComma,
  splitLines,
} from "./model.ts";

describe("profile text helpers", () => {
  test("comma and line lists drop blanks", () => {
    expect(splitComma(" React, ,TypeScript ,")).toEqual([
      "React",
      "TypeScript",
    ]);
    expect(splitLines("a\r\n\n b \n")).toEqual(["a", "b"]);
  });

  test("money parses BR formats to cents and rejects garbage", () => {
    expect(parseMoneyToCents("8000")).toBe(800000);
    expect(parseMoneyToCents("8.000,50")).toBe(800050);
    expect(parseMoneyToCents("8000,5")).toBe(800050);
    expect(parseMoneyToCents("")).toBeNull();
    expect(parseMoneyToCents("abc")).toBeUndefined();
    expect(parseMoneyToCents("-10")).toBeUndefined();
    expect(formatCents(800050)).toBe("8000,50");
    expect(formatCents(800000)).toBe("8000");
    expect(formatCents(null)).toBe("");
  });
});

describe("list editing", () => {
  test("move and remove keep other items", () => {
    expect(moveItem(["a", "b", "c"], 0, 1)).toEqual(["b", "a", "c"]);
    expect(moveItem(["a", "b"], 0, -1)).toEqual(["a", "b"]);
    expect(removeAt(["a", "b", "c"], 1)).toEqual(["a", "c"]);
  });

  test("draft comparison ignores render keys", () => {
    const experience = {
      id: 1,
      company: "Empresa",
      role: "Dev",
      employmentType: null,
      location: null,
      startDate: "2022-01",
      endDate: null,
      isCurrent: true,
      description: null,
      achievements: ["Entrega"],
      stacks: ["React"],
      visibility: "visible",
    };
    expect(
      sameDraft(experienceToForm(experience), experienceToForm(experience)),
    ).toBe(true);
  });
});

describe("form conversion", () => {
  test("current experience never sends an end date", () => {
    const form = {
      ...experienceToForm({
        id: null,
        company: "Empresa",
        role: "Dev",
        employmentType: null,
        location: null,
        startDate: "2022-01",
        endDate: "2023-01",
        isCurrent: false,
        description: null,
        achievements: [],
        stacks: [],
        visibility: "no_ai",
      }),
      isCurrent: true,
      stacksText: "React, Rust",
      achievementsText: "Primeira\nSegunda",
    };
    const experience = formToExperience(form);
    expect(experience.endDate).toBeNull();
    expect(experience.stacks).toEqual(["React", "Rust"]);
    expect(experience.achievements).toEqual(["Primeira", "Segunda"]);
    expect(experience.visibility).toBe("no_ai");
  });

  test("preferences omit currency without salary and reject bad values", () => {
    const form = preferencesToForm({
      workplaces: ["remote"],
      seniorities: [],
      regions: ["Região A", "Região B"],
      remoteBrazil: true,
      contractTypes: [],
      salaryMin: null,
      salaryMax: null,
      salaryCurrency: null,
      salaryPeriod: null,
      exclusions: [],
    });
    expect(form.regionsText).toBe("Região A, Região B");
    expect(formToPreferences(form).salaryCurrency).toBeNull();
    expect(
      formToPreferences({ ...form, salaryMinText: "7000" }).salaryCurrency,
    ).toBe("BRL");
    expect(() =>
      formToPreferences({ ...form, salaryMaxText: "muito" }),
    ).toThrow(FormError);
  });

  test("evidence link round trips experience, project and free text", () => {
    for (const evidence of [
      { experienceId: 3, projectId: null, description: null },
      { experienceId: null, projectId: 7, description: "Backend" },
      { experienceId: null, projectId: null, description: "Curso" },
    ]) {
      expect(formToEvidence(evidenceToForm(evidence))).toEqual(evidence);
    }
  });

  test("numeric fields report the item path", () => {
    try {
      formToSkill({ ...newSkill(), name: "Rust", yearsText: "dois" }, 4);
      throw new Error("expected failure");
    } catch (error) {
      expect(error).toBeInstanceOf(FormError);
      expect(error.field).toBe("skills[4].yearsExperience");
    }
    expect(
      formToSkill({ ...newSkill(), name: "Rust", yearsText: "2,5" }, 0)
        .yearsExperience,
    ).toBe(2.5);
    expect(() =>
      formToEducation({ ...newEducation(), workloadHoursText: "1.5" }, 0),
    ).toThrow(FormError);
  });
});

describe("error labels", () => {
  test("backend field paths become readable labels", () => {
    expect(describeField("experiences[1].endDate")).toBe("Item 2 · Fim");
    expect(describeField("skills[0].evidence[2].experienceId")).toBe(
      "Item 1 · Evidência 3 · Experiência vinculada",
    );
    expect(describeField("links.github")).toBe("GitHub");
    expect(describeField(undefined)).toBeNull();
  });
});

describe("rebaseDraft", () => {
  const sent = [{ key: "a", id: null, name: "Alfa" }];
  const saved = [{ key: "x", id: 10, name: "Alfa" }];

  test("sem edições durante a gravação, vale o que o banco devolveu", () => {
    expect(rebaseDraft(sent, sent, saved)).toBe(saved);
  });

  test("edições feitas durante a gravação ficam e recebem o id salvo", () => {
    const current = [
      { key: "a", id: null, name: "Alfa Ltda" },
      { key: "b", id: null, name: "Nova" },
    ];
    expect(rebaseDraft(current, sent, saved)).toEqual([
      { key: "a", id: 10, name: "Alfa Ltda" },
      { key: "b", id: null, name: "Nova" },
    ]);
  });

  test("formulário simples mantém o que foi digitado", () => {
    const current = { name: "Pessoa Exem" };
    expect(rebaseDraft(current, { name: "Pessoa" }, { name: "Pessoa" })).toBe(
      current,
    );
  });
});
