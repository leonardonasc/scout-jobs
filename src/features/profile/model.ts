import type {
  CareerDirection,
  Certification,
  Education,
  Experience,
  JobPreferences,
  Language,
  ProfileDocument,
  Project,
  Skill,
  SkillEvidence,
  Visibility,
} from "./api.ts";

export const VISIBILITY_OPTIONS: { value: Visibility; label: string }[] = [
  { value: "visible", label: "Visível · currículo e IA local" },
  { value: "no_ai", label: "Sem IA · só currículo" },
  { value: "private", label: "Privado · só no perfil" },
];

export const PROFILE_SENIORITIES = [
  { value: "internship", label: "Estágio" },
  { value: "trainee", label: "Trainee" },
  { value: "junior", label: "Júnior" },
  { value: "mid", label: "Pleno" },
  { value: "senior", label: "Sênior" },
  { value: "lead", label: "Liderança" },
] as const;

export const WORKPLACE_OPTIONS = [
  { value: "remote", label: "Remoto" },
  { value: "hybrid", label: "Híbrido" },
  { value: "onsite", label: "Presencial" },
] as const;

export const CONTRACT_OPTIONS = [
  { value: "clt", label: "CLT" },
  { value: "pj", label: "PJ" },
  { value: "internship", label: "Estágio" },
  { value: "freelance", label: "Freelance" },
  { value: "temporary", label: "Temporário" },
  { value: "other", label: "Outro" },
] as const;

export const SALARY_PERIOD_OPTIONS = [
  { value: "month", label: "por mês" },
  { value: "year", label: "por ano" },
  { value: "hour", label: "por hora" },
] as const;

export const PROJECT_KIND_OPTIONS = [
  { value: "personal", label: "Pessoal" },
  { value: "academic", label: "Acadêmico" },
  { value: "open_source", label: "Open source" },
  { value: "freelance", label: "Freelance" },
  { value: "other", label: "Outro" },
] as const;

export const EDUCATION_KIND_OPTIONS = [
  { value: "degree", label: "Graduação/pós" },
  { value: "technical", label: "Técnico" },
  { value: "course", label: "Curso livre" },
] as const;

export const EDUCATION_STATUS_OPTIONS = [
  { value: "completed", label: "Concluído" },
  { value: "in_progress", label: "Em andamento" },
  { value: "incomplete", label: "Não concluído" },
] as const;

export const LANGUAGE_LEVEL_OPTIONS = [
  { value: "basic", label: "Básico" },
  { value: "intermediate", label: "Intermediário" },
  { value: "advanced", label: "Avançado" },
  { value: "fluent", label: "Fluente" },
  { value: "native", label: "Nativo" },
] as const;

export const SKILL_LEVEL_OPTIONS = [
  { value: "beginner", label: "Iniciante" },
  { value: "intermediate", label: "Intermediário" },
  { value: "advanced", label: "Avançado" },
  { value: "expert", label: "Especialista" },
] as const;

export const SKILL_CATEGORY_OPTIONS = [
  { value: "language", label: "Linguagem" },
  { value: "framework", label: "Framework/biblioteca" },
  { value: "database", label: "Banco de dados" },
  { value: "cloud", label: "Cloud/infra" },
  { value: "tool", label: "Ferramenta" },
  { value: "practice", label: "Prática/metodologia" },
  { value: "soft", label: "Comportamental" },
  { value: "other", label: "Outra" },
] as const;

// ---------------------------------------------------------------------------
// Texto
// ---------------------------------------------------------------------------

export function splitComma(value: string): string[] {
  return value
    .split(",")
    .map((item) => item.trim())
    .filter(Boolean);
}

export function joinComma(values: string[]): string {
  return values.join(", ");
}

// ---------------------------------------------------------------------------
// Stacks detectadas na descrição
// ---------------------------------------------------------------------------

/** Chave para comparar stacks: "Node.js", "nodejs" e "Node" contam como uma. */
export function stackKey(value: string): string {
  const compact = value
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9+#]/g, "");
  return compact.length > 4 && compact.endsWith("js")
    ? compact.slice(0, -2)
    : compact;
}

/** Detectadas que ainda não estão nas stacks. */
export function missingStacks(
  stacksText: string,
  detected: string[],
): string[] {
  const known = new Set(splitComma(stacksText).map(stackKey));
  return detected.filter((name) => !known.has(stackKey(name)));
}

