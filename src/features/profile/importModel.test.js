import { describe, expect, test } from "bun:test";
import {
  applyExperiencePatch,
  applyLanguagePatch,
  applyProjectPatch,
  applySkillPatch,
  buildReview,
  countSelected,
  reviewToPatch,
  unionList,
} from "./importModel.ts";
import {
  experienceToForm,
  languageToForm,
  projectToForm,
  skillToForm,
} from "./model.ts";

const experience = (overrides = {}) => ({
  id: null,
  company: "Empresa Exemplo",
  role: "Desenvolvedor",
  employmentType: null,
  location: null,
  startDate: "2022-03",
  endDate: null,
  isCurrent: true,
  description: null,
  achievements: [],
  stacks: [],
  visibility: "visible",
  ...overrides,
});

const project = (overrides = {}) => ({
  id: null,
  name: "projeto-exemplo",
  kind: "personal",
  description: null,
  features: [],
  repoUrl: "https://github.com/exemplo/projeto-exemplo",
  demoUrl: null,
  startDate: null,
  endDate: null,
  stacks: [],
  visibility: "visible",
  ...overrides,
});

const skill = (name) => ({
  id: null,
  name,
  category: null,
  level: null,
  yearsExperience: null,
  context: null,
  visibility: "visible",
  evidence: [],
});

const emptyBasics = {
  fullName: "",
  headline: null,
  summary: null,
  email: null,
  phone: null,
  city: null,
  region: null,
  countryCode: null,
  links: { linkedin: null, github: null, portfolio: null, website: null },
  seniority: null,
  freeContext: null,
  visibility: {},
};

const documentWith = (overrides = {}) => ({
  revision: 3,
  updatedAt: null,
  basics: emptyBasics,
  preferences: {},
  directions: [],
  experiences: [],
  projects: [],
  educations: [],
  certifications: [],
  languages: [],
  skills: [],
  ...overrides,
});

const proposal = (overrides = {}) => ({
  source: "resume",
  basics: {},
  experiences: [],
  projects: [],
  educations: [],
  certifications: [],
  languages: [],
  skills: [],
  warnings: [],
  textPreview: null,
  ...overrides,
});

describe("buildReview", () => {
  test("imported site becomes portfolio; the removed 'other site' field is never proposed", () => {
    const review = buildReview(
      proposal({ basics: { website: "https://exemplo.dev" } }),
      documentWith(),
    );
    expect(review.basics.map((item) => [item.field, item.imported])).toEqual([
      ["portfolio", "https://exemplo.dev"],
    ]);
    const withPortfolio = buildReview(
      proposal({
        basics: {
          portfolio: "https://portfolio.dev",
          website: "https://blog.dev",
        },
      }),
      documentWith(),
    );
    expect(withPortfolio.basics.map((item) => item.field)).toEqual([
      "portfolio",
    ]);
    expect(withPortfolio.basics[0].imported).toBe("https://portfolio.dev");
  });

  test("basics: empty fields preselected, conflicts need opt-in, equal values skipped", () => {
    const document = documentWith({
      basics: {
        ...emptyBasics,
        fullName: "Pessoa Atual",
        links: { ...emptyBasics.links, github: "https://github.com/exemplo/" },
      },
    });
    const review = buildReview(
      proposal({
        basics: {
          fullName: "Outra Pessoa",
          email: "exemplo@example.com",
          github: "github.com/Exemplo",
        },
      }),
      document,
    );
    const byField = Object.fromEntries(
      review.basics.map((item) => [item.field, item]),
    );
    expect(byField.github).toBeUndefined();
    expect(byField.fullName.conflict).toBe(true);
    expect(byField.fullName.selected).toBe(false);
    expect(byField.fullName.current).toBe("Pessoa Atual");
    expect(byField.email.conflict).toBe(false);
    expect(byField.email.selected).toBe(true);
  });

  test("duplicates: experiences and projects fill, others are locked", () => {
    const document = documentWith({
      experiences: [experience({ id: 7, company: "empresa exemplo" })],
      projects: [project({ id: 9, name: "Outro nome" })],
      languages: [
        { id: 1, language: "Inglês", level: "advanced", visibility: "visible" },
      ],
      skills: [{ ...skill("TypeScript"), id: 2 }],
    });
    const review = buildReview(
      proposal({
        experiences: [experience(), experience({ company: "Nova" })],
        projects: [
          project({
            repoUrl: "http://www.github.com/exemplo/projeto-exemplo/",
          }),
        ],
        languages: [
          {
            id: null,
            language: "ingles",
            level: "basic",
            visibility: "visible",
          },
        ],
        skills: ["typescript", "Rust"],
      }),
      document,
    );
    expect(review.experiences.map((item) => item.existingId)).toEqual([
      7,
      null,
    ]);
    expect(review.experiences.map((item) => item.selected)).toEqual([
      false,
      true,
    ]);
    expect(review.projects[0].existingId).toBe(9);
    expect(review.languages[0].locked).toBe(true);
    expect(review.skills.map((item) => item.locked)).toEqual([true, false]);
    expect(countSelected(review)).toBe(2);
  });
});

