import { describe, expect, it } from "vitest";
import { clockFormatter, shortTimeFormatter, untilNextTick } from "./clock";

const at = new Date(2026, 11, 5, 21, 27, 8, 250);

describe("clockFormatter", () => {
  it("reads like Figma's tile in a 24-hour format", () => {
    const format = clockFormatter({ locale: "en-GB", hour12: false, seconds: false });
    expect(format(at)).toMatchObject({ time: "21:27", day: "Sat 5 Dec", weekday: "Sat", date: "5 Dec" });
  });

  it("orders the date line as the region does", () => {
    const format = clockFormatter({ locale: "en-US", hour12: true, seconds: false });
    expect(format(at)).toMatchObject({ weekday: "Sat", date: "Dec 5" });
  });

  it("gives the next event's time without seconds", () => {
    expect(shortTimeFormatter({ locale: "en-GB", hour12: false, seconds: true })(at)).toBe("21:27");
    expect(shortTimeFormatter({ locale: "en-US", hour12: true, seconds: true })(at)).toMatch(/^9:27\sPM$/);
  });

  it("adds the seconds when they are on", () => {
    const format = clockFormatter({ locale: "en-GB", hour12: false, seconds: true });
    expect(format(at).time).toBe("21:27:08");
  });

  it("cuts the seconds out so a narrow tile can put them on their own line", () => {
    const gb = clockFormatter({ locale: "en-GB", hour12: false, seconds: true })(at);
    expect([gb.head, gb.seconds, gb.tail]).toEqual(["21:27", ":08", ""]);
    const us = clockFormatter({ locale: "en-US", hour12: true, seconds: true })(at);
    expect(us.head).toBe("9:27");
    expect(us.seconds).toBe(":08");
    expect(us.tail).toMatch(/^\sPM$/);
    const plain = clockFormatter({ locale: "en-GB", hour12: false, seconds: false })(at);
    expect([plain.head, plain.seconds, plain.tail]).toEqual(["21:27", "", ""]);
  });

  it("has shorter forms of the date for a side dock, each with the day", () => {
    const short = (locale: string) => clockFormatter({ locale, hour12: false, seconds: false })(at).short;
    expect(short("en-GB")).toEqual(["Sat 5", "Sat 5", "S 5", "5"]);
    expect(short("zh-CN")).toEqual(["周六 5日", "周六 5", "六 5", "5"]);
    expect(short("ar-SA-u-ca-gregory")[2]).toBe("س ٥");
  });

  it("follows a 12-hour regional format", () => {
    const format = clockFormatter({ locale: "en-US", hour12: true, seconds: false });
    expect(format(at).time).toMatch(/^9:27\sPM$/);
  });

  it("falls back to en-GB for a locale Intl doesn't know", () => {
    const format = clockFormatter({ locale: "not a locale", hour12: false, seconds: false });
    expect(format(at).time).toBe("21:27");
  });
});

describe("untilNextTick", () => {
  it("waits for the next whole minute, just past it", () => {
    expect(untilNextTick(at, false)).toBe(60_000 - 8_250 + 15);
  });

  it("waits for the next whole second with seconds on", () => {
    expect(untilNextTick(at, true)).toBe(750 + 15);
  });
});
