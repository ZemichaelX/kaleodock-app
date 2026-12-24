import { describe, expect, it } from "vitest";
import { lengthText } from "./length";

describe("a length of time in words (KD-255)", () => {
  it("is minutes under an hour", () => {
    expect(lengthText(20)).toBe("20 min");
    expect(lengthText(1)).toBe("1 min");
    expect(lengthText(59)).toBe("59 min");
    expect(lengthText(0)).toBe("0 min");
  });

  it("is hours and minutes from an hour", () => {
    expect(lengthText(60)).toBe("1h");
    expect(lengthText(74)).toBe("1h 14m");
    expect(lengthText(100)).toBe("1h 40m");
    expect(lengthText(120)).toBe("2h");
    expect(lengthText(340)).toBe("5h 40m");
  });

  it("takes whole minutes, and nothing below zero", () => {
    expect(lengthText(59.6)).toBe("1h");
    expect(lengthText(19.4)).toBe("19 min");
    expect(lengthText(-5)).toBe("0 min");
    expect(lengthText(Number.NaN)).toBe("0 min");
  });
});