/**
 * Ao editar a descrição, entram só as tecnologias que passaram a aparecer
 * nela (`detected` menos `previous`) e ainda não estão nas stacks; uma stack
 * removida pela pessoa só volta se ela escrever a tecnologia de novo.
 */
export function addDetectedStacks(
  stacksText: string,
  detected: string[],
  previous: string[],
): { stacksText: string; added: string[] } {
  const before = new Set(previous.map(stackKey));
  const added = missingStacks(
    stacksText,
    detected.filter((name) => !before.has(stackKey(name))),
  );
  if (added.length === 0) return { stacksText, added };
  return {
    stacksText: joinComma([...splitComma(stacksText), ...added]),
    added,
  };
}

/** Conquistas antigas viram linhas da descrição ("• ..."). */
export function mergeAchievements(
  description: string,
  achievements: string[],
): string {
  const bullets = achievements
    .map((item) => item.trim())
    .filter(Boolean)
    .map((item) => `• ${item}`);
  if (bullets.length === 0) return description;
  const text = description.trimEnd();
  return text ? `${text}\n${bullets.join("\n")}` : bullets.join("\n");
}

// ---------------------------------------------------------------------------
// Datas de formação e certificação: AAAA-MM ou só o ano (AAAA-00)
// ---------------------------------------------------------------------------

export const MONTH_NAMES = [
  "janeiro",
  "fevereiro",
  "março",
  "abril",
  "maio",
  "junho",
  "julho",
  "agosto",
  "setembro",
  "outubro",
  "novembro",
  "dezembro",
] as const;

/** "2023-12" → "dezembro de 2023"; "2023-00" → "2023"; inválido → "". */
export function monthYearLabel(value: string | null): string {
  const match = /^(\d{4})-(\d{2})$/.exec(value ?? "");
  if (!match) return "";
  const month = Number(match[2]);
  const name = MONTH_NAMES[month - 1];
  return name ? `${name} de ${match[1]}` : match[1];
}

/** Separa "AAAA-MM" em ano e mês ("" quando só o ano ou vazio). */
export function splitMonthYear(value: string): { year: string; month: string } {
  const match = /^(\d{4})-(\d{2})$/.exec(value);
  if (!match) return { year: "", month: "" };
  return { year: match[1], month: match[2] === "00" ? "" : match[2] };
}

/** Junta ano e mês; sem mês fica "AAAA-00"; sem ano, vazio. */
export function joinMonthYear(year: string, month: string): string {
  if (!/^\d{4}$/.test(year)) return "";
  return `${year}-${/^(0[1-9]|1[0-2])$/.test(month) ? month : "00"}`;
}

export function splitLines(value: string): string[] {
  return value
    .split(/\r?\n/)
    .map((item) => item.trim())
    .filter(Boolean);
}

export function joinLines(values: string[]): string {
  return values.join("\n");
}

export function emptyToNull(value: string): string | null {
  const trimmed = value.trim();
  return trimmed === "" ? null : trimmed;
}

export function nullToEmpty(value: string | null | undefined): string {
  return value ?? "";
}

// ---------------------------------------------------------------------------
// Números
// ---------------------------------------------------------------------------

/**
 * Converte "8000", "8000,50" ou "8.000,50" em centavos.
 * Vazio retorna null; formato inválido retorna undefined.
 */
export function parseMoneyToCents(value: string): number | null | undefined {
  const compact = value.replace(/\s/g, "");
  if (compact === "") return null;
  const normalized = compact.includes(",")
    ? compact.replace(/\./g, "").replace(",", ".")
    : compact;
  if (!/^\d+(\.\d{1,2})?$/.test(normalized)) return undefined;
  const cents = Math.round(Number.parseFloat(normalized) * 100);
  return Number.isSafeInteger(cents) ? cents : undefined;
}

export function formatCents(cents: number | null): string {
  if (cents === null) return "";
  const whole = Math.trunc(cents / 100);
  const fraction = cents % 100;
  return fraction === 0
    ? String(whole)
    : `${whole},${String(fraction).padStart(2, "0")}`;
}

/** Vazio retorna null; inválido retorna undefined. */
export function parseOptionalNumber(value: string): number | null | undefined {
  const compact = value.trim().replace(",", ".");
  if (compact === "") return null;
  const parsed = Number(compact);
  return Number.isFinite(parsed) ? parsed : undefined;
}

