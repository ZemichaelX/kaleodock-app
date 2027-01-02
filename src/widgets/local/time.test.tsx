import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CalendarView } from "../../ipc/bindings";
import { TimerWidget } from "./TimerWidget";
import { WorldClockWidget, lightThere } from "./WorldClockWidget";
import { sunOn } from "./sun";
import { listen } from "./ticker";
import { MINUTE, addMinute, begin, clockOf, done, endsOf, left, make, parseLength, press, raise, timerStore } from "./timers";
import { aheadText, searchPlaces, zoneTime } from "./zones";

const calendar = { locale: "en-GB", hour12: false } as CalendarView;
const now = Date.UTC(2026, 11, 6, 2, 27);

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(now);
  window.localStorage.clear();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("timers", () => {
  it("counts down, pauses, and starts again once done", () => {
    let timer = press(make(1, "Pasta", 20 * MINUTE), 0);
    expect(left(timer, 5 * MINUTE)).toBe(15 * MINUTE);
    timer = press(timer, 5 * MINUTE);
    expect(left(timer, 60 * MINUTE)).toBe(15 * MINUTE);
    timer = press(timer, 60 * MINUTE);
    expect(done(timer, 75 * MINUTE)).toBe(true);
    expect(left(press(timer, 80 * MINUTE), 80 * MINUTE)).toBe(20 * MINUTE);
  });

  it("adds a minute to the time left", () => {
    const timer = addMinute(press(make(1, "", 5 * MINUTE), 0), MINUTE);
    expect(left(timer, MINUTE)).toBe(5 * MINUTE);
  });

  it("keeps running timers when a new one starts, up to three", () => {
    let timers = timerStore.fresh();
    for (const [at, name] of ["a", "b", "c", "d"].entries()) timers = begin(timers, name, 10 * MINUTE, at);
    expect(timers).toHaveLength(3);
    expect(timers[0]?.name).toBe("d");
    const second = timers[1];
    if (second) expect(raise(timers, second.id)[0]?.id).toBe(second.id);
    expect(endsOf(timers)).toHaveLength(3);
  });

  it.each([
    ["20", 20 * MINUTE],
    ["1:30", 90_000],
    ["1:00:00", 60 * MINUTE],
    ["", null],
    ["0", null],
    ["abc", null],
    ["-5", null],
  ])("reads %s", (text, ms) => {
    expect(parseLength(text)).toBe(ms);
  });

  it("writes the time like Figma", () => {
    expect(clockOf(750_000)).toBe("12:30");
    expect(clockOf(3_600_000)).toBe("1:00:00");
  });
});

describe("the Timer widget", () => {
  it("counts by the second and stops the clock at zero", async () => {
    render(<TimerWidget id={1} size="L" calendar={calendar} takeKeyboard={vi.fn()} />);
    fireEvent.click(screen.getByRole("button", { name: "5 min" }));
    await act(() => vi.advanceTimersByTimeAsync(61_020));
    expect(document.body.textContent).toContain("03:59");
    await act(() => vi.advanceTimersByTimeAsync(5 * MINUTE));
    expect(document.body.textContent).toContain("Done");
    expect(vi.getTimerCount()).toBe(0);
  });

  it("sets ten hours and more smaller, so they stay inside the small ring", () => {
    const { container } = render(<TimerWidget id={1} size="S" calendar={calendar} takeKeyboard={vi.fn()} timers={[make(1, "", 20 * 60 * MINUTE)]} now={now} />);
    expect(container.querySelector(".kl-ring-value")?.getAttribute("data-long")).toBe("hours");
  });

  it("starts one with a name and a length", async () => {
    const takeKeyboard = vi.fn();
    render(<TimerWidget id={1} size="M" calendar={calendar} takeKeyboard={takeKeyboard} />);
    fireEvent.click(screen.getByRole("button", { name: /New timer/ }));
    expect(takeKeyboard).toHaveBeenCalled();
    expect(screen.getByRole("button", { name: "Start" })).toHaveProperty("disabled", true);
    fireEvent.change(screen.getByLabelText("Length in minutes"), { target: { value: "20" } });
    fireEvent.change(screen.getByLabelText("Name"), { target: { value: "Pasta" } });
    fireEvent.click(screen.getByRole("button", { name: "Start" }));
    await act(() => vi.advanceTimersByTimeAsync(5));
    expect(document.body.textContent).toContain("Pasta");
    expect(document.body.textContent).toContain("Ends at");
  });
});

describe("the shared clock", () => {
  it("wakes once a minute for minutes, once a second for seconds, and hardly while hidden", async () => {
    const minutes = vi.fn();
    const seconds = vi.fn();
    const stopMinutes = listen("minute", minutes);
    await vi.advanceTimersByTimeAsync(1);
    minutes.mockClear();
    await vi.advanceTimersByTimeAsync(120_100);
    expect(minutes).toHaveBeenCalledTimes(2);
    const stopSeconds = listen("second", seconds);
    await vi.advanceTimersByTimeAsync(1);
    seconds.mockClear();
    await vi.advanceTimersByTimeAsync(3_000);
    expect(seconds.mock.calls.length).toBe(3);
    expect(vi.getTimerCount()).toBe(1);
    vi.spyOn(document, "visibilityState", "get").mockReturnValue("hidden");
    document.dispatchEvent(new Event("visibilitychange"));
    seconds.mockClear();
    await vi.advanceTimersByTimeAsync(11 * 60 * MINUTE);
    expect(seconds).not.toHaveBeenCalled();
    // Seen again: every one at once, not at the next second or minute.
    minutes.mockClear();
    vi.restoreAllMocks();
    document.dispatchEvent(new Event("visibilitychange"));
    expect(seconds).toHaveBeenCalledTimes(1);
    expect(minutes).toHaveBeenCalledTimes(1);
    expect(vi.getTimerCount()).toBe(1);
    stopMinutes();
    stopSeconds();
    expect(vi.getTimerCount()).toBe(0);
  });
});

