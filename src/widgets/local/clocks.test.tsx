import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CalendarView } from "../../ipc/bindings";
import { AlarmWidget } from "./AlarmWidget";
import { ClockWidget, zoneLetters } from "./ClockWidget";
import { TimeUntilWidget } from "./TimeUntilWidget";
import { TripWidget } from "./TripWidget";
import type { Alarm, Alarms } from "./alarms";
import { alarmStore, answered, comingRings, daysText, isOn, nextOfAll, replace, ringingNow, toggleDay, turn } from "./alarms";
import type { AlarmAnswer, LocalCore } from "./core";
import { countdownStore, first, leftUntil, put, waited } from "./countdowns";
import { asOf } from "./newYear";
import { bestHour } from "./overlap";
import { TimeZonesWidget } from "./TimeZonesWidget";
import { load } from "./store";
import { LocalTile } from "./tiles";
import { lightOn, nextSun, sinceSun } from "./sunday";
import type { Trip } from "./trips";
import { pack, tripStore } from "./trips";
import { DAY, HOUR, MINUTE, daysBetween, fromFields, spanText, timeText } from "./when";

const calendar = { locale: "en-GB", hour12: false, firstDay: 0, firstWeek: 2 } as CalendarView;
/** Saturday 5 December 2026, 21:27, wherever the tests run. */
const NOW = new Date(2026, 11, 5, 21, 27).getTime();
const at = (day: number, hour: number, minute = 0) => new Date(2026, 11, day, hour, minute).getTime();
const alarm = (over: Partial<Alarm> = {}): Alarm => ({ id: 1, at: 420, days: [0, 1, 2, 3, 4, 6], name: "", on: true, once: null, ...over });
const alarms = (...list: Alarm[]): Alarms => ({ list, stopped: 0, snoozed: null });

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(NOW);
  window.localStorage.clear();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("alarms", () => {
  it("ring on their days, soonest first", () => {
    const rings = comingRings(alarms(alarm(), alarm({ id: 2, at: 510, days: [5] })), NOW).map((ring) => ring.at);
    // Sunday to Friday at 07:00, and Saturday at 08:30.
    expect(rings).toEqual([at(6, 7), at(7, 7), at(8, 7), at(9, 7), at(10, 7), at(11, 7), at(12, 8, 30)]);
  });

  it("without days ring once, then are off", () => {
    const once = turn(alarm({ days: [], at: 22 * 60 }), true, NOW);
    expect(once.once).toBe(at(5, 22));
    expect(isOn(once, NOW)).toBe(true);
    expect(isOn(once, at(5, 22, 2))).toBe(false);
    // 21:00 has gone by today.
    expect(turn(alarm({ days: [], at: 21 * 60 }), true, NOW).once).toBe(at(6, 21));
    expect(comingRings(alarms(turn(once, false, NOW)), NOW)).toEqual([]);
  });

  it("ring for a minute, until stopped or snoozed", () => {
    const set = alarms(alarm());
    expect(ringingNow(set, at(6, 6, 59))).toBeNull();
    const ring = ringingNow(set, at(6, 7));
    expect(ring?.at).toBe(at(6, 7));
    expect(ringingNow(set, at(6, 7, 1))).toBeNull();
    const stopped = answered(set, { widget: 3, at: at(6, 7) + 5_000, ring: at(6, 7), again: null });
    expect(ringingNow(stopped, at(6, 7) + 6_000)).toBeNull();
    const snoozed = answered(set, { widget: 3, at: at(6, 7) + 20_000, ring: at(6, 7), again: at(6, 7, 10) });
    expect(comingRings(snoozed, at(6, 7) + 21_000)[0]?.at).toBe(at(6, 7, 10));
    expect(ringingNow(snoozed, at(6, 7, 10))?.alarm.id).toBe(1);
  });

  it("hear an answer once, however late", () => {
    const set = alarms(alarm());
    const snooze: AlarmAnswer = { widget: 3, at: at(6, 7) + 20_000, ring: at(6, 7), again: at(6, 7, 10) };
    const once = answered(set, snooze);
    expect(answered(once, snooze)).toBe(once);
    // The core rang nothing: the one the widget showed then.
    expect(answered(set, { ...snooze, ring: null })).toEqual(once);
    expect(answered(set, { ...snooze, at: at(6, 9), ring: null }).snoozed).toBeNull();
  });

  it("stop one without forgetting that another was snoozed", () => {
    const set = alarms(alarm(), alarm({ id: 2, at: 425 }));
    const first = answered(set, { widget: 3, at: at(6, 7), ring: at(6, 7), again: at(6, 7, 10) });
    const second = answered(first, { widget: 3, at: at(6, 7, 5) + 1, ring: at(6, 7, 5), again: null });
    expect(second.snoozed).toEqual({ id: 1, at: at(6, 7, 10) });
    expect(answered(second, { widget: 3, at: at(6, 7, 10) + 1, ring: at(6, 7, 10), again: null }).snoozed).toBeNull();
  });

  it("change days, and keep at most four", () => {
    expect(toggleDay(alarm({ days: [0] }), 0, NOW)).toMatchObject({ days: [], once: at(6, 7) });
    let set = alarms();
    for (const id of [1, 2, 3, 4, 5]) set = replace(set, alarm({ id, at: 600 - id }));
    expect(set.list.map((one) => one.id)).toEqual([4, 3, 2, 1]);
  });

  it("say their days in few words", () => {
    const long = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
    const short = long.map((day) => day.slice(0, 3));
    const say = (...days: number[]) => daysText(days, long, short, 0);
    expect(say()).toBe("Once");
    expect(say(0, 1, 2, 3, 4, 5, 6)).toBe("Every day");
    expect(say(0, 1, 2, 3, 4, 6)).toBe("Sunday to Friday");
    expect(say(0, 1, 2, 3, 4)).toBe("Monday to Friday");
    expect(say(5)).toBe("Saturday");
    expect(say(0, 2, 4)).toBe("Mon, Wed, Fri");
    expect(say(5, 6)).toBe("Sat, Sun");
  });

  it("start off on a new widget, and refuse a broken entry", () => {
    expect(comingRings(alarmStore.fresh(), NOW)).toEqual([]);
    expect(alarmStore.read({ list: [{ id: 1, at: 2000 }] })).toBeNull();
    expect(alarmStore.read({ list: [alarm()], stopped: 3 })?.snoozed).toBeNull();
  });
});