// ---------------------------------------------------------------------------
// Listas
// ---------------------------------------------------------------------------

let keySequence = 0;
export function createKey(): string {
  keySequence += 1;
  return `draft-${keySequence}`;
}

export function moveItem<T>(items: T[], index: number, delta: number): T[] {
  const target = index + delta;
  if (index < 0 || index >= items.length) return items;
  if (target < 0 || target >= items.length) return items;
  const next = [...items];
  const [item] = next.splice(index, 1);
  next.splice(target, 0, item);
  return next;
}

export function removeAt<T>(items: T[], index: number): T[] {
  return items.filter((_, position) => position !== index);
}

export function replaceAt<T>(items: T[], index: number, item: T): T[] {
  return items.map((current, position) =>
    position === index ? item : current,
  );
}

export function toggleValue(selected: string[], value: string): string[] {
  return selected.includes(value)
    ? selected.filter((item) => item !== value)
    : [...selected, value];
}

// ---------------------------------------------------------------------------
// Formulários (texto editável) <-> DTO
// ---------------------------------------------------------------------------

export class FormError extends Error {
  constructor(
    message: string,
    readonly field: string,
  ) {
    super(message);
  }
}

export type PreferencesForm = Omit<
  JobPreferences,
  "salaryMin" | "salaryMax" | "regions" | "exclusions"
> & {
  salaryMinText: string;
  salaryMaxText: string;
  regionsText: string;
  exclusionsText: string;
};

export function preferencesToForm(value: JobPreferences): PreferencesForm {
  return {
    workplaces: value.workplaces,
    seniorities: value.seniorities,
    remoteBrazil: value.remoteBrazil,
    contractTypes: value.contractTypes,
    salaryCurrency: value.salaryCurrency ?? "BRL",
    salaryPeriod: value.salaryPeriod ?? "month",
    salaryMinText: formatCents(value.salaryMin),
    salaryMaxText: formatCents(value.salaryMax),
    regionsText: joinComma(value.regions),
    exclusionsText: joinComma(value.exclusions),
  };
}

export function formToPreferences(form: PreferencesForm): JobPreferences {
  const salaryMin = parseMoneyToCents(form.salaryMinText);
  if (salaryMin === undefined)
    throw new FormError("Valor mínimo inválido.", "salaryMin");
  const salaryMax = parseMoneyToCents(form.salaryMaxText);
  if (salaryMax === undefined)
    throw new FormError("Valor máximo inválido.", "salaryMax");
  const hasSalary = salaryMin !== null || salaryMax !== null;
  return {
    workplaces: form.workplaces,
    seniorities: form.seniorities,
    remoteBrazil: form.remoteBrazil,
    contractTypes: form.contractTypes,
    regions: splitComma(form.regionsText),
    exclusions: splitComma(form.exclusionsText),
    salaryMin,
    salaryMax,
    salaryCurrency: hasSalary ? emptyToNull(form.salaryCurrency ?? "") : null,
    salaryPeriod: hasSalary ? form.salaryPeriod : null,
  };
}

type Keyed = { key: string };

export type DirectionForm = Keyed & {
  id: number | null;
  name: string;
  objective: string;
  priority: number;
  rolesText: string;
  focusSkillsText: string;
};

export function directionToForm(value: CareerDirection): DirectionForm {
  return {
    key: createKey(),
    id: value.id,
    name: value.name,
    objective: nullToEmpty(value.objective),
    priority: value.priority,
    rolesText: joinComma(value.roles),
    focusSkillsText: joinComma(value.focusSkills),
  };
}

export function formToDirection(form: DirectionForm): CareerDirection {
  return {
    id: form.id,
    name: form.name,
    objective: emptyToNull(form.objective),
    priority: form.priority,
    roles: splitComma(form.rolesText),
    focusSkills: splitComma(form.focusSkillsText),
  };
}

// ---------------------------------------------------------------------------
// Cargos-alvo: lista única (os antigos direcionamentos viram um só)
// ---------------------------------------------------------------------------

/** Nome do direcionamento único que guarda os cargos-alvo (backend igual). */
export const TARGET_ROLES_NAME = "Cargos-alvo";

