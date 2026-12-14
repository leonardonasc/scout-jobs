import type {
  BasicsProposal,
  Certification,
  Education,
  Experience,
  ImportProposal,
  Language,
  ProfileDocument,
  Project,
  Skill,
} from "./api.ts";
import {
  type CertificationForm,
  certificationToForm,
  type EducationForm,
  type ExperienceForm,
  educationToForm,
  experienceToForm,
  joinComma,
  joinLines,
  type LanguageForm,
  languageToForm,
  PROFILE_SENIORITIES,
  type ProjectForm,
  projectToForm,
  type SkillForm,
  skillToForm,
  splitComma,
  splitLines,
} from "./model.ts";

export type BasicsKey = keyof BasicsProposal;

export const BASICS_LABELS: Record<BasicsKey, string> = {
  fullName: "Nome",
  headline: "Título profissional",
  summary: "Resumo",
  email: "E-mail",
  phone: "Telefone",
  city: "Cidade",
  region: "UF/região",
  linkedin: "LinkedIn",
  github: "GitHub",
  portfolio: "Portfólio",
  website: "Site",
  seniority: "Senioridade",
};

export type BasicsReview = {
  field: BasicsKey;
  label: string;
  current: string;
  imported: string;
  /** Texto mostrado na revisão quando o valor é um código (senioridade). */
  importedLabel: string;
  currentLabel: string;
  /** Valor atual diferente: só substitui com confirmação explícita. */
  conflict: boolean;
  selected: boolean;
};

export type ReviewItem<T> = {
  key: string;
  value: T;
  title: string;
  detail: string;
  /** id do item já existente equivalente, quando houver. */
  existingId: number | null;
  /** Item já no perfil sem possibilidade de complementar. */
  locked: boolean;
  selected: boolean;
};

export type ImportReview = {
  source: ImportProposal["source"];
  warnings: string[];
  textPreview: string | null;
  basics: BasicsReview[];
  experiences: ReviewItem<Experience>[];
  projects: ReviewItem<Project>[];
  educations: ReviewItem<Education>[];
  certifications: ReviewItem<Certification>[];
  languages: ReviewItem<Language>[];
  skills: ReviewItem<Skill>[];
};

/** Itens aceitos: `add` entra como novo; `fill` só completa campos vazios. */
export type ImportPatch = {
  seq: number;
  basics: Partial<Record<BasicsKey, string>>;
  experiences: { add: Experience[]; fill: Experience[] };
  projects: { add: Project[]; fill: Project[] };
  educations: Education[];
  certifications: Certification[];
  languages: Language[];
  skills: Skill[];
};

export function foldKey(value: string | null | undefined): string {
  return (value ?? "")
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .toLowerCase()
    .replace(/\s+/g, " ")
    .trim();
}

function currentBasics(document: ProfileDocument): Record<BasicsKey, string> {
  const basics = document.basics;
  return {
    fullName: basics.fullName,
    headline: basics.headline ?? "",
    summary: basics.summary ?? "",
    email: basics.email ?? "",
    phone: basics.phone ?? "",
    city: basics.city ?? "",
    region: basics.region ?? "",
    linkedin: basics.links.linkedin ?? "",
    github: basics.links.github ?? "",
    portfolio: basics.links.portfolio ?? "",
    website: basics.links.website ?? "",
    seniority: basics.seniority ?? "",
  };
}

function labelOf(field: BasicsKey, value: string): string {
  if (field !== "seniority") return value;
  return (
    PROFILE_SENIORITIES.find((option) => option.value === value)?.label ?? value
  );
}