describe("Alarm", () => {
  /** The core's part: it gives every page the answer, whoever asked. */
  function shell(given: AlarmAnswer | null = null) {
    const pages = new Set<(answer: AlarmAnswer) => void>();
    const say = (widget: number, again: number | null) => {
      act(() => {
        for (const page of pages) page({ widget, at: Date.now(), ring: Math.floor(Date.now() / MINUTE) * MINUTE, again });
      });
      return Promise.resolve();
    };
    const alarm = {
      stop: vi.fn((widget: number) => say(widget, null)),
      snooze: vi.fn((widget: number) => say(widget, Math.floor(Date.now() / MINUTE) * MINUTE + 10 * MINUTE)),
      answer: vi.fn(() => Promise.resolve(given)),
      onAnswer: vi.fn((page: (answer: AlarmAnswer) => void) => {
        pages.add(page);
        return Promise.resolve(() => {
          pages.delete(page);
        });
      }),
    } satisfies LocalCore["alarm"];
    return { takeKeyboard: vi.fn(), setRings: vi.fn(() => Promise.resolve()), alarm };
  }
  const saturday = (more: Partial<Alarm> = {}) => {
    window.localStorage.setItem("kd.alarms.3", JSON.stringify(alarms(alarm({ at: 21 * 60 + 28, days: [5], ...more }))));
  };
  const kept = () => load(alarmStore, 3);

  it("tells the core when it rings, and that it doesn't once it is removed", () => {
    const core = shell();
    const { unmount } = render(<AlarmWidget id={3} size="S" calendar={calendar} core={core} />);
    expect(core.setRings).toHaveBeenLastCalledWith(3, []);
    fireEvent.click(screen.getByRole("switch"));
    expect(core.setRings).toHaveBeenLastCalledWith(3, expect.arrayContaining([{ at: at(7, 7), wall: Date.UTC(2026, 11, 7, 7), id: 1, alarm: true, name: "" }]));
    expect(screen.getByText("Monday, in 1d 9h")).toBeTruthy();
    unmount();
    expect(core.setRings).toHaveBeenLastCalledWith(3, []);
  });

  it("has a letter of its own for each day where the names start the same", () => {
    for (const [locale, letters] of [["ar-EG", "ح ن ث ر خ ج س"], ["zh-CN", "日 一 二 三 四 五 六"], ["en-GB", "S M T W T F S"]] as const) {
      const { container, unmount } = render(<AlarmWidget id={3} size="M" calendar={{ ...calendar, locale, firstDay: 6 }} core={shell()} />);
      expect(Array.from(container.querySelectorAll(".kl-days button"), (day) => day.textContent).join(" ")).toBe(letters);
      unmount();
    }
  });

  it("keeps a name written the other way apart from its days", () => {
    window.localStorage.setItem("kd.alarms.3", JSON.stringify(alarms(alarm({ days: [0, 2], name: "صلاة الفجر" }))));
    const { container } = render(<AlarmWidget id={3} size="L" calendar={calendar} core={shell()} />);
    expect(Array.from(container.querySelectorAll("bdi"), (part) => part.textContent)).toEqual(["Mon, Wed", "صلاة الفجر"]);
    expect(container.textContent).toContain("Mon, Wed, صلاة الفجر");
  });

  it("rings on the minute, and Stop silences it", async () => {
    window.localStorage.setItem("kd.alarms.3", JSON.stringify(alarms(alarm({ at: 21 * 60 + 28 }), alarm({ id: 2, at: 21 * 60 + 28, days: [5] }))));
    const core = shell();
    render(<AlarmWidget id={3} size="M" calendar={calendar} core={core} />);
    expect(screen.queryByText("Ringing")).toBeNull();
    await act(() => vi.advanceTimersByTimeAsync(MINUTE + 50));
    expect(screen.getByText("Ringing")).toBeTruthy();
    fireEvent.click(screen.getByText("Stop"));
    expect(core.alarm.stop).toHaveBeenCalledWith(3);
    await act(() => vi.advanceTimersByTimeAsync(1));
    expect(screen.queryByText("Ringing")).toBeNull();
  });

  it("is stopped or snoozed from the toast as from the widget", async () => {
    for (const [where, press] of [
      ["widget", (words: string) => fireEvent.click(screen.getByText(words))],
      ["Island", null],
    ] as const) {
      vi.setSystemTime(NOW);
      saturday({ name: "Early train" });
      const core = shell();
      const { unmount } = render(<AlarmWidget id={3} size="M" calendar={calendar} core={core} />);
      expect(core.setRings).toHaveBeenLastCalledWith(3, expect.arrayContaining([{ at: at(5, 21, 28), wall: Date.UTC(2026, 11, 5, 21, 28), id: 1, alarm: true, name: "Early train" }]));
      await act(() => vi.advanceTimersByTimeAsync(MINUTE + 50));
      if (press) press("Snooze");
      else await core.alarm.snooze(3);
      await act(() => vi.advanceTimersByTimeAsync(1));
      expect(screen.queryByText("Ringing")).toBeNull();
      expect(kept().snoozed, where).toEqual({ id: 1, at: at(5, 21, 38) });
      expect(core.setRings).toHaveBeenLastCalledWith(3, expect.arrayContaining([{ at: at(5, 21, 38), wall: null, id: 1, alarm: true, name: "Early train" }]));

      await act(() => vi.advanceTimersByTimeAsync(10 * MINUTE));
      expect(screen.getByText("Ringing")).toBeTruthy();
      if (press) press("Stop");
      else await core.alarm.stop(3);
      await act(() => vi.advanceTimersByTimeAsync(1));
      expect(screen.queryByText("Ringing")).toBeNull();
      expect(kept().snoozed, where).toBeNull();
      unmount();
    }
  });

  it("minds its own answers only", async () => {
    saturday();
    const core = shell();
    render(<AlarmWidget id={3} size="M" calendar={calendar} core={core} />);
    await act(() => vi.advanceTimersByTimeAsync(MINUTE + 50));
    await core.alarm.stop(4);
    await act(() => vi.advanceTimersByTimeAsync(1));
    expect(screen.getByText("Ringing")).toBeTruthy();
  });

  it("hears of an answer given while its page was let go", async () => {
    saturday();
    vi.setSystemTime(at(5, 21, 33));
    const core = shell({ widget: 3, at: at(5, 21, 28) + 9_000, ring: at(5, 21, 28), again: at(5, 21, 38) });
    render(<AlarmWidget id={3} size="S" calendar={calendar} core={core} />);
    await act(() => vi.advanceTimersByTimeAsync(1));
    expect(screen.getByText("Snoozed, in 5 min")).toBeTruthy();
    expect(core.setRings).toHaveBeenLastCalledWith(3, expect.arrayContaining([{ at: at(5, 21, 38), wall: null, id: 1, alarm: true, name: "" }]));
  });

  it("is stopped from its tile, with no widget page to hear of it", async () => {
    saturday();
    const core = shell();
    render(
      <LocalTile
        kind="alarm"
        id={3}
        calendar={calendar}
        core={core as Partial<LocalCore> as LocalCore}
        frame={({ label, onPress }) => (
          <button type="button" onClick={onPress}>
            {label}
          </button>
        )}
      />,
    );
    await act(() => vi.advanceTimersByTimeAsync(MINUTE + 50));
    fireEvent.click(screen.getByText("Alarm ringing. Stop"));
    await act(() => vi.advanceTimersByTimeAsync(1));
    expect(screen.queryByText("Alarm ringing. Stop")).toBeNull();
    expect(kept().stopped).toBeGreaterThan(at(5, 21, 28));
  });

  it("adds one from L", () => {
    render(<AlarmWidget id={3} size="L" calendar={calendar} core={shell()} />);
    fireEvent.click(screen.getByText("Add alarm"));
    fireEvent.change(screen.getByLabelText("Time"), { target: { value: "06:15" } });
    fireEvent.change(screen.getByLabelText("Name"), { target: { value: "early train" } });
    fireEvent.click(screen.getByRole("button", { name: "Tuesday" }));
    fireEvent.click(screen.getByText("Save"));
    expect(screen.getByText("06:15")).toBeTruthy();
    expect(document.body.textContent).toContain("Tuesday, early train");
  });
});

