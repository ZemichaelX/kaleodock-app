import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { act, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useNow } from "../tray/useNow";
import { useMinute } from "../widgets/useMinute";
import { useToday } from "../widgets/useToday";
import { useTick } from "../widgets/local/ticker";
import { dates } from "./dates";
import { momentsOf, wallOf } from "./moments";
import {
  followZone,
  lookAtZone,
  timeWasSet,
  zoneNumber,
  type ZoneSource,
} from "./zone";

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const HOME = process.env.TZ;

/** The PC flies: the browser's own clock follows, nothing that was kept does. */
const flyTo = (zone: string) => {
  process.env.TZ = zone;
};

const hidden = (yes: boolean) => {
  vi.spyOn(document, "visibilityState", "get").mockReturnValue(
    yes ? "hidden" : "visible",
  );
};

beforeEach(() => {
  vi.useFakeTimers({ now: Date.UTC(2026, 11, 22, 20, 0, 10) });
  flyTo("Europe/Berlin");
  timeWasSet();
});

afterEach(() => {
  vi.restoreAllMocks();
  vi.useRealTimers();
  if (HOME === undefined) delete process.env.TZ;
  else process.env.TZ = HOME;
  timeWasSet();
});

/** Windows, the core and a browser that hears of a new zone only if it is told to. */
function pc() {
  let windows = "Europe/Berlin";
  const heard: (() => void)[] = [];
  const asked: boolean[] = [];
  const draw = vi.fn();
  const leads = (zone: string, at: number) => {
    const was = process.env.TZ;
    flyTo(zone);
    const lead = -new Date(at * MINUTE).getTimezoneOffset();
    if (was !== undefined) flyTo(was);
    return lead;
  };
  return {
    heard,
    asked,
    draw,
    set: (zone: string) => {
      windows = zone;
    },
    source: {
      onTimeSet: (listener: () => void) => {
        heard.push(listener);
        return Promise.resolve(() => undefined);
      },
      isRight: (seen: [number, number][], putRight: boolean) => {
        asked.push(putRight);
        const right =
          seen.length > 0 &&
          seen.every(([at, ahead]) => leads(windows, at) === ahead);
        if (!right && putRight) flyTo(windows);
        return Promise.resolve(right);
      },
    },
  };
}

