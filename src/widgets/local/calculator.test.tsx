import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { CalendarView } from "../../ipc/bindings";
import { CalculatorWidget } from "./CalculatorWidget";
import { evaluate, marksOf, pretty, show } from "./calc";
import { EMPTY, keyFor, pressSum, resultOf } from "./calculator";
import type { Sum } from "./calculator";
import { fitted } from "./figure";

const en = ["en-GB"];
const gb = marksOf(en);
const de = marksOf(["de-DE"]);
const press = (keys: string[], from: Sum = EMPTY) => keys.reduce((sum, key) => pressSum(sum, key, gb, en), from);

describe("sums", () => {
  it.each([
    ["1,240 × 15%", 186],
    ["200 + 10%", 220],
    ["200 − 10%", 180],
    ["2 + 3 × 4", 14],
    ["(2 + 3) × 4", 20],
    ["-3 + 5", 2],
    ["0.1 + 0.2", 0.3],
    ["10 ÷ 4", 2.5],
    ["1,000,000", 1_000_000],
  ])("%s", (text, value) => {
    expect(evaluate(text, gb)).toBe(value);
  });

  it.each(["", "2 +", "5 ÷ 0", "(1", "1)", "abc", "2 3", "1..2", "alert(1)", "(".repeat(60)])("no result for %s", (text) => {
    expect(evaluate(text, gb)).toBeNull();
  });

  it("reads and writes the regional marks", () => {
    expect(evaluate("1.240,5 × 2", de)).toBe(2481);
    expect(show(1240.5, ["de-DE"])).toBe("1.240,5");
    expect(pretty("1240*15%", gb, en)).toBe("1,240 × 15%");
  });
});

describe("keys", () => {
  it("goes on from the result after a sign, and starts again after a digit", () => {
    const sum = press(["8", "6", "+", "4", "="]);
    expect(resultOf(sum, gb)).toBe(90);
    const on = press(["×", "2"], sum);
    expect(on).toEqual({ text: "90×2", done: false, before: "86 + 4 = 90" });
    expect(press(["7"], sum).text).toBe("7");
  });

  it("shows what a half-typed sum comes to so far", () => {
    expect(resultOf(press(["1", "2", "+"]), gb)).toBe(12);
    expect(resultOf(press(["( )", "1", "2", "+", "3"]), gb)).toBe(15);
  });

  it("clears the sum first, then the one before", () => {
    const sum = press(["1", "+", "1", "=", "5"]);
    expect(sum.before).not.toBe("");
    const once = press(["C"], sum);
    expect(once.text).toBe("");
    expect(once.before).not.toBe("");
    expect(press(["C"], once)).toEqual(EMPTY);
  });

  it("takes the keyboard's own signs", () => {
    expect(["*", "/", "-", "Enter", ",", "Backspace", "a"].map((key) => keyFor(key, gb))).toEqual(["×", "÷", "−", "=", ".", "Del", null]);
  });
});

describe("the widget", () => {
  beforeEach(() => {
    window.localStorage.clear();
  });
  const calendar = { locale: "en-GB", hour12: false } as CalendarView;

  it("adds up what is typed, copies it and says so", async () => {
    const copyText = vi.fn(() => Promise.resolve());
    const takeKeyboard = vi.fn();
    render(<CalculatorWidget id={1} size="S" calendar={calendar} takeKeyboard={takeKeyboard} copyText={copyText} />);
    const group = screen.getByRole("group");
    fireEvent.focus(group);
    expect(takeKeyboard).toHaveBeenCalled();
    for (const key of ["1", "2", "4", "0", "*", "1", "5", "%", "Enter"]) fireEvent.keyDown(group, { key });
    expect(group.textContent).toContain("1,240 × 15%");
    expect(group.textContent).toContain("186");
    await act(async () => {
      fireEvent.click(screen.getByRole("button"));
      await Promise.resolve();
    });
    expect(copyText).toHaveBeenCalledWith("186");
    expect(group.textContent).toContain("Copied");
  });

  it("has a plus key at M and L", () => {
    for (const size of ["M", "L"] as const) {
      const view = render(<CalculatorWidget id={2} size={size} calendar={calendar} takeKeyboard={vi.fn()} copyText={vi.fn()} />);
      fireEvent.click(screen.getByRole("button", { name: "Plus" }));
      view.unmount();
    }
  });

  it("says so when there is no result", () => {
    render(<CalculatorWidget id={1} size="L" calendar={calendar} takeKeyboard={vi.fn()} copyText={vi.fn()} sum={{ text: "5÷0", done: true, before: "" }} />);
    expect(screen.getByRole("group").textContent).toContain("No result");
  });

  it("drops to a smaller style rather than clip", () => {
    expect(fitted("186", 130, "xl")).toBe("xl");
    expect(fitted("1,240,000", 130, "xl")).toBe("m");
    expect(fitted("999,999,999,999,999,999", 112, "xl")).toBeNull();
  });
});