function normalizeUrl(value: string): string {
  return foldKey(value)
    .replace(/^https?:\/\//, "")
    .replace(/^www\./, "")
    .replace(/\/+$/, "");
}

function sameValue(field: BasicsKey, left: string, right: string): boolean {
  const url = ["linkedin", "github", "portfolio", "website"].includes(field);
  return url
    ? normalizeUrl(left) === normalizeUrl(right)
    : foldKey(left) === foldKey(right);
}

function range(start: string | null, end: string | null, current = false) {
  if (!start && !end) return "";
  return `${start ?? "?"} – ${current ? "atual" : (end ?? "?")}`;
}

export function buildReview(
  proposal: ImportProposal,
  document: ProfileDocument,
): ImportReview {
  const current = currentBasics(document);
  const basics: BasicsReview[] = [];
  for (const field of Object.keys(BASICS_LABELS) as BasicsKey[]) {
    // "Outro site" saiu do perfil: o site importado só entra como portfólio.
    if (field === "website") continue;
    const raw =
      field === "portfolio"
        ? (proposal.basics.portfolio ?? proposal.basics.website)
        : proposal.basics[field];
    const imported = (raw ?? "").trim();
    if (!imported) continue;
    const existing = current[field].trim();
    if (existing && sameValue(field, existing, imported)) continue;
    const conflict = existing !== "";
    basics.push({
      field,
      label: BASICS_LABELS[field],
      current: existing,
      imported,
      importedLabel: labelOf(field, imported),
      currentLabel: labelOf(field, existing),
      conflict,
      selected: !conflict,
    });
  }

  let sequence = 0;
  const key = (prefix: string) => {
    sequence += 1;
    return `${prefix}-${sequence}`;
  };

  const experiences = proposal.experiences.map((item) => {
    const match = document.experiences.find(
      (existing) =>
        foldKey(existing.company) === foldKey(item.company) &&
        foldKey(existing.role) === foldKey(item.role) &&
        existing.startDate === item.startDate,
    );
    return {
      key: key("exp"),
      value: item,
      title:
        [item.role, item.company].filter(Boolean).join(" · ") || "Sem título",
      detail: range(item.startDate || null, item.endDate, item.isCurrent),
      existingId: match?.id ?? null,
      locked: false,
      selected: match === undefined,
    };
  });

  const projects = proposal.projects.map((item) => {
    const match = document.projects.find(
      (existing) =>
        (item.repoUrl !== null &&
          existing.repoUrl !== null &&
          normalizeUrl(existing.repoUrl) === normalizeUrl(item.repoUrl)) ||
        foldKey(existing.name) === foldKey(item.name),
    );
    return {
      key: key("proj"),
      value: item,
      title: item.name,
      detail: item.stacks.slice(0, 6).join(", "),
      existingId: match?.id ?? null,
      locked: false,
      selected: match === undefined,
    };
  });

  const simple = <T>(
    prefix: string,
    items: T[],
    title: (item: T) => string,
    detail: (item: T) => string,
    exists: (item: T) => boolean,
  ): ReviewItem<T>[] =>
    items.map((item) => {
      const duplicate = exists(item);
      return {
        key: key(prefix),
        value: item,
        title: title(item) || "Sem título",
        detail: detail(item),
        existingId: null,
        locked: duplicate,
        selected: !duplicate,
      };
    });

  const skillNames = new Set(
    document.skills.map((skill) => foldKey(skill.name)),
  );
  const skillItems: Skill[] = proposal.skills.map((name) => ({
    id: null,
    name,
    category: null,
    level: null,
    yearsExperience: null,
    context: null,
    visibility: "visible",
    evidence: [],
  }));

  return {
    source: proposal.source,
    warnings: proposal.warnings,
    textPreview: proposal.textPreview,
    basics,
    experiences,
    projects,
    educations: simple(
      "edu",
      proposal.educations,
      (item) => [item.course, item.institution].filter(Boolean).join(" · "),
      (item) => range(item.startDate, item.endDate),
      (item) =>
        document.educations.some(
          (existing) =>
            foldKey(existing.course) === foldKey(item.course) &&
            foldKey(existing.institution) === foldKey(item.institution),
        ),
    ),
    certifications: simple(
      "cert",
      proposal.certifications,
      (item) => item.title,
      (item) => [item.issuer, item.issuedAt].filter(Boolean).join(" · "),
      (item) =>
        document.certifications.some(
          (existing) => foldKey(existing.title) === foldKey(item.title),
        ),
    ),
    languages: simple(
      "lang",
      proposal.languages,
      (item) => item.language,
      (item) => item.level,
      (item) =>
        document.languages.some(
          (existing) => foldKey(existing.language) === foldKey(item.language),
        ),
    ),
    skills: simple(
      "skill",
      skillItems,
      (item) => item.name,
      () => "",
      (item) => skillNames.has(foldKey(item.name)),
    ),
  };
}

const chosen = <T>(items: ReviewItem<T>[]) =>
  items.filter((item) => item.selected && !item.locked);

export function reviewToPatch(review: ImportReview, seq: number): ImportPatch {
  const basics: ImportPatch["basics"] = {};
  for (const field of review.basics) {
    if (field.selected) basics[field.field] = field.imported;
  }
  const split = <T extends { id: number | null }>(items: ReviewItem<T>[]) => ({
    add: chosen(items)
      .filter((item) => item.existingId === null)
      .map((item) => ({ ...item.value, id: null })),
    fill: chosen(items)
      .filter((item) => item.existingId !== null)
      .map((item) => ({ ...item.value, id: item.existingId })),
  });
  return {
    seq,
    basics,
    experiences: split(review.experiences),
    projects: split(review.projects),
    educations: chosen(review.educations).map((item) => item.value),
    certifications: chosen(review.certifications).map((item) => item.value),
    languages: chosen(review.languages).map((item) => item.value),
    skills: chosen(review.skills).map((item) => item.value),
  };
}

export function countSelected(review: ImportReview): number {
  return (
    review.basics.filter((item) => item.selected).length +
    chosen(review.experiences).length +
    chosen(review.projects).length +
    chosen(review.educations).length +
    chosen(review.certifications).length +
    chosen(review.languages).length +
    chosen(review.skills).length
  );
}

/** Une listas sem repetir itens (comparação sem caixa/acentos). */
export function unionList(current: string[], incoming: string[]): string[] {
  const result = [...current];
  for (const item of incoming) {
    if (!result.some((existing) => foldKey(existing) === foldKey(item))) {
      result.push(item);
    }
  }
  return result;
}

// ---------------------------------------------------------------------------
// Aplicação do patch nos rascunhos das seções (nada é gravado aqui).
// ---------------------------------------------------------------------------

const fillText = (current: string, incoming: string | null | undefined) =>
  current.trim() === "" ? (incoming ?? "").trim() : current;

function mergeLines(current: string, incoming: string[]): string {
  return joinLines(unionList(splitLines(current), incoming));
}

function mergeComma(current: string, incoming: string[]): string {
  return joinComma(unionList(splitComma(current), incoming));
}

/** Completa somente campos vazios; listas recebem a união sem repetir. */
export function fillExperienceForm(
  form: ExperienceForm,
  incoming: Experience,
): ExperienceForm {
  return {
    ...form,
    employmentType: fillText(form.employmentType, incoming.employmentType),
    location: fillText(form.location, incoming.location),
    description: fillText(form.description, incoming.description),
    endDate:
      form.isCurrent || incoming.isCurrent
        ? form.endDate
        : fillText(form.endDate, incoming.endDate),
    achievementsText: mergeLines(form.achievementsText, incoming.achievements),
    stacksText: mergeComma(form.stacksText, incoming.stacks),
  };
}

export function fillProjectForm(
  form: ProjectForm,
  incoming: Project,
): ProjectForm {
  return {
    ...form,
    description: fillText(form.description, incoming.description),
    repoUrl: fillText(form.repoUrl, incoming.repoUrl),
    demoUrl: fillText(form.demoUrl, incoming.demoUrl),
    startDate: fillText(form.startDate, incoming.startDate),
    endDate: fillText(form.endDate, incoming.endDate),
    featuresText: mergeLines(form.featuresText, incoming.features),
    stacksText: mergeComma(form.stacksText, incoming.stacks),
  };
}

function fillById<
  F extends { id: number | null },
  T extends { id: number | null },
>(items: F[], fills: T[], fill: (form: F, incoming: T) => F): F[] {
  return items.map((form) => {
    const incoming = fills.find(
      (item) => item.id !== null && item.id === form.id,
    );
    return incoming ? fill(form, incoming) : form;
  });
}

function appendUnique<F, T>(
  items: F[],
  incoming: T[],
  toForm: (value: T) => F,
  keyOfForm: (form: F) => string,
  keyOfValue: (value: T) => string,
): F[] {
  const seen = new Set(items.map((form) => foldKey(keyOfForm(form))));
  const result = [...items];
  for (const value of incoming) {
    const key = foldKey(keyOfValue(value));
    if (key !== "" && seen.has(key)) continue;
    seen.add(key);
    result.push(toForm(value));
  }
  return result;
}

export function applyExperiencePatch(
  items: ExperienceForm[],
  patch: ImportPatch,
): ExperienceForm[] {
  return [
    ...fillById(items, patch.experiences.fill, fillExperienceForm),
    ...patch.experiences.add.map(experienceToForm),
  ];
}

export function applyProjectPatch(
  items: ProjectForm[],
  patch: ImportPatch,
): ProjectForm[] {
  return [
    ...fillById(items, patch.projects.fill, fillProjectForm),
    ...patch.projects.add.map(projectToForm),
  ];
}

export function applyEducationPatch(
  items: EducationForm[],
  patch: ImportPatch,
): EducationForm[] {
  return appendUnique(
    items,
    patch.educations,
    educationToForm,
    (form) => `${form.course}|${form.institution}`,
    (value) => `${value.course}|${value.institution}`,
  );
}

export function applyCertificationPatch(
  items: CertificationForm[],
  patch: ImportPatch,
): CertificationForm[] {
  return appendUnique(
    items,
    patch.certifications,
    certificationToForm,
    (form) => form.title,
    (value) => value.title,
  );
}

export function applyLanguagePatch(
  items: LanguageForm[],
  patch: ImportPatch,
): LanguageForm[] {
  return appendUnique(
    items,
    patch.languages,
    languageToForm,
    (form) => form.language,
    (value) => value.language,
  );
}

export function applySkillPatch(
  items: SkillForm[],
  patch: ImportPatch,
): SkillForm[] {
  return appendUnique(
    items,
    patch.skills,
    skillToForm,
    (form) => form.name,
    (value) => value.name,
  );
}
