// The time fields of Settings: written and read by the PC's clock.
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { clockWords, readTime } from "./time";
import { TimeRow } from "./TimeRow";

const at = (hours: number, minutes = 0) => hours * 60 + minutes;

describe("a time that is typed", () => {
  it.each([
    ["22:30", at(22, 30)],
    ["2230", at(22, 30)],
    ["22.30", at(22, 30)],
    ["22h30", at(22, 30)],
    ["730", at(7, 30)],
    ["7", at(7)],
    [" 7:05 ", at(7, 5)],
    ["10 pm", at(22)],
    ["10:00 PM", at(22)],
    ["12 am", 0],
    ["12 p.m.", at(12)],
    ["0:00", 0],
  ])("%s on a 24 hour clock", (typed, time) => {
    expect(readTime(typed, at(22), false)).toBe(time);
  });

  it.each(["", "noon", "24:00", "7:60", "7:5", "13 pm", "0 am", "-7", "1 2 3"])("%s is none", (typed) => {
    expect(readTime(typed, at(22), false)).toBeNull();
    expect(readTime(typed, at(22), true)).toBeNull();
  });

  it("stays in its half of the day on a 12 hour clock, unless it says which", () => {
    expect(readTime("9:30", at(22), true)).toBe(at(21, 30));
    expect(readTime("9:30", at(7), true)).toBe(at(9, 30));
    expect(readTime("9:30 am", at(22), true)).toBe(at(9, 30));
    expect(readTime("21:30", at(7), true)).toBe(at(21, 30));
    expect(readTime("오후 9:30", at(22), true)).toBe(at(21, 30));
  });

  it("reads back what it writes", () => {
    for (let minutes = 0; minutes < 1440; minutes++)
      for (const hour12 of [true, false]) expect(readTime(clockWords(minutes, hour12), 0, hour12)).toBe(minutes);
  });
});

describe("the row with two times", () => {
  it.each([
    [false, "22:00", "07:00"],
    [true, "10:00 PM", "7:00 AM"],
  ])("writes them as the PC's clock does (12 hours: %s)", (hour12, from, to) => {
    const onChange = vi.fn();
    render(
      <TimeRow
        text={() => ""}
        labels={["From", "To"]}
        from={at(22)}
        to={at(7)}
        clock={{ words: (minutes) => clockWords(minutes, hour12), hour12 }}
        onChange={onChange}
      />,
    );
    const field = screen.getByLabelText<HTMLInputElement>("From");
    // Windows' own field picks 12 or 24 hours by the page's language.
    expect([field.type, field.value, screen.getByLabelText<HTMLInputElement>("To").value]).toEqual(["text", from, to]);
    fireEvent.keyDown(field, { key: "ArrowUp" });
    fireEvent.keyDown(field, { key: "ArrowUp" });
    fireEvent.keyDown(field, { key: "ArrowDown" });
    expect(field.value).toBe(clockWords(at(22, 15), hour12));
    expect(onChange).not.toHaveBeenCalled();
    fireEvent.blur(field);
    expect(onChange.mock.calls).toEqual([[at(22, 15), at(7)]]);
  });
});