describe("Clock", () => {
  it("names the next alarm of any Alarm widget, as it is set", async () => {
    const place = { name: "New York", latitude: 40.71, longitude: -74.01 };
    render(
      <>
        <ClockWidget size="S" calendar={calendar} search={() => Promise.resolve([])} takeKeyboard={vi.fn()} home={place} />
        <AlarmWidget id={3} size="S" calendar={calendar} core={{ takeKeyboard: vi.fn(), setRings: () => Promise.resolve() }} />
      </>,
    );
    expect(screen.queryByText(/^Alarm 07:00/)).toBeNull();
    fireEvent.click(screen.getByRole("switch"));
    await act(() => vi.advanceTimersByTimeAsync(1));
    expect(screen.getByText("Alarm 07:00 on Monday")).toBeTruthy();
    expect(nextOfAll([], NOW)).toBeNull();
  });

  it("writes the zone in letters, or as hours", () => {
    expect(zoneLetters(NOW)).toMatch(/^([A-Z]{2,5}|[+-]\d{1,2}(:\d\d)?)$/);
  });
});

describe("the sun", () => {
  const newYork = { latitude: 40.71, longitude: -74.01 };
  // 5 December 2026 in New York, as almanacs print it: 07:05 and 16:29 EST.
  it("rises and sets to the minute", () => {
    const noon = Date.UTC(2026, 11, 5, 17);
    const { sun, first: dawn, last } = lightOn(noon, newYork);
    if (sun.kind !== "day") throw new Error("no day");
    expect(Math.abs(sun.rise - Date.UTC(2026, 11, 5, 12, 5))).toBeLessThanOrEqual(MINUTE);
    expect(Math.abs(sun.set - Date.UTC(2026, 11, 5, 21, 29))).toBeLessThanOrEqual(MINUTE);
    expect((dawn ?? 0) < sun.rise && (last ?? 0) > sun.set).toBe(true);
    expect(sinceSun({ sun, first: null, last: null }, sun.set + 298 * MINUTE)).toBe("4h 58m since sunset");
    expect(sinceSun({ sun, first: null, last: null }, sun.rise - 65 * MINUTE)).toBe("Sunrise in 1h 5m");
    expect(nextSun(sun.rise, newYork)).toEqual({ kind: "set", at: sun.set });
  });

  it("may not come up at all", () => {
    expect(lightOn(NOW, { latitude: 78.2, longitude: 15.6 }).sun.kind).toBe("down");
    expect(nextSun(NOW, { latitude: 78.2, longitude: 15.6 })).toBeNull();
  });
});

