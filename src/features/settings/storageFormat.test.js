import { describe, expect, test } from "bun:test";
import { formatBytes, usedPercent } from "./storageFormat";

describe("storage format", () => {
  test("decimal units with comma", () => {
    expect(formatBytes(0)).toBe("0 B");
    expect(formatBytes(999)).toBe("999 B");
    expect(formatBytes(1_500)).toBe("1,5 KB");
    expect(formatBytes(668_000)).toBe("668 KB");
    expect(formatBytes(5_000_000_000)).toBe("5,0 GB");
  });

  test("percent is clamped", () => {
    expect(usedPercent(2_500_000_000, 5_000_000_000)).toBe(50);
    expect(usedPercent(9, 0)).toBe(0);
    expect(usedPercent(10, 5)).toBe(100);
  });
});