describe("a new time zone", () => {
  it("that was set before the page listened is found at once", async () => {
    const { source, draw, asked, set } = pc();
    set("Asia/Tokyo");
    await followZone(source, draw);
    await vi.advanceTimersByTimeAsync(50);
    expect(new Date().getHours()).toBe(5);
    expect(draw).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(10_000);
    expect(draw).toHaveBeenCalledTimes(1);
    expect(asked).toEqual([true, false]);
  });

  it("that the browser never tells of is on the page within a second", async () => {
    const { source, draw, asked, set, heard } = pc();
    await followZone(source, draw);
    await vi.advanceTimersByTimeAsync(10_000);
    // Right from the start: asked once.
    expect(asked).toEqual([true]);
    for (const [zone, hour] of [
      ["Asia/Tokyo", 5],
      ["Pacific/Honolulu", 10],
    ] as const) {
      set(zone);
      heard[0]?.();
      await vi.advanceTimersByTimeAsync(600);
      expect(new Date().getHours()).toBe(hour);
    }
    // Each time once at the word of it, once as it is right.
    expect(draw).toHaveBeenCalledTimes(4);
  });

  it("is left to the browser when that tells of it in time", async () => {
    const { source, draw, asked, set, heard } = pc();
    await followZone(source, draw);
    asked.length = 0;
    set("Asia/Tokyo");
    heard[0]?.();
    vi.advanceTimersByTime(100);
    flyTo("Asia/Tokyo");
    await vi.advanceTimersByTimeAsync(10_000);
    expect(asked).toEqual([false, false, false]);
    expect(draw).toHaveBeenCalledTimes(2);
  });

  it("is asked for once where Windows and the browser disagree on it", async () => {
    const { source, draw } = pc();
    const isRight = vi.fn<ZoneSource["isRight"]>(() => Promise.resolve(false));
    await followZone({ ...source, isRight }, draw);
    await vi.advanceTimersByTimeAsync(60_000);
    expect(isRight.mock.calls.filter(([, putRight]) => putRight)).toHaveLength(
      1,
    );
    expect(draw).not.toHaveBeenCalled();
  });

  it("is in what a kept formatter writes", () => {
    const time = dates("en-GB", { hour: "2-digit", minute: "2-digit" });
    expect(time.format()).toBe("21:00");
    flyTo("Asia/Tokyo");
    timeWasSet();
    expect(time.format()).toBe("05:00");
    expect(time.formatToParts().map((part) => part.value)).toEqual([
      "05",
      ":",
      "00",
    ]);
  });

  it("is looked for once more while the browser hasn't heard of it", async () => {
    const heard: (() => void)[] = [];
    const draw = vi.fn();
    await followZone(
      {
        onTimeSet: (listener) => {
          heard.push(listener);
          return Promise.resolve(() => undefined);
        },
        isRight: () => Promise.resolve(false),
      },
      draw,
    );
    heard[0]?.();
    expect(draw).toHaveBeenCalledTimes(1);
    // The core heard first.
    flyTo("Asia/Tokyo");
    vi.advanceTimersByTime(50);
    expect(draw).toHaveBeenCalledTimes(2);
    vi.advanceTimersByTime(10_000);
    expect(draw).toHaveBeenCalledTimes(2);
    // Without a word of it, the page looks as it is seen again.
    flyTo("Europe/Berlin");
    document.dispatchEvent(new Event("visibilitychange"));
    expect(draw).toHaveBeenCalledTimes(3);
  });

  it("counts only when it is another", () => {
    const was = zoneNumber();
    expect(lookAtZone()).toBe(false);
    expect(zoneNumber()).toBe(was);
    flyTo("Asia/Tokyo");
    expect(lookAtZone()).toBe(true);
    expect(zoneNumber()).toBe(was + 1);
  });

  it("gives every hook that knows the time a new day and new timers", () => {
    const seen = { now: 0, minute: 0, today: 0, tick: 0 };
    function Probe() {
      seen.now = useNow(false).getTime();
      seen.minute = useMinute(undefined);
      seen.today = useToday(undefined).date;
      seen.tick = useTick("minute", undefined);
      return null;
    }
    render(<Probe />);
    expect(seen.today).toBe(22);
    act(() => {
      vi.advanceTimersByTime(5_000);
      flyTo("Asia/Tokyo");
      timeWasSet();
    });
    expect(seen.today).toBe(23);
    expect(seen.now).toBe(Date.now());
    expect(seen.tick).toBe(Date.now());
    expect(seen.minute).toBe(Date.now());
    // Midnight is Tokyo's now: 19 hours off, not three.
    act(() => {
      vi.advanceTimersByTime(4 * HOUR);
    });
    expect(seen.today).toBe(23);
    act(() => {
      vi.advanceTimersByTime(15 * HOUR);
    });
    expect(seen.today).toBe(24);
  });

  it("reaches a page out of sight", () => {
    hidden(true);
    let tick = 0;
    function Probe() {
      tick = useTick("minute", undefined);
      return null;
    }
    render(<Probe />);
    act(() => {
      vi.advanceTimersByTime(20 * MINUTE);
    });
    expect(tick).toBeLessThan(Date.now());
    act(() => {
      flyTo("Asia/Tokyo");
      timeWasSet();
    });
    expect(tick).toBe(Date.now());
  });

  it("is missed by no formatter: all of them are made in dates.ts", () => {
    const files = readdirSync("src", {
      recursive: true,
      encoding: "utf8",
    }).filter(
      (file) =>
        /\.tsx?$/.test(file) &&
        !/\.test\.tsx?$/.test(file) &&
        !file.replaceAll("\\", "/").startsWith("zone/"),
    );
    expect(files.length).toBeGreaterThan(100);
    expect(
      files.filter((file) =>
        /\bIntl\s*\.\s*DateTimeFormat\s*\(/.test(
          readFileSync(join("src", file), "utf8"),
        ),
      ),
    ).toEqual([]);
  });
});

describe("the moments of a time on the clock", () => {
  it("are the zone's", () => {
    const seven = wallOf(2026, 11, 22, 7 * 60);
    expect(momentsOf(seven)).toEqual([Date.UTC(2026, 11, 22, 6)]);
    flyTo("Asia/Tokyo");
    expect(momentsOf(seven)).toEqual([Date.UTC(2026, 11, 21, 22)]);
  });

  it("are the jump for one that the clocks pass over in March", () => {
    for (const minute of [0, 1, 30, 59]) {
      expect(momentsOf(wallOf(2026, 2, 29, 120 + minute))).toEqual([
        Date.UTC(2026, 2, 29, 1),
      ]);
    }
    expect(momentsOf(wallOf(2026, 2, 29, 119))).toEqual([
      Date.UTC(2026, 2, 29, 0, 59),
    ]);
    expect(momentsOf(wallOf(2026, 2, 29, 180))).toEqual([
      Date.UTC(2026, 2, 29, 1),
    ]);
  });

  it("are two for one that comes twice in October", () => {
    expect(momentsOf(wallOf(2026, 9, 25, 150))).toEqual([
      Date.UTC(2026, 9, 25, 0, 30),
      Date.UTC(2026, 9, 25, 1, 30),
    ]);
    expect(momentsOf(wallOf(2026, 9, 25, 180))).toEqual([
      Date.UTC(2026, 9, 25, 2),
    ]);
  });
});