export type TargetRolesForm = {
  id: number | null;
  roles: string[];
  /** Guardados como estavam (não aparecem mais na tela). */
  objective: string | null;
  focusSkills: string[];
};

const roleKey = (value: string) =>
  value
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()
    .replace(/\s+/g, " ")
    .trim();

function uniqueBy(values: string[]): string[] {
  const seen = new Set<string>();
  const result: string[] = [];
  for (const value of values) {
    const clean = value.trim().replace(/\s+/g, " ");
    const key = roleKey(clean);
    if (key === "" || seen.has(key)) continue;
    seen.add(key);
    result.push(clean);
  }
  return result;
}

/** União dos cargos (e nomes antigos) de todos os direcionamentos. */
export function targetRolesFromDirections(
  directions: CareerDirection[],
): TargetRolesForm {
  const roles = uniqueBy(
    directions.flatMap((direction) =>
      roleKey(direction.name) === roleKey(TARGET_ROLES_NAME)
        ? direction.roles
        : [...direction.roles, direction.name],
    ),
  );
  const objectives = directions
    .map((direction) => direction.objective?.trim() ?? "")
    .filter(Boolean);
  return {
    id: directions[0]?.id ?? null,
    roles,
    objective: objectives.length > 0 ? objectives.join("\n") : null,
    focusSkills: uniqueBy(directions.flatMap((d) => d.focusSkills)),
  };
}

/** Sem cargos não há direcionamento (o backend exige ao menos um cargo). */
export function targetRolesToDirections(
  form: TargetRolesForm,
): CareerDirection[] {
  if (form.roles.length === 0) return [];
  return [
    {
      id: form.id,
      name: TARGET_ROLES_NAME,
      objective: form.objective,
      priority: 1,
      roles: form.roles,
      focusSkills: form.focusSkills,
    },
  ];
}

/** Acrescenta cargos digitados ("a, b"), sem repetir; diz os repetidos. */
export function addTargetRoles(
  roles: string[],
  text: string,
): { roles: string[]; repeated: string[]; tooLong: boolean } {
  const typed = text
    .split(/[,;]/)
    .map((value) => value.trim().replace(/\s+/g, " "))
    .filter(Boolean);
  if (typed.some((value) => value.length > 120)) {
    return { roles, repeated: [], tooLong: true };
  }
  const known = new Set(roles.map(roleKey));
  const repeated = typed.filter((value) => known.has(roleKey(value)));
  return { roles: uniqueBy([...roles, ...typed]), repeated, tooLong: false };
}

const DEFAULT_ROLE_SUGGESTIONS = [
  "Desenvolvedor Full Stack",
  "Desenvolvedor Frontend",
  "Desenvolvedor Backend",
  "Desenvolvedor Júnior",
  "Engenheiro de Software",
];

/** Sugestões: título do perfil, cargos das experiências e alguns comuns. */
export function roleSuggestions(
  document: Pick<ProfileDocument, "basics" | "experiences">,
  roles: string[],
  max = 8,
): string[] {
  const known = new Set(roles.map(roleKey));
  return uniqueBy([
    document.basics.headline ?? "",
    ...document.experiences.map((item) => item.role),
    ...DEFAULT_ROLE_SUGGESTIONS,
  ])
    .filter((value) => !known.has(roleKey(value)) && value.length <= 120)
    .slice(0, max);
}

export function newDirection(): DirectionForm {
  return directionToForm({
    id: null,
    name: "",
    objective: null,
    priority: 3,
    roles: [],
    focusSkills: [],
  });
}

export type ExperienceForm = Keyed & {
  id: number | null;
  company: string;
  role: string;
  employmentType: string;
  location: string;
  startDate: string;
  endDate: string;
  isCurrent: boolean;
  description: string;
  stacksText: string;
  /** Tecnologias achadas na descrição na última leitura (null: ainda não lida). */
  detectedStacks: string[] | null;
  /** Adicionadas sozinhas nesta edição, para avisar a pessoa. */
  autoStacks: string[];
  visibility: Visibility;
};

