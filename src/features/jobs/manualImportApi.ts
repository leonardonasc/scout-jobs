import { invoke } from "@tauri-apps/api/core";

export type ManualJob = {
  title: string;
  company: string | null;
  description: string;
  location: string | null;
  workplace: "remote" | "hybrid" | "onsite" | null;
  seniority: string | null;
  employmentType: string | null;
  url: string | null;
  publishedAt: number | null;
};

export type ManualPreview = {
  job: ManualJob;
  skills: { name: string; required: boolean }[];
  minYears: number | null;
  languages: string[];
  duplicateOf: string | null;
};

export type UrlReading = {
  job: ManualJob;
  found: boolean;
  notice: string | null;
};

export const EMPTY_MANUAL_JOB: ManualJob = {
  title: "",
  company: null,
  description: "",
  location: null,
  workplace: null,
  seniority: null,
  employmentType: null,
  url: null,
  publishedAt: null,
};

/** Campos lidos da página preenchem só o que a pessoa ainda não escreveu. */
export function mergeReading(current: ManualJob, read: ManualJob): ManualJob {
  const pick = <T>(mine: T, theirs: T): T =>
    mine === null || mine === "" ? theirs : mine;
  return {
    title: pick(current.title, read.title),
    company: pick(current.company, read.company),
    description: pick(current.description, read.description),
    location: pick(current.location, read.location),
    workplace: pick(current.workplace, read.workplace),
    seniority: pick(current.seniority, read.seniority),
    employmentType: pick(current.employmentType, read.employmentType),
    url: read.url ?? current.url,
    publishedAt: pick(current.publishedAt, read.publishedAt),
  };
}

/** Texto vazio vira null, como o backend espera. */
export function orNull(value: string): string | null {
  const trimmed = value.trim();
  return trimmed ? value : null;
}

export function previewManualJob(job: ManualJob): Promise<ManualPreview> {
  return invoke<ManualPreview>("preview_manual_job", { job });
}

export function readManualJobUrl(url: string): Promise<UrlReading> {
  return invoke<UrlReading>("read_manual_job_url", { url });
}

export function saveManualJob(job: ManualJob): Promise<string> {
  return invoke<string>("save_manual_job", { job });
}
