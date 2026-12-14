import { describe, expect, test } from "bun:test";
import { EMPTY_MANUAL_JOB, mergeReading, orNull } from "./manualImportApi.ts";

describe("manual job import", () => {
  test("page reading fills only empty fields and keeps the link", () => {
    const mine = { ...EMPTY_MANUAL_JOB, title: "Meu título", company: null };
    const read = {
      ...EMPTY_MANUAL_JOB,
      title: "Título da página",
      company: "Acme",
      description: "texto",
      url: "https://acme.com/vaga",
    };
    expect(mergeReading(mine, read)).toEqual({
      ...EMPTY_MANUAL_JOB,
      title: "Meu título",
      company: "Acme",
      description: "texto",
      url: "https://acme.com/vaga",
    });
  });

  test("blank text becomes null", () => {
    expect(orNull("  ")).toBeNull();
    expect(orNull("Acme")).toBe("Acme");
  });
});
