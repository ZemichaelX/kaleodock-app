import { readFileSync } from "node:fs";
import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { CalendarView } from "../ipc/bindings";
import { clockFormatter } from "../tray/clock";
import { DateWidget } from "./DateWidget";
import { dayMonth } from "./local/when";

const now = new Date(2026, 8, 23, 12, 38);

/** The locale as the core gives it (kaleo-core tray.rs `page_locale`). */
const inRegion = (region: string): CalendarView => ({ locale: `${region}-u-ca-gregory`, hour12: false, firstDay: 0, firstWeek: 2 });

describe("a region with its own calendar", () => {
  it("has the month and year that our days belong to", () => {
    // By their names alone they would say Mehr 1405, and the year 2569.
    const { container, rerender } = render(<DateWidget size="L" calendar={inRegion("fa-IR")} day={{ year: 2026, month: 8, date: 23 }} />);
    expect(container.textContent).toContain("سپتامبر");
    expect(container.textContent).not.toContain("مهر");
    rerender(<DateWidget size="L" calendar={inRegion("th-TH")} day={{ year: 2026, month: 8, date: 23 }} />);
    expect(container.textContent).toContain("กันยายน");
    expect(container.textContent).not.toContain("2569");
  });

  it("has them in the dock's clock and the lists too", () => {
    const { locale } = inRegion("fa-IR");
    const said = clockFormatter({ locale, hour12: false, seconds: false })(now);
    expect(JSON.stringify(said)).toContain("سپتامبر");
    expect(dayMonth(locale, now.getTime())).toContain("سپتامبر");
  });

  it("still counts in its own digits and words", () => {
    expect(dayMonth(inRegion("fa-IR").locale, now.getTime())).toMatch(/۲۳/);
    expect(dayMonth(inRegion("de-DE").locale, now.getTime())).toMatch(/23\. Sept/);
  });
});

describe("a name in Arabic or Hebrew in an English app", () => {
  // Only a browser lays text out, so these hold the rules themselves.
  const css = (file: string) => readFileSync(file, "utf8").replace(/\s+/g, " ");

  it("loses its end when it is too long, and stays at its side", () => {
    const base = css("src/styles/base.css");
    const runs = /:where\(([^)]+)\) \{ unicode-bidi: plaintext; \}/.exec(base)?.[1] ?? "";
    const side = /:where\(([^)]+)\) \{ text-align: -webkit-match-parent; \}/.exec(base)?.[1] ?? "";
    // Chromium drops the name without its prefix, and with it the whole rule.
    for (const list of [runs, side]) expect(list.split(", ")).toEqual(expect.arrayContaining(["span", "p", "div", "li", "label"]));
    expect(runs.split(", ")).toEqual(expect.arrayContaining(["input", "textarea"]));
  });

  it("leaves a path cut at its start, where the design cuts it", () => {
    const rules = [...css("src/widgets/local/local.css").matchAll(/([^{}]+)\{([^{}]*direction: rtl;[^{}]*)\}/g)];
    expect(rules).toHaveLength(1);
    for (const rule of rules) expect(rule[2]).toContain("unicode-bidi: isolate;");
  });
});
