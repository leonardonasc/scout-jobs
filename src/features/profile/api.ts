import { invoke } from "@tauri-apps/api/core";
import { toBundle } from "./saveModel.ts";

export type Visibility = "visible" | "no_ai" | "private";
export type Seniority =
  | "internship"
  | "trainee"
  | "junior"
  | "mid"
  | "senior"
  | "lead";

export type ProfileLinks = {
  linkedin: string | null;
  github: string | null;
  portfolio: string | null;
  website: string | null;
};

export type PersonalVisibility = {
  contact: Visibility;
  location: Visibility;
  links: Visibility;
  summary: Visibility;
  freeContext: Visibility;
};

export type ProfileBasics = {
  fullName: string;
  headline: string | null;
  summary: string | null;
  email: string | null;
  phone: string | null;
  city: string | null;
  region: string | null;
  countryCode: string | null;
  links: ProfileLinks;
  seniority: Seniority | null;
  freeContext: string | null;
  visibility: PersonalVisibility;
};

export type JobPreferences = {
  workplaces: string[];
  seniorities: string[];
  regions: string[];
  remoteBrazil: boolean;
  contractTypes: string[];
  /** Unidades mínimas (centavos). */
  salaryMin: number | null;
  salaryMax: number | null;
  salaryCurrency: string | null;
  salaryPeriod: string | null;
  exclusions: string[];
};

export type CareerDirection = {
  id: number | null;
  name: string;
  objective: string | null;
  priority: number;
  roles: string[];
  focusSkills: string[];
};

export type Experience = {
  id: number | null;
  company: string;
  role: string;
  employmentType: string | null;
  location: string | null;
  startDate: string;
  endDate: string | null;
  isCurrent: boolean;
  description: string | null;
  achievements: string[];
  stacks: string[];
  visibility: Visibility;
};

export type Project = {
  id: number | null;
  name: string;
  kind: string;
  description: string | null;
  features: string[];
  repoUrl: string | null;
  demoUrl: string | null;
  startDate: string | null;
  endDate: string | null;
  stacks: string[];
  visibility: Visibility;
};

export type Education = {
  id: number | null;
  kind: string;
  institution: string;
  course: string;
  status: string;
  startDate: string | null;
  endDate: string | null;
  workloadHours: number | null;
  visibility: Visibility;
};

export type Certification = {
  id: number | null;
  title: string;
  issuer: string | null;
  issuedAt: string | null;
  expiresAt: string | null;
  credentialUrl: string | null;
  visibility: Visibility;
};

export type Language = {
  id: number | null;
  language: string;
  level: string;
  visibility: Visibility;
};

export type SkillEvidence = {
  experienceId: number | null;
  projectId: number | null;
  description: string | null;
};

export type Skill = {
  id: number | null;
  name: string;
  category: string | null;
  level: string | null;
  yearsExperience: number | null;
  context: string | null;
  visibility: Visibility;
  evidence: SkillEvidence[];
};

export type ProfileDocument = {
  revision: number;
  updatedAt: number | null;
  basics: ProfileBasics;
  preferences: JobPreferences;
  directions: CareerDirection[];
  experiences: Experience[];
  projects: Project[];
  educations: Education[];
  certifications: Certification[];
  languages: Language[];
  skills: Skill[];
};

export type ProfileSection =
  | { kind: "directions"; items: CareerDirection[] }
  | { kind: "experiences"; items: Experience[] }
  | { kind: "projects"; items: Project[] }
  | { kind: "educations"; items: Education[] }
  | { kind: "certifications"; items: Certification[] }
  | { kind: "languages"; items: Language[] }
  | { kind: "skills"; items: Skill[] };

export type ProfileWrite =
  | { kind: "basics"; basics: ProfileBasics }
  | { kind: "preferences"; preferences: JobPreferences }
  | { kind: "section"; section: ProfileSection };

export const PROFILE_CHANGED_EVENT = "profile:changed";

export function getProfile(): Promise<ProfileDocument> {
  return invoke<ProfileDocument>("get_profile");
}

export function saveProfile(
  expectedRevision: number,
  write: ProfileWrite,
): Promise<ProfileDocument> {
  switch (write.kind) {
    case "basics":
      return invoke<ProfileDocument>("save_profile_basics", {
        expectedRevision,
        basics: write.basics,
      });
    case "preferences":
      return invoke<ProfileDocument>("save_job_preferences", {
        expectedRevision,
        preferences: write.preferences,
      });
    case "section":
      return invoke<ProfileDocument>("save_profile_section", {
        expectedRevision,
        section: write.section,
      });
  }
}

/** Grava de uma vez todas as alterações da tela (uma transação, uma revisão). */
export function saveProfileBundle(
  expectedRevision: number,
  writes: readonly ProfileWrite[],
): Promise<ProfileDocument> {
  return invoke<ProfileDocument>("save_profile_bundle", {
    expectedRevision,
    bundle: toBundle(writes),
  });
}

export type BasicsProposal = {
  fullName: string | null;
  headline: string | null;
  summary: string | null;
  email: string | null;
  phone: string | null;
  city: string | null;
  region: string | null;
  linkedin: string | null;
  github: string | null;
  portfolio: string | null;
  website: string | null;
};

export type ImportProposal = {
  source: "resume" | "github";
  basics: BasicsProposal;
  experiences: Experience[];
  projects: Project[];
  educations: Education[];
  certifications: Certification[];
  languages: Language[];
  skills: string[];
  warnings: string[];
  textPreview: string | null;
};

export const MAX_RESUME_BYTES = 5 * 1024 * 1024;

export function resumeKindOf(file: File): "pdf" | "docx" | null {
  const name = file.name.toLowerCase();
  if (name.endsWith(".pdf")) return "pdf";
  if (name.endsWith(".docx")) return "docx";
  return null;
}

/** Envia os bytes como corpo binário do IPC; o Rust valida tipo e limites. */
export async function parseResumeImport(file: File): Promise<ImportProposal> {
  const kind = resumeKindOf(file);
  if (kind === null) {
    throw {
      code: "invalid_input",
      message: "Escolha um arquivo .pdf ou .docx.",
      retryable: false,
    };
  }
  if (file.size === 0 || file.size > MAX_RESUME_BYTES) {
    throw {
      code: "invalid_input",
      message: "Envie um arquivo de até 5 MB.",
      retryable: false,
    };
  }
  const bytes = new Uint8Array(await file.arrayBuffer());
  return invoke<ImportProposal>("parse_resume_import", bytes, {
    headers: { "x-resume-kind": kind },
  });
}

export function fetchGithubImport(login: string): Promise<ImportProposal> {
  return invoke<ImportProposal>("fetch_github_import", { login });
}

/** Tecnologias do dicionário do matching citadas num texto (só leitura). */
export function detectStacks(text: string): Promise<string[]> {
  return invoke<string[]>("detect_stacks", { text });
}
