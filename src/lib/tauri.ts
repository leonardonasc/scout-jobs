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

export function getHealth(): Promise<HealthResponse> {
  return invoke<HealthResponse>("health");
}
