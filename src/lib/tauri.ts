import { invoke } from "@tauri-apps/api/core";

export type HealthResponse = {
  status: "ok";
  appVersion: string;
  database: "ready";
  schemaVersion: number;
  dataDirectory: string;
  databaseFile: string;
};

export type IpcError = { code: string; message: string; retryable: boolean };

export type JobSource = {
  publicId: string;
  name: string;
  url: string;
  adapter: string;
  status: string;
  enabled: boolean;
  lastAttemptAt: number | null;
  lastSuccessAt: number | null;
  consecutiveFailures: number;
};

export type SourceFilters = {
  desiredRoles: string[];
  seniorities: string[];
  region: string;
  remoteBrazil: boolean;
};

export type JobListItem = {
  publicId: string;
  title: string;
  company: string | null;
  description: string | null;
  location: string | null;
  seniority: string | null;
  workplace: string | null;
  employmentType: string | null;
  countryCode: string | null;
  firstSeenAt: number;
  publishedAt: number | null;
  sourceNames: string;
  sourceUrls: string;
  matchScore: number | null;
  matchCoverage: number | null;
  matchClassification: string | null;
  matchIncomplete: boolean;
  matchEligibility: "eligible" | "ineligible" | "unknown" | null;
  matchBestDirection: string | null;
  /** Motivos da análise incompleta (vazios em resultados antigos). */
  matchMissingInJob: string[];
  matchMissingInProfile: string[];
  matchEvaluatedCriteria: number | null;
  matchTotalCriteria: number | null;
  /** Cargo-alvo que mais combina com o título (nulo em resultados antigos). */
  matchBestRole: string | null;
};

export type MatchCriterion = {
  key: string;
  label: string;
  weight: number;
  score: number | null;
  detail: string;
};

export type MatchRequirement = {
  kind: string;
  name: string;
  tier: "required" | "desired";
  status: "met" | "partial" | "missing";
  evidence: string | null;
};

/** Explicação completa do matching determinístico de uma vaga. */
export type MatchDetail = {
  score: number | null;
  coverage: number;
  classification: string | null;
  eligibility: "eligible" | "ineligible" | "unknown";
  eligibilityReasons: string[];
  incomplete: boolean;
  incompleteReasons: string[];
  missingInJob?: string[];
  missingInProfile?: string[];
  evaluatedCriteria?: number;
  totalCriteria?: number;
  criteria: MatchCriterion[];
  requirements: MatchRequirement[];
  directions: { name: string; score: number | null; focusHits: string[] }[];
  bestDirection: string | null;
  /** Cargo-alvo que mais combina com o título (ausente em resultados antigos). */
  bestRole?: string | null;
  algorithmVersion: number;
  dictionaryVersion: number;
};

export type ValidationPreview = {
  runId: string;
  complete: boolean;
  receivedCount: number;
  matchingCount: number;
  sampleTitles: string[];
  warning: string | null;
};

export type CollectionSummary = {
  runId: string;
  state: string;
  complete: boolean;
  counts: {
    inserted: number;
    updated: number;
    ignored: number;
    locationWarnings: number;
  };
};

export type ScanHistoryItem = {
  runId: string;
  sourceName: string;
  state: string;
  startedAt: number;
  finishedAt: number | null;
  complete: boolean;
  pagesScanned: number;
  countsJson: string;
  errorCode: string | null;
  errorMessage: string | null;
  /** manual, startup (ao abrir) ou scheduled (a cada hora). */
  trigger: string;
};

export type JobDetail = Omit<
  JobListItem,
  | "sourceNames"
  | "sourceUrls"
  | "matchScore"
  | "matchCoverage"
  | "matchClassification"
  | "matchIncomplete"
  | "matchEligibility"
  | "matchBestDirection"
> & {
  countryCode: string | null;
  lastSeenAt: number;
  sources: {
    sourceName: string;
    url: string;
    firstSeenAt: number;
    lastSeenAt: number;
  }[];
};

export function isIpcError(error: unknown): error is IpcError {
  if (typeof error !== "object" || error === null) return false;
  const candidate = error as Partial<IpcError>;
  return (
    typeof candidate.code === "string" &&
    typeof candidate.message === "string" &&
    typeof candidate.retryable === "boolean"
  );
}

export function getIpcErrorMessage(error: unknown): string {
  if (isIpcError(error)) return error.message;
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  if (typeof error === "object" && error !== null && "message" in error) {
    const message = (error as { message?: unknown }).message;
    if (typeof message === "string") return message;
  }
  return "O processo Rust ainda não está conectado.";
}

export type UpdateInfo = {
  version: string;
  currentVersion: string;
  notes: string | null;
  date: string | null;
};

export type UpdateSettings = {
  checkOnStart: boolean;
  lastCheckMs: number | null;
  currentVersion: string;
  available: UpdateInfo | null;
};

export type UpdateProgress = {
  stage: "backup" | "download" | "install";
  downloaded: number;
  total: number | null;
};

export function getUpdateSettings(): Promise<UpdateSettings> {
  return invoke<UpdateSettings>("get_update_settings");
}

