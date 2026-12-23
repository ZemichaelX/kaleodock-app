import { readFileSync } from "node:fs";
import { cleanup, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import type { CalendarView, WidgetKind, WidgetSize } from "../ipc/bindings";
import { PREVIEW_ID, sampleCore } from "../library/sample";
import { Widget } from "./Desktop";

/** The kinds whose title is a `kd-mem-title`. */
const KINDS: WidgetKind[] = [
  "memory",
  "cpu",
  "battery",
  "keepAwake",
  "stopwatch",
  "recycleBin",
  "focus",
];
const SIZES: WidgetSize[] = ["S", "M", "L"];
const calendar: CalendarView = { locale: "en-GB", firstDay: 0, firstWeek: 2, hour12: false };

let sheet: HTMLStyleElement;

beforeEach(() => {
  sheet = document.createElement("style");
  sheet.textContent = readFileSync("src/widgets/widgets.css", "utf8");
  document.head.append(sheet);
});

afterEach(() => {
  cleanup();
  sheet.remove();
});

describe("a widget's title", () => {
  it.each(KINDS.flatMap((kind) => SIZES.map((size) => [kind, size] as const)))(
    "of %s %s grows along its row and never down a column",
    async (kind, size) => {
      const { container } = render(
        <Widget item={{ id: PREVIEW_ID, kind, size, x: 0, y: 0 }} calendar={calendar} core={sampleCore} />,
      );
      await expect.poll(() => container.querySelectorAll(".kd-mem-title").length).toBeGreaterThan(0);
      for (const title of container.querySelectorAll(".kd-mem-title")) {
        const parent = title.parentElement;
        if (!parent) throw new Error("a title by itself");
        const { display, flexDirection } = getComputedStyle(parent);
        expect(display).toBe("flex");
        const down = flexDirection === "column";
        expect(getComputedStyle(title).flexGrow).toBe(down ? "0" : "1");
      }
    },
  );
});
