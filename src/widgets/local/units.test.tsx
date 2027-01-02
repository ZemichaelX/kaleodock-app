import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { CalendarView } from "../../ipc/bindings";
import { figureLook } from "./figure";
import { UnitConverterWidget } from "./UnitConverterWidget";
import { marksOf } from "./calc";
import { UNITS, amount, convert, converterStore, edit, fact, remember, step, swap, unitOf } from "./units";

const en = ["en-GB"];
const gb = marksOf(en);
const fresh = converterStore.fresh();

describe("units", () => {
  it.each([
    ["length", "in", "cm", 12, 30.48],
    ["length", "mi", "km", 5, 8.04672],
    ["weight", "kg", "lb", 70, 154.323583529],
    ["temperature", "f", "c", 70, 21.1111111111],
    ["temperature", "c", "f", -40, -40],
    ["temperature", "c", "k", 0, 273.15],
  ] as const)("%s: %s to %s", (measure, from, to, value, result) => {
    expect(convert(value, unitOf(measure, from), unitOf(measure, to))).toBeCloseTo(result, 8);
  });

  it("goes there and back for every pair", () => {
    for (const units of Object.values(UNITS))
      for (const a of units) for (const b of units) expect(convert(convert(37, a, b), b, a)).toBeCloseTo(37, 6);
  });

  it("writes Figma's footers", () => {
    const inch = unitOf("length", "in");
    const cm = unitOf("length", "cm");
    expect(fact(12, inch, cm, "length", en, false)).toBe("12 inches is 1 foot, or 0.3048 metres");
    expect(fact(12, inch, cm, "length", en, true)).toBe("1 foot, or 0.3048 m");
    expect(fact(0, inch, cm, "length", en, false)).toBe("");
  });

  it("keeps whole numbers whole", () => {
    expect(amount(1_234_567, en)).toBe("1,234,567");
    expect(amount(1 / 3, en)).toBe("0.333333");
  });
});

describe("state", () => {
  it("swaps, steps past the other side's unit, and keeps three recents", () => {
    expect(swap(fresh).set.length).toMatchObject({ from: "cm", to: "in" });
    const near = edit(fresh, { from: "mm", to: "cm" });
    expect(step(near, "from").set.length.from).toBe("m");
    let now = fresh;
    for (const text of ["1", "2", "2", "3", "4", "oops"]) now = remember(edit(now, { text }), gb);
    expect(now.recent.map((one) => one.text)).toEqual(["4", "3", "2"]);
  });

  it("starts fresh from something it can't read", () => {
    expect(converterStore.read({ measure: "volume", set: {} })).toBeNull();
    expect(converterStore.read({ measure: "length", set: { length: { from: "parsec", to: "cm", text: "1" } } })?.set.length).toEqual(fresh.set.length);
  });
});

describe("the widget", () => {
  beforeEach(() => {
    window.localStorage.clear();
  });
  const calendar = { locale: "en-GB", hour12: false } as CalendarView;

  it("converts as it is typed, takes a sum, and keeps it in Recent", () => {
    render(<UnitConverterWidget id={1} size="L" calendar={calendar} takeKeyboard={vi.fn()} />);
    const field = screen.getByRole("textbox");
    fireEvent.change(field, { target: { value: "2*6" } });
    expect(document.body.textContent).toContain("30.48");
    fireEvent.keyDown(field, { key: "Enter" });
    expect(screen.getByRole("button", { name: "12 in is 30.48 cm. Show again" })).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Weight" }));
    expect(screen.getByRole("textbox", { name: "Amount in pounds" })).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "12 in is 30.48 cm. Show again" }));
    expect(screen.getByRole("textbox", { name: "Amount in inches" })).toBeTruthy();
  });

  it("makes a long result smaller before it runs out of its card (KD-682)", () => {
    expect(figureLook("30.48", 100, "l")).toBe("kd-w-display-l");
    expect(figureLook("3,135,800", 100, "l")).toBe("kd-w-display-s");
    expect(figureLook("0.000001234", 100, "l")).toBe("kd-w-title");
    expect(figureLook("-253,999,999,997", 100, "l")).toBe("kd-w-label");
  });

  it("asks for a number when there is none", () => {
    render(<UnitConverterWidget id={1} size="M" calendar={calendar} takeKeyboard={vi.fn()} />);
    fireEvent.change(screen.getByRole("textbox"), { target: { value: "" } });
    expect(document.body.textContent).toContain("Type a number");
  });
});
