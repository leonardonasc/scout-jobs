import { describe, expect, test } from "bun:test";
import {
  fromLines,
  fromList,
  generatorLabel,
  svgSource,
  toLines,
} from "./model.ts";

describe("resume editor model", () => {
  test("lines round-trip and drop blanks", () => {
    expect(fromLines(" a \n\n b\r\n")).toEqual(["a", "b"]);
    expect(fromLines(toLines(["x", "y"]))).toEqual(["x", "y"]);
  });

  test("list splits on comma or line and dedupes ignoring case", () => {
    expect(fromList("React, node.js\nReact\n , Node.js")).toEqual([
      "React",
      "node.js",
    ]);
  });

  test("svg becomes an inert data url", () => {
    const src = svgSource("<svg><text>#ação</text></svg>");
    expect(src.startsWith("data:image/svg+xml;charset=utf-8,")).toBe(true);
    expect(src).not.toContain("<");
    expect(src).not.toContain("#");
  });

  test("generator label", () => {
    expect(generatorLabel("ats-classic")).toBe("Modelo sem IA");
    expect(generatorLabel("ollama:llama3.2:3b")).toBe("IA local (llama3.2:3b)");
  });
});