describe("reviewToPatch", () => {
  test("keeps only selected, unlocked items and splits add/fill", () => {
    const document = documentWith({
      experiences: [experience({ id: 7 })],
      skills: [{ ...skill("Rust"), id: 3 }],
    });
    const review = buildReview(
      proposal({
        basics: { headline: "Desenvolvedor" },
        experiences: [experience(), experience({ company: "Nova" })],
        skills: ["Rust", "React"],
      }),
      document,
    );
    review.experiences[0].selected = true;
    review.skills[0].selected = true; // bloqueado: deve ser ignorado
    const patch = reviewToPatch(review, 4);
    expect(patch.seq).toBe(4);
    expect(patch.basics).toEqual({ headline: "Desenvolvedor" });
    expect(patch.experiences.fill.map((item) => item.id)).toEqual([7]);
    expect(patch.experiences.add.map((item) => item.company)).toEqual(["Nova"]);
    expect(patch.experiences.add[0].id).toBeNull();
    expect(patch.skills.map((item) => item.name)).toEqual(["React"]);
  });
});

describe("apply patch to drafts", () => {
  const basePatch = {
    seq: 1,
    basics: {},
    experiences: { add: [], fill: [] },
    projects: { add: [], fill: [] },
    educations: [],
    certifications: [],
    languages: [],
    skills: [],
  };

  test("experience fill only completes empty fields and unions lists", () => {
    const existing = experienceToForm(
      experience({
        id: 7,
        location: "Remoto",
        achievements: ["Reduziu custos"],
        stacks: ["React"],
      }),
    );
    const result = applyExperiencePatch([existing], {
      ...basePatch,
      experiences: {
        add: [experience({ company: "Nova" })],
        fill: [
          experience({
            id: 7,
            location: "Outro lugar",
            description: "Descrição importada",
            achievements: ["reduziu custos", "Novo resultado"],
            stacks: ["react", "Rust"],
          }),
        ],
      },
    });
    expect(result).toHaveLength(2);
    expect(result[0].key).toBe(existing.key);
    expect(result[0].location).toBe("Remoto");
    // Conquistas antigas já aparecem na descrição; a importada não sobrescreve.
    expect(result[0].description).toBe("• Reduziu custos");
    expect(result[0]).not.toHaveProperty("achievementsText");
    expect(result[0].stacksText).toBe("React, Rust");
    expect(result[1].company).toBe("Nova");
    expect(result[1].id).toBeNull();
  });

  test("project fill keeps existing urls", () => {
    const existing = projectToForm(
      project({ id: 9, demoUrl: "https://demo.example" }),
    );
    const [result] = applyProjectPatch([existing], {
      ...basePatch,
      projects: {
        add: [],
        fill: [
          project({
            id: 9,
            demoUrl: "https://outro.example",
            startDate: "2021-05",
          }),
        ],
      },
    });
    expect(result.demoUrl).toBe("https://demo.example");
    expect(result.startDate).toBe("2021-05");
  });

  test("simple lists skip items already in the draft", () => {
    const skills = applySkillPatch([skillToForm(skill("Rust"))], {
      ...basePatch,
      skills: [skill("rust"), skill("React")],
    });
    expect(skills.map((item) => item.name)).toEqual(["Rust", "React"]);
    const languages = applyLanguagePatch(
      [
        languageToForm({
          id: null,
          language: "Espanhol",
          level: "basic",
          visibility: "visible",
        }),
      ],
      {
        ...basePatch,
        languages: [
          {
            id: null,
            language: "Inglês",
            level: "advanced",
            visibility: "visible",
          },
        ],
      },
    );
    expect(languages).toHaveLength(2);
  });

  test("unionList ignores case and accents", () => {
    expect(
      unionList(["Node.js", "Programação"], ["node.js", "programacao", "Go"]),
    ).toEqual(["Node.js", "Programação", "Go"]);
  });
});

describe("experiência importada sem descrição", () => {
  test("conquistas importadas entram na descrição vazia", () => {
    const existing = experienceToForm(experience({ id: 9 }));
    const result = applyExperiencePatch([existing], {
      experiences: {
        add: [],
        fill: [
          experience({
            id: 9,
            description: "Next, React",
            achievements: ["Entregou o app"],
          }),
        ],
      },
      projects: { add: [], fill: [] },
      educations: { add: [], fill: [] },
      certifications: { add: [], fill: [] },
      languages: [],
      skills: [],
    });
    expect(result[0].description).toBe("Next, React\n• Entregou o app");
  });
});
