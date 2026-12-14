import { describe, expect, test } from "bun:test";
import {
  addDetectedStacks,
  addTargetRoles,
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
  joinMonthYear,
  mergeAchievements,
  missingStacks,
  monthYearLabel,
  moveItem,
  newEducation,
  newSkill,
  parseMoneyToCents,
  preferencesToForm,
  rebaseDraft,
  removeAt,
  roleSuggestions,
  sameDraft,
  splitComma,
  splitLines,
  splitMonthYear,
  stackKey,
  TARGET_ROLES_NAME,
  targetRolesFromDirections,
  targetRolesToDirections,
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
      description: "• Primeira\n• Segunda",
    };
    const experience = formToExperience(form);
    expect(experience.endDate).toBeNull();
    expect(experience.stacks).toEqual(["React", "Rust"]);
    expect(experience.achievements).toEqual([]);
    expect(experience.description).toBe("• Primeira\n• Segunda");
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

describe("stacks detectadas na descrição", () => {
  test("variações contam como a mesma stack", () => {
    expect(stackKey("Node.js")).toBe(stackKey("node"));
    expect(stackKey("Next.js")).toBe(stackKey("nextjs"));
    expect(stackKey("JS")).not.toBe(stackKey(""));
  });

  test("Next, React, TypeScript entram sem repetir as da pessoa", () => {
    const result = addDetectedStacks(
      "react, Figma",
      ["Next.js", "React", "TypeScript"],
      [],
    );
    expect(result.stacksText).toBe("react, Figma, Next.js, TypeScript");
    expect(result.added).toEqual(["Next.js", "TypeScript"]);
  });

  test("stack removida só volta se a tecnologia for escrita de novo", () => {
    // A pessoa tirou TypeScript; a descrição continua citando as mesmas.
    const same = addDetectedStacks(
      "React",
      ["React", "TypeScript"],
      ["React", "TypeScript"],
    );
    expect(same.added).toEqual([]);
    expect(same.stacksText).toBe("React");
    const more = addDetectedStacks(
      "React",
      ["React", "TypeScript", "Docker"],
      ["React", "TypeScript"],
    );
    expect(more.stacksText).toBe("React, Docker");
  });

  test("detectadas que faltam nas stacks", () => {
    expect(missingStacks("Node", ["Node.js", "Rust"])).toEqual(["Rust"]);
  });

  test("conquistas antigas viram linhas da descrição", () => {
    expect(mergeAchievements("", ["Entrega", " "])).toBe("• Entrega");
    expect(mergeAchievements("Texto\n", ["A", "B"])).toBe("Texto\n• A\n• B");
    expect(mergeAchievements("Texto", [])).toBe("Texto");
  });

  test("leitura das stacks detectadas não marca a seção como alterada", () => {
    const base = experienceToForm({
      id: 5,
      company: "E",
      role: "Dev",
      employmentType: null,
      location: null,
      startDate: "2022-01",
      endDate: null,
      isCurrent: true,
      description: "React",
      achievements: [],
      stacks: [],
      visibility: "visible",
    });
    expect(sameDraft(base, { ...base, detectedStacks: ["React"] })).toBe(true);
    expect(sameDraft(base, { ...base, stacksText: "React" })).toBe(false);
  });

  test("experiência antiga com conquistas aparece com descrição", () => {
    const form = experienceToForm({
      id: 3,
      company: "Empresa",
      role: "Dev",
      employmentType: null,
      location: null,
      startDate: "2022-01",
      endDate: null,
      isCurrent: true,
      description: null,
      achievements: ["Entrega"],
      stacks: [],
      visibility: "visible",
    });
    expect(form.description).toBe("• Entrega");
    expect(formToExperience(form).achievements).toEqual([]);
  });
});

describe("datas de cursos: mês e ano ou só o ano", () => {
  test("rótulo por extenso", () => {
    expect(monthYearLabel("2023-12")).toBe("dezembro de 2023");
    expect(monthYearLabel("2023-00")).toBe("2023");
    expect(monthYearLabel("")).toBe("");
    expect(monthYearLabel(null)).toBe("");
  });

  test("separa e junta sem inventar o mês", () => {
    expect(splitMonthYear("2023-12")).toEqual({ year: "2023", month: "12" });
    expect(splitMonthYear("2023-00")).toEqual({ year: "2023", month: "" });
    expect(joinMonthYear("2023", "")).toBe("2023-00");
    expect(joinMonthYear("2023", "03")).toBe("2023-03");
    expect(joinMonthYear("", "03")).toBe("");
    expect(joinMonthYear("23", "03")).toBe("");
  });
});

describe("cargos-alvo em lista única", () => {
  const direction = (name, roles, extra = {}) => ({
    id: null,
    name,
    objective: null,
    priority: 3,
    roles,
    focusSkills: [],
    ...extra,
  });

  test("junta cargos e nomes dos direcionamentos antigos sem repetir", () => {
    const form = targetRolesFromDirections([
      direction("Full Stack", ["Desenvolvedor Full Stack", "full stack"], {
        id: 4,
        focusSkills: ["React"],
      }),
      direction("Backend", ["Desenvolvedor Backend"], { objective: "APIs" }),
    ]);
    expect(form.id).toBe(4);
    expect(form.roles).toEqual([
      "Desenvolvedor Full Stack",
      "full stack",
      "Desenvolvedor Backend",
      "Backend",
    ]);
    expect(form.focusSkills).toEqual(["React"]);
    expect(form.objective).toBe("APIs");
  });

  test("a lista única não vira um cargo", () => {
    const form = targetRolesFromDirections([
      direction(TARGET_ROLES_NAME, ["Frontend"], { id: 1 }),
    ]);
    expect(form.roles).toEqual(["Frontend"]);
    expect(targetRolesToDirections(form)).toEqual([
      {
        id: 1,
        name: TARGET_ROLES_NAME,
        objective: null,
        priority: 1,
        roles: ["Frontend"],
        focusSkills: [],
      },
    ]);
    expect(targetRolesToDirections({ ...form, roles: [] })).toEqual([]);
  });

  test("adiciona vários por vírgula e avisa os repetidos", () => {
    const result = addTargetRoles(
      ["Frontend"],
      "frontend, Backend ,  Dev  Júnior",
    );
    expect(result.roles).toEqual(["Frontend", "Backend", "Dev Júnior"]);
    expect(result.repeated).toEqual(["frontend"]);
    expect(addTargetRoles([], "x".repeat(121)).tooLong).toBe(true);
  });

  test("sugestões usam o título e os cargos das experiências", () => {
    const suggestions = roleSuggestions(
      {
        basics: { headline: "Desenvolvedor Frontend" },
        experiences: [{ role: "Dev React" }],
      },
      ["desenvolvedor frontend"],
    );
    expect(suggestions[0]).toBe("Dev React");
    expect(suggestions).not.toContain("Desenvolvedor Frontend");
    expect(suggestions.length).toBeLessThanOrEqual(8);
  });
});