export function experienceToForm(value: Experience): ExperienceForm {
  return {
    key: createKey(),
    id: value.id,
    company: value.company,
    role: value.role,
    employmentType: nullToEmpty(value.employmentType),
    location: nullToEmpty(value.location),
    startDate: value.startDate,
    endDate: nullToEmpty(value.endDate),
    isCurrent: value.isCurrent,
    // "Conquistas" saiu da tela: o que vier nela aparece na descrição.
    description: mergeAchievements(
      nullToEmpty(value.description),
      value.achievements,
    ),
    stacksText: joinComma(value.stacks),
    detectedStacks: null,
    autoStacks: [],
    visibility: value.visibility,
  };
}

export function formToExperience(form: ExperienceForm): Experience {
  return {
    id: form.id,
    company: form.company,
    role: form.role,
    employmentType: emptyToNull(form.employmentType),
    location: emptyToNull(form.location),
    startDate: form.startDate,
    endDate: form.isCurrent ? null : emptyToNull(form.endDate),
    isCurrent: form.isCurrent,
    description: emptyToNull(form.description),
    achievements: [],
    stacks: splitComma(form.stacksText),
    visibility: form.visibility,
  };
}

export function newExperience(): ExperienceForm {
  return experienceToForm({
    id: null,
    company: "",
    role: "",
    employmentType: null,
    location: null,
    startDate: "",
    endDate: null,
    isCurrent: false,
    description: null,
    achievements: [],
    stacks: [],
    visibility: "visible",
  });
}

export type ProjectForm = Keyed & {
  id: number | null;
  name: string;
  kind: string;
  description: string;
  featuresText: string;
  repoUrl: string;
  demoUrl: string;
  startDate: string;
  endDate: string;
  stacksText: string;
  visibility: Visibility;
};

export function projectToForm(value: Project): ProjectForm {
  return {
    key: createKey(),
    id: value.id,
    name: value.name,
    kind: value.kind,
    description: nullToEmpty(value.description),
    featuresText: joinLines(value.features),
    repoUrl: nullToEmpty(value.repoUrl),
    demoUrl: nullToEmpty(value.demoUrl),
    startDate: nullToEmpty(value.startDate),
    endDate: nullToEmpty(value.endDate),
    stacksText: joinComma(value.stacks),
    visibility: value.visibility,
  };
}

export function formToProject(form: ProjectForm): Project {
  return {
    id: form.id,
    name: form.name,
    kind: form.kind,
    description: emptyToNull(form.description),
    features: splitLines(form.featuresText),
    repoUrl: emptyToNull(form.repoUrl),
    demoUrl: emptyToNull(form.demoUrl),
    startDate: emptyToNull(form.startDate),
    endDate: emptyToNull(form.endDate),
    stacks: splitComma(form.stacksText),
    visibility: form.visibility,
  };
}

export function newProject(): ProjectForm {
  return projectToForm({
    id: null,
    name: "",
    kind: "personal",
    description: null,
    features: [],
    repoUrl: null,
    demoUrl: null,
    startDate: null,
    endDate: null,
    stacks: [],
    visibility: "visible",
  });
}

export type EducationForm = Keyed & {
  id: number | null;
  kind: string;
  institution: string;
  course: string;
  status: string;
  startDate: string;
  endDate: string;
  workloadHoursText: string;
  visibility: Visibility;
};

export function educationToForm(value: Education): EducationForm {
  return {
    key: createKey(),
    id: value.id,
    kind: value.kind,
    institution: value.institution,
    course: value.course,
    status: value.status,
    startDate: nullToEmpty(value.startDate),
    endDate: nullToEmpty(value.endDate),
    workloadHoursText:
      value.workloadHours === null ? "" : String(value.workloadHours),
    visibility: value.visibility,
  };
}

export function formToEducation(form: EducationForm, index: number): Education {
  const hours = parseOptionalNumber(form.workloadHoursText);
  if (hours === undefined || (hours !== null && !Number.isInteger(hours))) {
    throw new FormError(
      "Use um número inteiro de horas.",
      `educations[${index}].workloadHours`,
    );
  }
  return {
    id: form.id,
    kind: form.kind,
    institution: form.institution,
    course: form.course,
    status: form.status,
    startDate: emptyToNull(form.startDate),
    endDate: emptyToNull(form.endDate),
    workloadHours: hours,
    visibility: form.visibility,
  };
}

export function newEducation(): EducationForm {
  return educationToForm({
    id: null,
    kind: "degree",
    institution: "",
    course: "",
    status: "completed",
    startDate: null,
    endDate: null,
    workloadHours: null,
    visibility: "visible",
  });
}