export function setUpdateCheckOnStart(enabled: boolean): Promise<boolean> {
  return invoke<boolean>("set_update_check_on_start", { enabled });
}

/** Consulta o GitHub Releases do Scout; null quando já está na última. */
export function checkForUpdates(): Promise<UpdateInfo | null> {
  return invoke<UpdateInfo | null>("check_for_updates");
}

/** Backup, download conferido pela assinatura e instalação (fecha o app). */
export function installUpdate(): Promise<void> {
  return invoke<void>("install_update");
}

export function getHealth(): Promise<HealthResponse> {
  return invoke<HealthResponse>("health");
}

export function listSources(): Promise<JobSource[]> {
  return invoke<JobSource[]>("list_sources");
}

export function addJobSource(
  name: string,
  adapter: string,
  boardUrl: string,
  desiredRoles: string[],
  seniorities: string[],
  region: string,
  remoteBrazil: boolean,
): Promise<JobSource> {
  return invoke<JobSource>("add_job_source", {
    name,
    adapter,
    boardUrl,
    desiredRoles,
    seniorities,
    region,
    remoteBrazil,
  });
}

export function listJobs(
  query: string,
  offset: number,
  seniorities: string[],
  workplace: string,
  location: string,
  minScore: number,
  sort: "score_desc" | "score_asc" | "recent" | "company" = "score_desc",
): Promise<JobListItem[]> {
  return invoke<JobListItem[]>("list_jobs", {
    query,
    offset,
    seniorities,
    workplace: workplace || null,
    location,
    minScore,
    sort,
  });
}

export type HiddenJobs = {
  hidden: number;
  incomplete: number;
  outsideBrazil: number;
};

/** "Somente Brasil (estrito)": ligado por padrão. */
export function getBrazilOnly(): Promise<boolean> {
  return invoke<boolean>("get_brazil_only");
}

export function setBrazilOnly(enabled: boolean): Promise<boolean> {
  return invoke<boolean>("set_brazil_only", { enabled });
}

/** Vagas que só o corte de compatibilidade está escondendo. */
export function countHiddenJobs(
  query: string,
  seniorities: string[],
  workplace: string,
  location: string,
  minScore: number,
): Promise<HiddenJobs> {
  return invoke<HiddenJobs>("count_hidden_jobs", {
    query,
    seniorities,
    workplace: workplace || null,
    location,
    minScore,
  });
}

export function getJobMatch(publicId: string): Promise<MatchDetail | null> {
  return invoke<MatchDetail | null>("get_job_match", { publicId });
}

export function saveSourceFilters(
  publicId: string,
  desiredRoles: string[],
  seniorities: string[],
  region: string,
  remoteBrazil: boolean,
): Promise<void> {
  return invoke("save_source_filters", {
    publicId,
    desiredRoles,
    seniorities,
    region,
    remoteBrazil,
  });
}

export function getSourceFilters(publicId: string): Promise<SourceFilters> {
  return invoke<SourceFilters>("get_source_filters", { publicId });
}

export function deactivateSource(publicId: string): Promise<void> {
  return invoke("deactivate_source", { publicId });
}

export function validateSource(
  publicId: string,
  confirmAccess: boolean,
): Promise<ValidationPreview> {
  return invoke<ValidationPreview>("validate_source", {
    publicId,
    confirmAccess,
  });
}

export function activateSource(publicId: string): Promise<void> {
  return invoke("activate_source", { publicId });
}

export function collectSource(publicId: string): Promise<CollectionSummary> {
  return invoke<CollectionSummary>("collect_source", { publicId });
}

export function listScanHistory(limit = 20): Promise<ScanHistoryItem[]> {
  return invoke<ScanHistoryItem[]>("list_scan_history", { limit });
}

export function getJob(publicId: string): Promise<JobDetail> {
  return invoke<JobDetail>("get_job", { publicId });
}

export function openJobUrl(publicId: string): Promise<void> {
  return invoke("open_job_url", { publicId });
}

export type DataCounts = {
  profileName: string | null;
  experiences: number;
  projects: number;
  educations: number;
  certifications: number;
  languages: number;
  skills: number;
  directions: number;
  sources: number;
  jobs: number;
  scanRuns: number;
  applications: number;
};

export type ExportSummary = {
  fileName: string;
  bytes: number;
  counts: DataCounts;
};

export type ImportSummary = {
  token: string;
  fileName: string;
  createdAt: number;
  appVersion: string;
  schemaVersion: number;
  migrated: boolean;
  incoming: DataCounts;
  current: DataCounts;
};

export type RestoreResult = { counts: DataCounts; safetyBackup: string };

/** Abre o diálogo nativo de salvar; `null` quando o usuário cancela. */
export function exportData() {
  return invoke<ExportSummary | null>("export_data");
}

/** Abre o diálogo nativo, valida o arquivo e devolve o resumo; não altera dados. */
export function inspectDataImport() {
  return invoke<ImportSummary | null>("inspect_data_import");
}

export function confirmDataImport(token: string) {
  return invoke<RestoreResult>("confirm_data_import", { token });
}

