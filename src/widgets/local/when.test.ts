import { describe, expect, it } from "vitest";
import { letters } from "./figure";
import { halfFirst, timeParts, timeText } from "./when";

const NIGHT = Date.UTC(2026, 8, 23, 20, 48);
const at = (locale: string, hour12 = true) => timeText({ locale, hour12 }, NIGHT, "Europe/Berlin");

describe("a time on a 12 hour clock", () => {
  it("has its half of the day where the language has it", () => {
    expect(at("en-US")).toBe("10:48 PM");
    // KD-175: it read "10:48 下午".
    expect(at("zh-TW")).toBe("下午10:48");
    expect(at("zh-CN")).toBe("下午10:48");
    expect(at("ko-KR")).toBe("오후 10:48");
    expect(at("zh-TW", false)).toBe("22:48");
  });

  it("is kept apart from an English line in Arabic", () => {
    expect(at("ar-EG")).toBe("\u2068١٠:٤٨ م\u2069");
  });

  it("puts the small half on the side it is read from", () => {
    const side = (locale: string) => halfFirst(timeParts({ locale, hour12: true }, NIGHT, "Europe/Berlin"));
    expect([side("en-US"), side("zh-TW"), side("ar-EG")]).toEqual([false, true, true]);
  });
});

it("counts a wide letter as two", () => {
  expect([letters("Friday"), letters("1月1日"), letters("ከሰዓት"), letters("오후")]).toEqual([6, 6, 8, 4]);
});