export type CertificationForm = Keyed & {
  id: number | null;
  title: string;
  issuer: string;
  issuedAt: string;
  expiresAt: string;
  credentialUrl: string;
  visibility: Visibility;
};

export function certificationToForm(value: Certification): CertificationForm {
  return {
    key: createKey(),
    id: value.id,
    title: value.title,
    issuer: nullToEmpty(value.issuer),
    issuedAt: nullToEmpty(value.issuedAt),
    expiresAt: nullToEmpty(value.expiresAt),
    credentialUrl: nullToEmpty(value.credentialUrl),
    visibility: value.visibility,
  };
}

export function formToCertification(form: CertificationForm): Certification {
  return {
    id: form.id,
    title: form.title,
    issuer: emptyToNull(form.issuer),
    issuedAt: emptyToNull(form.issuedAt),
    expiresAt: emptyToNull(form.expiresAt),
    credentialUrl: emptyToNull(form.credentialUrl),
    visibility: form.visibility,
  };
}

export function newCertification(): CertificationForm {
  return certificationToForm({
    id: null,
    title: "",
    issuer: null,
    issuedAt: null,
    expiresAt: null,
    credentialUrl: null,
    visibility: "visible",
  });
}

export type LanguageForm = Keyed & Language;

export function languageToForm(value: Language): LanguageForm {
  return { key: createKey(), ...value };
}

export function formToLanguage(form: LanguageForm): Language {
  return {
    id: form.id,
    language: form.language,
    level: form.level,
    visibility: form.visibility,
  };
}

export function newLanguage(): LanguageForm {
  return languageToForm({
    id: null,
    language: "",
    level: "intermediate",
    visibility: "visible",
  });
}

/** "" = texto livre, "experience:ID" ou "project:ID". */
export type EvidenceForm = Keyed & { link: string; description: string };

export function evidenceToForm(value: SkillEvidence): EvidenceForm {
  const link =
    value.experienceId !== null
      ? `experience:${value.experienceId}`
      : value.projectId !== null
        ? `project:${value.projectId}`
        : "";
  return {
    key: createKey(),
    link,
    description: nullToEmpty(value.description),
  };
}

export function formToEvidence(form: EvidenceForm): SkillEvidence {
  const [kind, raw] = form.link.split(":");
  const id = raw === undefined ? null : Number(raw);
  return {
    experienceId: kind === "experience" ? id : null,
    projectId: kind === "project" ? id : null,
    description: emptyToNull(form.description),
  };
}

export type SkillForm = Keyed & {
  id: number | null;
  name: string;
  category: string;
  level: string;
  yearsText: string;
  context: string;
  visibility: Visibility;
  evidence: EvidenceForm[];
};

export function skillToForm(value: Skill): SkillForm {
  return {
    key: createKey(),
    id: value.id,
    name: value.name,
    category: nullToEmpty(value.category),
    level: nullToEmpty(value.level),
    yearsText:
      value.yearsExperience === null
        ? ""
        : String(value.yearsExperience).replace(".", ","),
    context: nullToEmpty(value.context),
    visibility: value.visibility,
    evidence: value.evidence.map(evidenceToForm),
  };
}

export function formToSkill(form: SkillForm, index: number): Skill {
  const years = parseOptionalNumber(form.yearsText);
  if (years === undefined) {
    throw new FormError(
      "Anos de experiência inválidos.",
      `skills[${index}].yearsExperience`,
    );
  }
  return {
    id: form.id,
    name: form.name,
    category: emptyToNull(form.category),
    level: emptyToNull(form.level),
    yearsExperience: years,
    context: emptyToNull(form.context),
    visibility: form.visibility,
    evidence: form.evidence.map(formToEvidence),
  };
}

export function newSkill(): SkillForm {
  return skillToForm({
    id: null,
    name: "",
    category: null,
    level: null,
    yearsExperience: null,
    context: null,
    visibility: "visible",
    evidence: [],
  });
}

export function newEvidence(): EvidenceForm {
  return { key: createKey(), link: "", description: "" };
}

/** Compara formulários ignorando chaves de renderização. */
/** Campos só de tela: não contam como alteração a salvar. */
const UI_ONLY_FIELDS = new Set(["key", "detectedStacks", "autoStacks"]);

