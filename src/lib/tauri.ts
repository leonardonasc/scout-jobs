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

export function getHealth(): Promise<HealthResponse> {
  return invoke<HealthResponse>("health");
}
