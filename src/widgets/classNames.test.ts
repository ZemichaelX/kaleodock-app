import { readFileSync, readdirSync } from "node:fs";
import { describe, expect, it } from "vitest";

const HERE = "src/widgets";
/**
 * The rules of one class stand together. Farther apart than this many
 * lines, or in two sheets, two widgets have picked the same name, and the
 * later one restyles the earlier one.
 */
const NEAR = 100;

/** Every class with a rule of its own (alone, or in a list), and the lines where such rules start. */
function classes(css: string): Map<string, number[]> {
  // Comments go, their lines stay.
  const text = css.replace(/\/\*[\s\S]*?\*\//gu, (comment) => comment.replace(/[^\n]/gu, " "));
  const found = new Map<string, number[]>();
  let depth = 0;
  let from = 0;
  for (let at = 0; at < text.length; at += 1) {
    if (text[at] === "{") {
      if (depth === 0) {
        const line = text.slice(0, at).split("\n").length;
        for (const selector of text.slice(from, at).split(",")) {
          const name = selector.trim();
          if (/^\.[\w-]+$/u.test(name)) found.set(name, [...(found.get(name) ?? []), line]);
        }
      }
      depth += 1;
    } else if (text[at] === "}") {
      depth -= 1;
      from = at + 1;
    }
  }
  return found;
}

/** The names two widgets share, with where. */
function shared(sheets: readonly (readonly [file: string, css: string])[]): string[] {
  const seen = new Map<string, { file: string; line: number }>();
  const twice: string[] = [];
  for (const [file, css] of sheets) {
    for (const [name, lines] of classes(css)) {
      for (const line of lines) {
        const before = seen.get(name);
        if (before && (before.file !== file || line - before.line > NEAR)) {
          twice.push(`${name}: ${before.file}:${String(before.line)} and ${file}:${String(line)}`);
        }
        seen.set(name, { file, line });
      }
    }
  }
  return twice;
}

describe("the widgets' class names", () => {
  it("are found when two widgets share one", () => {
    const far = "\n".repeat(NEAR + 1);
    expect(shared([["a.css", `.a { top: 0 }${far}.b,\n.a { top: 1px }`]])).toEqual(["a.css:1 and a.css:103"].map((at) => `.a: ${at}`));
    expect(shared([["a.css", ".a { top: 0 }"], ["b.css", ".a { top: 1px }"]])).toEqual([".a: a.css:1 and b.css:1"]);
  });

  it("are left alone near each other, inside another selector and in a media query", () => {
    const far = "\n".repeat(NEAR + 1);
    const css = `.a,\n.b { top: 0 }\n/* { .a } */\n.a { left: 0 }${far}.c > .a { top: 0 }\n@media (width > 1px) {\n.a { top: 0 }\n}`;
    expect(shared([["a.css", css]])).toEqual([]);
  });

  it("belong to one widget each", () => {
    const files = readdirSync(HERE, { recursive: true, encoding: "utf8" })
      .filter((file) => file.endsWith(".css"))
      .map((file) => file.replaceAll("\\", "/"))
      .sort();
    expect(files).toContain("widgets.css");
    expect(shared(files.map((file) => [file, readFileSync(`${HERE}/${file}`, "utf8")]))).toEqual([]);
  });
});
