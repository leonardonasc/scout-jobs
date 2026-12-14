import { invoke } from "@tauri-apps/api/core";

export type ResumeLink = { label: string; url: string };

export type ResumeExperience = {
  experienceId: number | null;
  role: string;
  company: string;
  location: string | null;
  period: string;
  highlights: string[];
};

export type ResumeProject = {
  projectId: number | null;
  name: string;
  url: string | null;
  description: string;
  stacks: string[];
};

export type ResumeDocument = {
  language: "pt" | "en";
  name: string;
  title: string;
  contact: string[];
  links: ResumeLink[];
  summary: string;
  skills: string[];
  experiences: ResumeExperience[];
  projects: ResumeProject[];
  educations: string[];
  certifications: string[];
  languages: string[];
  fontSize: number;
};

export type ResumeDraft = {
  document: ResumeDocument;
  missingRequirements: string[];
  pageCount: number;
  trimmed: string[];
  pages: string[];
  generator: string;
  aiNotice: string | null;
  /** O currículo saiu em outro idioma para não misturar (sem IA local). */
  languageNotice: string | null;
};

export type ResumePreview = { pageCount: number; pages: string[] };

export type ResumeVersion = {
  id: number;
  versionNo: number;
  generator: string;
  language: string;
  pageCount: number;
  profileRevision: number;
  createdAt: number;
  exports: number;
};

export type SavedResumeVersion = {
  versionNo: number;
  document: ResumeDocument;
  pages: string[];
};

export type ResumeAiStatus = { available: boolean; models: string[] };

export function getResumeAiStatus(): Promise<ResumeAiStatus> {
  return invoke<ResumeAiStatus>("resume_ai_status");
}

export function generateResume(
  jobId: string,
  language: "pt" | "en" | null,
  model: string | null,
): Promise<ResumeDraft> {
  return invoke<ResumeDraft>("generate_resume", {
    request: { jobId, language, model },
  });
}

export function previewResume(
  document: ResumeDocument,
): Promise<ResumePreview> {
  return invoke<ResumePreview>("preview_resume", { document });
}

export function saveResumeVersion(
  jobId: string,
  document: ResumeDocument,
  generator: string,
): Promise<ResumeVersion> {
  return invoke<ResumeVersion>("save_resume_version", {
    jobId,
    document,
    generator,
  });
}

export function listResumeVersions(jobId: string): Promise<ResumeVersion[]> {
  return invoke<ResumeVersion[]>("list_resume_versions", { jobId });
}

export function getResumeVersion(
  jobId: string,
  versionId: number,
): Promise<SavedResumeVersion> {
  return invoke<SavedResumeVersion>("get_resume_version", {
    jobId,
    versionId,
  });
}

export function exportResumePdf(
  jobId: string,
  versionId: number,
): Promise<string | null> {
  return invoke<string | null>("export_resume_pdf", { jobId, versionId });
}

export type ResumeListItem = {
  jobId: string;
  jobTitle: string;
  company: string | null;
  jobStatus: string;
  versions: number;
  latestVersionNo: number;
  latestGenerator: string;
  updatedAt: number;
  exports: number;
};

export function listResumes(): Promise<ResumeListItem[]> {
  return invoke<ResumeListItem[]>("list_resumes");
}

export function cancelAiGeneration(): Promise<boolean> {
  return invoke<boolean>("cancel_ai_generation");
}

/** Erro de geração cancelada pela pessoa (não é falha). */
export function isCancelled(error: unknown): boolean {
  return (
    typeof error === "object" &&
    error !== null &&
    (error as { code?: unknown }).code === "cancelled"
  );
}

export type AtsCheck = { label: string; ok: boolean; detail: string | null };

export type AtsReport = {
  coverage: number | null;
  achievable: number | null;
  present: string[];
  omitted: string[];
  unproven: string[];
  checks: AtsCheck[];
};

export function analyzeResume(
  jobId: string,
  document: ResumeDocument,
): Promise<AtsReport> {
  return invoke<AtsReport>("analyze_resume", { jobId, document });
}

export function exportResumeDocx(
  jobId: string,
  versionId: number,
): Promise<string | null> {
  return invoke<string | null>("export_resume_docx", { jobId, versionId });
}

export type LetterKind = "letter" | "answer";

export type LetterDraft = {
  text: string;
  language: "pt" | "en";
  generator: string;
  aiNotice: string | null;
};

export type SavedLetter = {
  id: number;
  kind: LetterKind;
  question: string | null;
  language: "pt" | "en";
  generator: string;
  content: string;
  createdAt: number;
};

export function generateLetter(request: {
  jobId: string;
  kind: LetterKind;
  question: string | null;
  language: "pt" | "en" | null;
  model: string | null;
}): Promise<LetterDraft> {
  return invoke<LetterDraft>("generate_letter", { request });
}

export function saveLetter(letter: {
  jobId: string;
  kind: LetterKind;
  question: string | null;
  language: "pt" | "en";
  generator: string;
  content: string;
}): Promise<SavedLetter> {
  return invoke<SavedLetter>("save_letter", { letter });
}

export function listLetters(jobId: string): Promise<SavedLetter[]> {
  return invoke<SavedLetter[]>("list_letters", { jobId });
}

export function exportLetterPdf(
  jobId: string,
  letterId: number,
): Promise<string | null> {
  return invoke<string | null>("export_letter_pdf", { jobId, letterId });
}
