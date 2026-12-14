import { invoke } from "@tauri-apps/api/core";

export type TerminalKind = "hired" | "rejected" | "withdrawn";

export type Stage = {
  id: number;
  name: string;
  sortOrder: number;
  terminalKind: TerminalKind | null;
  marksApplied: boolean;
  active: boolean;
  inUse: number;
};

export type StageInput = {
  id: number | null;
  name: string;
  terminalKind: TerminalKind | null;
  marksApplied: boolean;
  active: boolean;
};

export type ApplicationSummary = {
  publicId: string;
  jobPublicId: string | null;
  stageId: number;
  title: string;
  company: string | null;
  url: string | null;
  source: string | null;
  appliedAt: number | null;
  archivedAt: number | null;
  closureReason: string | null;
  resumeVersionNo: number | null;
  matchScore: number | null;
  nextEventAt: number | null;
  createdAt: number;
  updatedAt: number;
};

export type HistoryItem = {
  id: number;
  eventType: string;
  oldValue: string | null;
  newValue: string | null;
  occurredAt: number;
};

export type Note = { id: number; text: string; createdAt: number };

export type Contact = {
  id: number;
  name: string;
  role: string | null;
  email: string | null;
  phone: string | null;
  link: string | null;
};

export type DocumentOption = { id: number; label: string; createdAt: number };

export type ApplicationDetail = {
  summary: ApplicationSummary;
  resumeVersionId: number | null;
  coverLetterId: number | null;
  history: HistoryItem[];
  notes: Note[];
  contacts: Contact[];
  resumeVersions: DocumentOption[];
  coverLetters: DocumentOption[];
};

export type NewApplication = {
  jobId: string | null;
  title: string | null;
  company: string | null;
  url: string | null;
  stageId: number | null;
};

export type DetailsInput = {
  title: string;
  company: string | null;
  url: string | null;
  appliedAt: number | null;
  resumeVersionId: number | null;
  coverLetterId: number | null;
};

export type Bucket = { key: string; applied: number; responded: number };

export type Stats = {
  total: number;
  active: number;
  archived: number;
  applied: number;
  responded: number;
  byStage: [number, number][];
  bySource: Bucket[];
  byMonth: Bucket[];
  byResume: Bucket[];
  byRole: Bucket[];
};

export type EventKind = "interview" | "test" | "deadline" | "other";

export type CalendarEvent = {
  publicId: string;
  applicationId: string | null;
  applicationTitle: string | null;
  company: string | null;
  kind: EventKind;
  title: string;
  startsAt: number;
  endsAt: number | null;
  location: string | null;
  description: string | null;
  uid: string;
  cancelledAt: number | null;
};

export type EventInput = {
  publicId: string | null;
  applicationId: string | null;
  kind: EventKind;
  title: string;
  startsAt: number;
  endsAt: number | null;
  location: string | null;
  description: string | null;
};

export type Reminder = {
  publicId: string;
  applicationId: string | null;
  title: string;
  dueAt: number;
  state: "pending" | "done" | "dismissed";
  origin: "manual" | "suggested";
  deliveredAt: number | null;
};

export const listStages = () => invoke<Stage[]>("list_application_stages");
export const saveStages = (stages: StageInput[]) =>
  invoke<Stage[]>("save_application_stages", { stages });
export const listApplications = (includeArchived: boolean) =>
  invoke<ApplicationSummary[]>("list_applications", { includeArchived });
export const getApplication = (applicationId: string) =>
  invoke<ApplicationDetail>("get_application", { applicationId });
export const createApplication = (input: NewApplication) =>
  invoke<string>("create_application", { input });
export const moveApplication = (applicationId: string, stageId: number) =>
  invoke<void>("move_application", { applicationId, stageId });
export const updateApplication = (
  applicationId: string,
  details: DetailsInput,
) => invoke<void>("update_application", { applicationId, details });
export const addNote = (applicationId: string, text: string) =>
  invoke<void>("add_application_note", { applicationId, text });
export const addContact = (applicationId: string, contact: Contact) =>
  invoke<void>("add_application_contact", { applicationId, contact });
export const archiveApplication = (
  applicationId: string,
  archived: boolean,
  reason: string | null,
) => invoke<void>("archive_application", { applicationId, archived, reason });
export const applicationStats = () => invoke<Stats>("application_stats");
export const listEvents = (applicationId: string | null) =>
  invoke<CalendarEvent[]>("list_calendar_events", { applicationId });
export const saveEvent = (event: EventInput) =>
  invoke<string>("save_calendar_event", { event });
export const cancelEvent = (eventId: string) =>
  invoke<void>("cancel_calendar_event", { eventId });
export const listReminders = (
  applicationId: string | null,
  includeClosed: boolean,
) => invoke<Reminder[]>("list_reminders", { applicationId, includeClosed });
export const addReminder = (
  applicationId: string | null,
  title: string,
  dueAt: number,
) => invoke<void>("add_reminder", { applicationId, title, dueAt });
export const setReminderState = (
  reminderId: string,
  reminderState: Reminder["state"],
) => invoke<void>("set_reminder_state", { reminderId, reminderState });
export const exportIcs = (eventId: string | null) =>
  invoke<{ fileName: string; events: number } | null>("export_calendar_ics", {
    eventId,
  });

/** Candidatura já registrada para a vaga: id dela, se o erro disser. */
export function existingApplication(error: unknown): string | null {
  if (typeof error !== "object" || error === null) return null;
  const { code, existing } = error as { code?: unknown; existing?: unknown };
  return code === "already_exists" && typeof existing === "string"
    ? existing
    : null;
}