export type BackupFile = {
  name: string;
  origin: "auto" | "manual" | "update";
  createdAt: number;
  bytes: number;
};

export type BackupStatus = {
  autoEnabled: boolean;
  lastAutoAt: number | null;
  lastError: string | null;
  backups: BackupFile[];
  keep: number;
};

export function getBackupStatus() {
  return invoke<BackupStatus>("get_backup_status");
}

export function setAutoBackup(enabled: boolean) {
  return invoke<boolean>("set_auto_backup", { enabled });
}

export function createBackupNow() {
  return invoke<BackupFile>("create_backup_now");
}

/** Prepara a restauração de um backup da pasta (confirmar com o token). */
export function inspectLocalBackup(name: string) {
  return invoke<ImportSummary>("inspect_local_backup", { name });
}

export type RecoveryOption = {
  kind: "backup" | "snapshot";
  name: string;
  createdAt: number;
  bytes: number;
};

export type RecoveryStatus = {
  active: boolean;
  reason: string | null;
  options: RecoveryOption[];
};

/** Fora do app Tauri (ou com o banco normal), `active` é falso. */
export async function getRecoveryStatus(): Promise<RecoveryStatus> {
  try {
    return await invoke<RecoveryStatus>("get_recovery_status");
  } catch {
    return { active: false, reason: null, options: [] };
  }
}

export function restoreInRecovery(name: string) {
  return invoke<void>("restore_in_recovery", { name });
}

export function openDataFolder() {
  return invoke<void>("open_data_folder");
}

export function cancelDataImport(token: string) {
  return invoke<void>("cancel_data_import", { token });
}

/** Apaga o perfil inteiro após snapshot de segurança; vagas e fontes ficam. */
export function clearProfile() {
  return invoke<RestoreResult>("clear_profile");
}

export type RadarItem = {
  name: string;
  jobs: number;
  requiredJobs: number;
  desiredJobs: number;
  share: number;
};

/** Radar de estudos calculado sobre as vagas coletadas neste computador. */
export type StudyRadar = {
  sampleSize: number;
  jobsWithSkills: number;
  smallSample: boolean;
  gaps: RadarItem[];
  strengths: RadarItem[];
};

export function getStudyRadar(
  days: number,
  seniorities: string[],
  workplace: string,
  role: string,
): Promise<StudyRadar> {
  return invoke<StudyRadar>("study_radar", {
    days: days || null,
    seniorities,
    workplace: workplace || null,
    role,
  });
}

export type SchedulerStatus = {
  pausedUntil: number | null;
  pausedIndefinitely: boolean;
  runningSource: string | null;
  lastCycleAt: number | null;
  nextCheckAt: number | null;
  offline: boolean;
  activeSources: number;
  /** Rodada em curso: fontes já tentadas e total previsto. */
  cycleDone: number;
  cycleTotal: number;
  /** Vagas novas na última rodada concluída. */
  lastCycleNew: number;
  quotaFull: boolean;
};

export function getSchedulerStatus(): Promise<SchedulerStatus> {
  return invoke<SchedulerStatus>("get_scheduler_status");
}

/** Sem `minutes`, pausa até retomar. */
export function pauseCollections(minutes?: number): Promise<SchedulerStatus> {
  return invoke<SchedulerStatus>("pause_collections", {
    minutes: minutes ?? null,
  });
}

export function resumeCollections(): Promise<SchedulerStatus> {
  return invoke<SchedulerStatus>("resume_collections");
}

export function collectAllNow(): Promise<void> {
  return invoke<void>("collect_all_now");
}

export function getAutostart(): Promise<boolean> {
  return invoke<boolean>("get_autostart");
}

export function setAutostart(enabled: boolean): Promise<boolean> {
  return invoke<boolean>("set_autostart", { enabled });
}

export function getNotificationsEnabled(): Promise<boolean> {
  return invoke<boolean>("get_notifications_enabled");
}

export function setNotifications(enabled: boolean): Promise<boolean> {
  return invoke<boolean>("set_notifications", { enabled });
}

export type StorageUsage = {
  total: number;
  limit: number;
  areas: Array<{ key: string; label: string; bytes: number }>;
};

export function getStorageUsage(): Promise<StorageUsage> {
  return invoke<StorageUsage>("get_storage_usage");
}

export type CatalogEntry = {
  key: string;
  name: string;
  kind: "api" | "company";
  url: string;
  description: string;
  terms: string | null;
  intervalSeconds: number;
  brazilCoverage: "brazil" | "mixed" | "global";
  adapter: string;
  optIn: boolean;
  registered: boolean;
  active: boolean;
};

export type SourceCatalog = {
  version: number;
  checkedAt: string;
  roles: string[];
  searchTerms: string[];
  skills: string[];
  entries: CatalogEntry[];
};

export function getSourceCatalog(): Promise<SourceCatalog> {
  return invoke<SourceCatalog>("get_source_catalog");
}

export function activateCatalogSources(
  keys: string[],
): Promise<{ activated: number; created: number }> {
  return invoke("activate_catalog_sources", { keys });
}
