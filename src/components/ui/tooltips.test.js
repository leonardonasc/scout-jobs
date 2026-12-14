import { describe, expect, test } from "bun:test";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { placeTooltip, tooltipText } from "./tooltipPosition.ts";

const viewport = { width: 1000, height: 700 };
const size = { width: 120, height: 30 };

describe("posição da dica", () => {
  test("embaixo e centralizada quando cabe", () => {
    const anchor = { top: 100, left: 400, width: 28, height: 28 };
    expect(placeTooltip(anchor, size, viewport)).toEqual({
      top: 134,
      left: 354,
      placement: "bottom",
    });
  });

  test("vira para cima perto do rodapé", () => {
    const anchor = { top: 680, left: 400, width: 28, height: 18 };
    const result = placeTooltip(anchor, size, viewport);
    expect(result.placement).toBe("top");
    expect(result.top).toBe(680 - 6 - 30);
  });

  test("não sai pelas bordas laterais", () => {
    expect(
      placeTooltip({ top: 10, left: 0, width: 20, height: 20 }, size, viewport)
        .left,
    ).toBe(8);
    expect(
      placeTooltip(
        { top: 10, left: 990, width: 10, height: 20 },
        size,
        viewport,
      ).left,
    ).toBe(1000 - 120 - 8);
  });

  test("sem espaço em cima nem embaixo, fica dentro da janela", () => {
    const tall = { width: 120, height: 400 };
    const result = placeTooltip(
      { top: 300, left: 400, width: 20, height: 20 },
      tall,
      viewport,
    );
    expect(result.top).toBeGreaterThanOrEqual(8);
    expect(result.top + 400).toBeLessThanOrEqual(700 - 8);
  });
});

describe("texto da dica", () => {
  const base = { dataTooltip: null, ariaLabel: null, title: null };

  test("só ícone usa aria-label, depois title", () => {
    expect(
      tooltipText({ ...base, ariaLabel: "Abrir vaga", visibleText: " " }),
    ).toBe("Abrir vaga");
    expect(tooltipText({ ...base, title: "Lista", visibleText: "" })).toBe(
      "Lista",
    );
  });

  test("botão com texto visível não ganha dica", () => {
    expect(
      tooltipText({ ...base, ariaLabel: "Fechar", visibleText: "Fechar" }),
    ).toBeNull();
    expect(tooltipText({ ...base, visibleText: "" })).toBeNull();
  });

  test("data-tooltip sempre vale", () => {
    expect(
      tooltipText({ ...base, dataTooltip: "Ordenar", visibleText: "Texto" }),
    ).toBe("Ordenar");
  });
});

function sourceFiles(dir) {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return sourceFiles(path);
    return path.endsWith(".tsx") ? [path] : [];
  });
}

describe("botões só com ícone", () => {
  // <button ...><Icon /></button> (também Button, Link e a), sem texto.
  const iconOnly =
    /<(button|Button|Link|a)\b((?:[^<>]|=>|\{[^{}]*(?:\{[^{}]*\}[^{}]*)*\})*?)>\s*((?:<[A-Z][A-Za-z0-9]*\b[^<>]*\/>\s*)+)<\/\1>/g;

  test("todos têm aria-label (o nome que aparece na dica)", () => {
    const root = join(import.meta.dir, "..", "..");
    const missing = [];
    let found = 0;
    for (const file of sourceFiles(root)) {
      const text = readFileSync(file, "utf8");
      for (const match of text.matchAll(iconOnly)) {
        found += 1;
        if (!/aria-label=/.test(match[2])) {
          const line = text.slice(0, match.index).split("\n").length;
          missing.push(`${file}:${line}`);
        }
      }
    }
    expect(found).toBeGreaterThan(10);
    expect(missing).toEqual([]);
  });

  test("a dica é renderizada num portal no body", () => {
    const text = readFileSync(
      join(import.meta.dir, "IconTooltips.tsx"),
      "utf8",
    );
    expect(text).toContain("createPortal(");
    expect(text).toContain("document.body");
    const incomplete = readFileSync(
      join(
        import.meta.dir,
        "..",
        "..",
        "features",
        "jobs",
        "IncompleteHint.tsx",
      ),
      "utf8",
    );
    expect(incomplete).toContain("<Popover.Portal>");
  });
});
