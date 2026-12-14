import { describe, expect, test } from "bun:test";
import { lastCheckText, progressText } from "./updateModel.ts";

describe("atualizações", () => {
  test("progresso por etapa", () => {
    expect(progressText(null)).toBeNull();
    expect(
      progressText({ stage: "backup", downloaded: 0, total: null }),
    ).toContain("backup");
    expect(
      progressText({
        stage: "download",
        downloaded: 9 * 1024 * 1024,
        total: 18 * 1024 * 1024,
      }),
    ).toBe("Baixando: 9,0 de 18,0 MB (50%)");
    expect(
      progressText({ stage: "download", downloaded: 1024 * 1024, total: null }),
    ).toBe("Baixando: 1,0 MB");
    expect(
      progressText({ stage: "install", downloaded: 1, total: 1 }),
    ).toContain("fechar e abrir");
  });

  test("última verificação", () => {
    const now = 1_000_000_000;
    expect(lastCheckText(null, now)).toBe("Ainda não verificado.");
    expect(lastCheckText(now - 10_000, now)).toBe("Verificado agora.");
    expect(lastCheckText(now - 5 * 60_000, now)).toBe("Verificado há 5 min.");
    expect(lastCheckText(now - 3 * 3_600_000, now)).toBe("Verificado há 3 h.");
    expect(lastCheckText(now - 48 * 3_600_000, now)).toBe(
      "Verificado há 2 dias.",
    );
  });
});