export function sameDraft(left: unknown, right: unknown): boolean {
  const skip = (name: string, value: unknown) =>
    UI_ONLY_FIELDS.has(name) ? undefined : value;
  return JSON.stringify(left, skip) === JSON.stringify(right, skip);
}

// ---------------------------------------------------------------------------
// Erros
// ---------------------------------------------------------------------------

const FIELD_LABELS: Record<string, string> = {
  fullName: "Nome",
  headline: "Título profissional",
  summary: "Resumo",
  email: "E-mail",
  phone: "Telefone",
  city: "Cidade",
  region: "UF/região",
  countryCode: "País",
  linkedin: "LinkedIn",
  github: "GitHub",
  portfolio: "Portfólio",
  website: "Site",
  freeContext: "Contexto livre",
  company: "Empresa",
  role: "Cargo",
  startDate: "Início",
  endDate: "Fim",
  issuedAt: "Emissão",
  expiresAt: "Validade",
  name: "Nome",
  roles: "Cargos-alvo",
  focusSkills: "Competências em foco",
  priority: "Prioridade",
  institution: "Instituição",
  course: "Curso",
  workloadHours: "Carga horária",
  title: "Título",
  credentialUrl: "URL da credencial",
  repoUrl: "Repositório",
  demoUrl: "Demo",
  language: "Idioma",
  level: "Nível",
  yearsExperience: "Anos de experiência",
  evidence: "Evidência",
  experienceId: "Experiência vinculada",
  projectId: "Projeto vinculado",
  salaryMin: "Salário mínimo",
  salaryMax: "Salário máximo",
  salaryCurrency: "Moeda",
  salaryPeriod: "Período",
  stacks: "Stacks",
  achievements: "Conquistas",
  features: "Funcionalidades",
  id: "Item",
};

/** "experiences[1].endDate" -> "Item 2 · Fim". */
export function describeField(field: string | undefined): string | null {
  if (!field) return null;
  const parts: string[] = [];
  for (const segment of field.split(".")) {
    const match = /^([A-Za-z]+)(?:\[(\d+)\])?$/.exec(segment);
    if (!match) continue;
    const [, name, index] = match;
    if (index !== undefined) {
      parts.push(
        name === "evidence"
          ? `Evidência ${Number(index) + 1}`
          : `Item ${Number(index) + 1}`,
      );
    } else if (FIELD_LABELS[name]) {
      parts.push(FIELD_LABELS[name]);
    }
  }
  return parts.length > 0 ? parts.join(" · ") : null;
}

/**
 * Rascunho depois de um salvamento. Se nada mudou desde o envio, vale o que o
 * banco devolveu. Se a pessoa continuou editando enquanto a gravação
 * acontecia, as edições ficam e cada item enviado recebe o id criado no banco
 * (assim o próximo salvamento atualiza em vez de duplicar).
 */
export function rebaseDraft<T>(current: T, sent: T, saved: T): T {
  if (sameDraft(current, sent)) return saved;
  if (!Array.isArray(current) || !Array.isArray(sent) || !Array.isArray(saved))
    return current;
  const sentIndex = new Map<string, number>();
  sent.forEach((item: Keyed, index) => {
    sentIndex.set(item.key, index);
  });
  return current.map((item: Keyed & { id?: number | null }) => {
    const index = sentIndex.get(item.key);
    if (index === undefined) return item;
    const stored = saved[index] as (Keyed & { id?: number | null }) | undefined;
    if (stored === undefined) return item;
    if (sameDraft(item, sent[index])) return stored;
    return "id" in item ? { ...item, id: stored.id ?? null } : item;
  }) as T;
}

/** Endereço curto para o cartão de projeto ("github.com/pessoa/repo"). */
export function shortUrl(value: string): string {
  const trimmed = value.trim();
  if (trimmed === "") return "";
  try {
    const url = new URL(trimmed);
    const path = url.pathname.replace(/\/+$/, "");
    return `${url.host.replace(/^www\./, "")}${path}`;
  } catch {
    return trimmed;
  }
}

/** Primeiras stacks do cartão e quantas ficaram de fora. */
export function cardStacks(
  stacksText: string,
  max = 4,
): { shown: string[]; more: number } {
  const all = splitComma(stacksText);
  return { shown: all.slice(0, max), more: Math.max(0, all.length - max) };
}