describe("world clock", () => {
  it("knows each city's time and how far ahead it is", () => {
    expect(zoneTime("Europe/London", "America/New_York", now)).toEqual({ minutes: 147, ahead: 300 });
    expect(aheadText(300)).toBe("+5h");
    expect(aheadText(-180)).toBe("-3h");
    expect(aheadText(330)).toBe("+5h 30m");
    expect(aheadText(0)).toBe("Same time");
  });

  it("finds cities that share a zone, with or without accents", () => {
    expect(searchPlaces("mumb", 3)[0]).toEqual({ name: "Mumbai", zone: "Asia/Kolkata" });
    expect(searchPlaces("sao p", 3)[0]?.zone).toBe("America/Sao_Paulo");
    expect(searchPlaces("zzz", 3)).toEqual([]);
  });

  it("works out the sun to a couple of minutes", () => {
    // London, 6 December 2026: up 07:51, down 15:53 (GMT).
    const sun = sunOn(Date.UTC(2026, 11, 6, 12), 51.51, -0.13);
    expect(sun.kind).toBe("day");
    if (sun.kind === "day") {
      expect(Math.abs(sun.rise - Date.UTC(2026, 11, 6, 7, 51))).toBeLessThan(3 * MINUTE);
      expect(Math.abs(sun.set - Date.UTC(2026, 11, 6, 15, 53))).toBeLessThan(3 * MINUTE);
    }
    expect(sunOn(Date.UTC(2026, 11, 21, 12), 78.2, 15.6).kind).toBe("down");
    expect(sunOn(Date.UTC(2026, 5, 21, 12), 78.2, 15.6).kind).toBe("up");
    expect(lightThere(undefined, { minutes: 0, ahead: 0 }, now)).toBeNull();
  });

  it("S: a small plus while there is room for a city, and am and pm in small letters", () => {
    const places = [{ name: "Los Angeles", zone: "America/Los_Angeles" }, { name: "Tokyo", zone: "Asia/Tokyo" }];
    const home = { name: "New York", zone: "America/New_York" };
    const draw = (cities: { name: string; zone: string }[], hour12: boolean) => (
      <WorldClockWidget id={3} size="S" calendar={{ ...calendar, hour12 }} search={vi.fn(() => Promise.resolve([]))} takeKeyboard={vi.fn()} places={cities} home={home} now={now} />
    );
    const { container, rerender } = render(draw(places, true));
    const time = container.querySelector(".kl-time");
    expect([...(time?.children ?? [])].map((part) => [part.className, part.textContent])).toEqual([["kd-w-display-s", "6:27"], ["kd-w-caption", "pm"]]);
    expect(container.querySelector(".kl-here")?.textContent).toBe("New York, Sat 9:27 pm");
    expect(screen.getByLabelText("Add a city")).toBeTruthy();
    rerender(draw([...places, ...places].map((place, at) => ({ ...place, name: `${place.name}${String(at)}` })), false));
    expect(container.querySelector(".kl-time")?.textContent).toBe("18:27");
    expect(screen.queryByLabelText("Add a city")).toBeNull();
  });

  it("S: takes a city off, with Cancel beside it", () => {
    render(<WorldClockWidget id={3} size="S" calendar={calendar} search={vi.fn(() => Promise.resolve([]))} takeKeyboard={vi.fn()} home={{ name: "New York", zone: "America/New_York" }} now={now} />);
    fireEvent.click(screen.getByRole("button", { name: /^Tokyo/ }));
    expect(screen.getByRole("button", { name: "Cancel" })).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Remove" }));
    expect(document.body.textContent).not.toContain("Tokyo");
  });

  it("changes a city and remembers it", async () => {
    const search = () => Promise.resolve([]);
    const view = render(<WorldClockWidget id={3} size="L" calendar={calendar} search={search} takeKeyboard={vi.fn()} home={{ name: "New York", zone: "America/New_York" }} />);
    await act(() => vi.advanceTimersByTimeAsync(5));
    expect(document.body.textContent).toContain("New York 21:27");
    fireEvent.click(screen.getByRole("button", { name: /^Tokyo/ }));
    fireEvent.change(screen.getByRole("textbox"), { target: { value: "cairo" } });
    await act(() => vi.advanceTimersByTimeAsync(5));
    fireEvent.keyDown(screen.getByRole("textbox"), { key: "Enter" });
    expect(document.body.textContent).toContain("Cairo");
    view.unmount();
    render(<WorldClockWidget id={3} size="S" calendar={calendar} search={search} takeKeyboard={vi.fn()} />);
    expect(document.body.textContent).toContain("Cairo");
    expect(document.body.textContent).not.toContain("Tokyo");
  });
});
