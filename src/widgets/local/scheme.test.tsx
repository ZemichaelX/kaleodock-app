// KD-609: the sign in a date or a time field, and the calendar that it opens,
// are Chromium's own, and it draws them for the `color-scheme` it finds. The
// desk's is the window's; a widget in the other tone says its own. A field
// takes the one of the widget it is in: once it had one of its own, light on
// every widget that was as dark as its desk, and the sign was black on it.
import { readFileSync } from "node:fs";
import { render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { Field } from "./parts";

type Tone = "light" | "dark";

/** Every rule of `file` that says a `color-scheme`, and nothing else of it. */
function schemes(file: string): string {
  const css = readFileSync(file, "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
  return [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)]
    .flatMap(([, where = "", says = ""]) => {
      const scheme = /(?:^|[;\s])color-scheme:\s*([^;]+)/.exec(says)?.[1];
      return scheme ? [`${where.trim()} { --scheme: ${scheme.trim()}; }`] : [];
    })
    .join("\n");
}

/** What Chromium would draw `field` in, on a desk of `desk`: the nearest
 * `color-scheme` said for it or for what it is in. */
function drawnIn(field: Element, desk: Tone): string {
  for (let at: Element | null = field; at; at = at.parentElement) {
    const said = getComputedStyle(at).getPropertyValue("--scheme").trim();
    if (said) return said === "light dark" ? desk : said;
  }
  return "nothing said";
}

describe("a date or a time field", () => {
  const style = document.createElement("style");
  beforeEach(() => {
    // In the order in which the page loads them (main.tsx).
    style.textContent = ["src/styles/base.css", "src/styles/glass.css", "src/widgets/local/local.css"].map(schemes).join("\n");
    document.head.append(style);
  });
  afterEach(() => {
    style.remove();
  });

  for (const type of ["date", "time"] as const) {
    it.each<[Tone, Tone | undefined, Tone]>([
      ["light", undefined, "light"],
      ["light", "dark", "dark"],
      ["dark", undefined, "dark"],
      ["dark", "light", "light"],
    ])(`of type ${type}, desk %s and the widget's own tone %s: drawn for %s`, (desk, own, is) => {
      render(
        <section className="kd-widget" data-tone={own}>
          <Field type={type} label="When" value="" onChange={() => undefined} />
        </section>,
      );
      expect(drawnIn(screen.getByLabelText("When"), desk)).toBe(is);
    });
  }
});