describe("spans and dates", () => {
  it("show the two largest units", () => {
    expect(spanText(5 * DAY + 11 * HOUR + 33 * MINUTE)).toBe("5d 11h");
    expect(spanText(9 * HOUR + 33 * MINUTE)).toBe("9h 33m");
    expect(spanText(2 * DAY + 5 * MINUTE)).toBe("2d");
    expect(spanText(30_000)).toBe("0 min");
  });

  it("read fields and count midnights", () => {
    expect(fromFields("2026-12-11", "09:00")).toBe(at(11, 9));
    expect(fromFields("", "09:00")).toBeNull();
    expect(daysBetween(NOW, at(6, 0))).toBe(1);
    expect(timeText({ locale: "en-US", hour12: true }, at(6, 0, 5))).toBe("12:05 AM");
  });
});

describe("Time until", () => {
  const release = { id: 1, name: "Release day", at: at(11, 9), since: new Date(2026, 10, 22, 9).getTime() };

  it("counts whole days, hours and minutes", () => {
    expect(leftUntil(release.at, NOW)).toEqual({ days: 5, hours: 11, minutes: 33 });
    expect(leftUntil(release.at, release.at + 1)).toEqual({ days: 0, hours: 0, minutes: 0 });
    expect(waited(release, NOW)).toBeCloseTo(0.71, 2);
    expect(waited(release, release.at + DAY)).toBe(1);
  });

  it("keeps three dates and swaps the big one", () => {
    let list = put([release], { ...release, id: 2, name: "Trip" });
    list = put(put(list, { ...release, id: 3 }), { ...release, id: 4 });
    expect(list.map((one) => one.id)).toEqual([1, 2, 3]);
    expect(first(list, 2).map((one) => one.id)).toEqual([2, 1, 3]);
    expect(countdownStore.fresh()[0]?.at).toBe(new Date(2027, 0, 1).getTime());
  });

  it("won't count to the past, and says when it is here", () => {
    const { rerender } = render(<TimeUntilWidget id={1} size="M" calendar={calendar} takeKeyboard={vi.fn()} countdowns={[release]} now={NOW} />);
    fireEvent.click(screen.getByRole("button", { name: /Change date/ }));
    fireEvent.change(screen.getByLabelText("Date"), { target: { value: "2026-12-01" } });
    expect(screen.getByText<HTMLButtonElement>("Save").disabled).toBe(true);
    fireEvent.click(screen.getByText("Cancel"));
    rerender(<TimeUntilWidget id={1} size="M" calendar={calendar} takeKeyboard={vi.fn()} countdowns={[release]} now={release.at} />);
    expect(screen.getByText("The wait is over")).toBeTruthy();
  });

  const untilNewYear = (year: number) => ({ id: 1, name: "New year", at: new Date(year, 0, 1).getTime(), since: new Date(year - 1, 0, 1).getTime() });
  const inDock = (id: number) => (
    <LocalTile kind="timeUntil" id={id} calendar={calendar} frame={({ label }) => <output aria-label={label} />} core={{} as LocalCore} />
  );

  it("goes on to the next New Year when one passes, on the desktop and in the dock", () => {
    vi.setSystemTime(new Date(2026, 11, 31, 23, 58));
    render(<TimeUntilWidget id={1} size="M" calendar={calendar} takeKeyboard={vi.fn()} />);
    render(inDock(1));
    const minutes = (count: number) => {
      act(() => {
        vi.advanceTimersByTime(count * MINUTE + 100);
      });
    };
    minutes(1);
    expect(screen.getByText("Counting since 1 Jan 2026, 99% of the wait done")).toBeTruthy();
    expect(screen.getByLabelText("Time until New year, 1 min")).toBeTruthy();
    minutes(1);
    expect(screen.queryByText("The wait is over")).toBeNull();
    expect(screen.getByText("Counting since 1 Jan, 0% of the wait done")).toBeTruthy();
    expect(screen.getByLabelText("Time until New year, 365d")).toBeTruthy();
    // And it goes on counting.
    minutes(24 * 60);
    expect(screen.getByLabelText("Time until New year, 364d")).toBeTruthy();
  });

  it("goes on among dates of the user's, and leaves theirs over", () => {
    const passed = new Date(2027, 0, 2, 9).getTime();
    const trip = { id: 2, name: "Trip", at: new Date(2027, 0, 1, 12).getTime(), since: NOW };
    expect(asOf([untilNewYear(2027), trip], passed)).toEqual([untilNewYear(2028), trip]);
    // Their own New Year's Day, set on a day in December, is over when it is.
    const own = { ...untilNewYear(2027), since: NOW };
    expect(asOf([own], passed)).toEqual([own]);
    const party = { ...untilNewYear(2027), name: "Party" };
    expect(asOf([party], passed)).toEqual([party]);
    // Over a leap year, and one saved in a time zone five hours away.
    expect(asOf([untilNewYear(2029)], new Date(2029, 0, 1).getTime())).toEqual([untilNewYear(2030)]);
    const away = { ...untilNewYear(2027), at: untilNewYear(2027).at - 5 * HOUR, since: untilNewYear(2027).since - 5 * HOUR };
    expect(asOf([away], NOW)).toEqual([untilNewYear(2027)]);
  });

  it("says the year of a date in another year from 61 days on (KD-303)", () => {
    const said = (size: "S" | "M" | "L", now: number, one = untilNewYear(2028)) => {
      const { container, unmount } = render(<TimeUntilWidget id={1} size={size} calendar={calendar} takeKeyboard={vi.fn()} countdowns={[one]} now={now} />);
      const text = container.textContent;
      unmount();
      return text;
    };
    for (const size of ["S", "M", "L"] as const) {
      // 363 days ahead, on 2 January: "1 Jan" alone reads as yesterday.
      expect(said(size, new Date(2027, 0, 2, 9).getTime())).toMatch(/1 Jan 2028.* 00:00/);
      expect(said(size, new Date(2027, 9, 31, 12).getTime())).toContain("1 Jan 2028");
      // 60 days and nearer, the next January is the one meant.
      expect(said(size, new Date(2027, 10, 2, 0).getTime())).not.toContain("2028");
      // Within the year the month says enough, however far.
      expect(said(size, new Date(2027, 0, 2, 9).getTime(), { ...untilNewYear(2028), name: "Trip", at: new Date(2027, 10, 20).getTime() })).not.toContain("2027");
    }
  });

  it("sets a wait of years smaller and says its year", () => {
    const far = { ...release, at: NOW + 1234.8 * DAY };
    for (const [size, look] of [
      ["S", "kd-w-display-m"],
      ["M", "kd-w-display-l"],
      ["L", "kd-w-display-l"],
    ] as const) {
      const { container, unmount } = render(<TimeUntilWidget id={1} size={size} calendar={calendar} takeKeyboard={vi.fn()} countdowns={[far]} now={NOW} />);
      expect(container.innerHTML).toMatch(new RegExp(`${look}[^>]*>1234`));
      expect(container.textContent).toContain("2030");
      unmount();
    }
  });
});

