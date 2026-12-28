import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const read = (file: string) => readFileSync(file, "utf8").replace(/\/\*[\s\S]*?\*\//g, "");

/** The weight the sheet's own rule for `selector` gives. */
function weight(css: string, selector: string): number | undefined {
  const rule = css.split("}").find((each) => each.split("{")[0]?.trim() === selector);
  const found = /font-weight:\s*(\d+)/.exec(rule ?? "")?.[1];
  return found === undefined ? undefined : Number(found);
}

// In the full ink the days of the month before and after have this month's
// colour (KD-510): the weight alone tells them apart, so it hangs on no ink.
describe("the days of another month", () => {
  it.each([
    ["Month", "src/widgets/local/local.css", ".kl-month > .kl-month-day"],
    ["Date", "src/widgets/widgets.css", ".kd-date-cell"],
  ])("are lighter in weight than this month's in %s, whatever the ink", (_, file, day) => {
    const css = read(file);
    expect(weight(css, day)).toBe(700);
    expect(weight(css, `${day}[data-outside]`)).toBe(500);
  });
});