describe("Time zones", () => {
  it("finds the soonest hour most places are at work", () => {
    // Saturday 21:27 in New York.
    const now = Date.UTC(2026, 11, 6, 2, 27);
    const best = bestHour("America/New_York", ["America/New_York", "Europe/Lisbon", "Asia/Tokyo"], now);
    expect(best?.at).toBe(Date.UTC(2026, 11, 7, 14));
    expect(best?.zones).toEqual(["America/New_York", "Europe/Lisbon"]);
    // In the hour itself it is now, to the minute.
    expect(bestHour("America/New_York", ["America/New_York"], Date.UTC(2026, 11, 7, 14, 20))?.at).toBe(Date.UTC(2026, 11, 7, 14, 20));
    // Half-hour zones count hours as their own clock does.
    expect(bestHour("Asia/Kolkata", ["Asia/Kolkata"], now)?.at).toBe(Date.UTC(2026, 11, 7, 3, 30));
  });

  it("says the time it is beside Now, not the full hour before it (KD-247)", () => {
    const now = Date.UTC(2026, 11, 7, 12, 44);
    render(<TimeZonesWidget id={1} size="L" calendar={calendar} takeKeyboard={vi.fn()} home={{ name: "Here", zone: "Europe/London" }} places={[{ name: "Lisbon", zone: "Europe/Lisbon" }]} now={now} />);
    expect(screen.getByText(/^Now 12:44 Here, 12:44 Lisbon$/)).toBeTruthy();
  });
});

describe("Trip countdown", () => {
  it("takes a trip and counts to it", () => {
    render(<TripWidget id={1} size="L" calendar={calendar} takeKeyboard={vi.fn()} />);
    fireEvent.click(screen.getByText("Add trip"));
    expect(screen.getByText<HTMLButtonElement>("Save").disabled).toBe(true);
    fireEvent.change(screen.getByLabelText("Where to"), { target: { value: "Lisbon" } });
    fireEvent.change(screen.getByLabelText("Leaving on"), { target: { value: "2026-12-19" } });
    fireEvent.change(screen.getByLabelText("Leaving at"), { target: { value: "18:40" } });
    fireEvent.change(screen.getByLabelText("Things to pack"), { target: { value: "2" } });
    fireEvent.click(screen.getByText("Save"));
    expect(screen.getByText("Lisbon")).toBeTruthy();
    expect(screen.getByText("Leaving at 18:40")).toBeTruthy();
    fireEvent.click(screen.getByLabelText("One more packed"));
    expect(screen.getByText("1 of 2")).toBeTruthy();
  });

  it("says the year of a trip in another year from 61 days on (KD-309)", () => {
    const trip: Trip = { place: "Lisbon", name: "", at: new Date(2028, 0, 1, 18, 40).getTime(), back: new Date(2028, 0, 9).getTime(), note: "", packed: 0, toPack: 0 };
    const said = (size: "S" | "M" | "L", now: number, format = calendar) => {
      const { container, unmount } = render(<TripWidget id={1} size={size} calendar={format} takeKeyboard={vi.fn()} trip={trip} now={now} />);
      const text = container.textContent;
      unmount();
      return text;
    };
    const january = new Date(2027, 0, 2, 9).getTime();
    expect(said("S", january)).toContain("Sat 1 Jan 2028, 18:40");
    expect(said("M", january)).toContain("Sat 1 Jan 2028");
    expect(said("L", january)).toMatch(/Sat 1 Jan 2028.*back Sun 9 Jan 2028/);
    for (const size of ["S", "M", "L"] as const) expect(said(size, new Date(2027, 11, 1, 9).getTime())).not.toContain("2028");
    // The day of the week goes before the time does, and the date stays.
    const american = { ...calendar, locale: "en-US", hour12: true } as CalendarView;
    expect(said("S", january, american)).toContain("Jan 1, 2028, 6:40 PM");
    expect(said("S", january, { ...calendar, locale: "pt-BR" })).toMatch(/1 de jan\. de 2028$/);
  });

  it("packs within the list and refuses a broken entry", () => {
    const trip = tripStore.read({ place: "Lisbon", at: 1, packed: 9, toPack: 3 });
    expect(trip?.packed).toBe(3);
    expect(pack(trip, 1)?.packed).toBe(3);
    expect(tripStore.read({ place: "Lisbon" })).toBeNull();
  });
});
