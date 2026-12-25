import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CalendarView } from "../../ipc/bindings";
import { BrightnessWidget } from "./BrightnessWidget";
import { screenName } from "./screens";
import type { LocalCore, ScreenLevel, Screens, Stretch, Uptime, Warm } from "./core";
import type { Evening } from "./evening";
import { eveningStore, nextOn, nightNow, nightsOf } from "./evening";
import { Slider } from "./parts";
import { LocalTile } from "./tiles";
import { load, save } from "./store";
import { UptimeWidget } from "./UptimeWidget";
import { hoursText, sinceText, week, wholeSpan } from "./uptime";
import { WarmWidget } from "./WarmWidget";
import { DAY, HOUR, MINUTE } from "./when";

const calendar = { locale: "en-GB", hour12: false, firstDay: 0, firstWeek: 2 } as CalendarView;
/** Sunday 6 December 2026, 21:27. */
const NOW = new Date(2026, 11, 6, 21, 27).getTime();
const HOURS: Evening = { mode: "hours", from: 21 * 60, to: 7 * 60, strength: 40 };
const LONDON = { name: "London", latitude: 51.51, longitude: -0.13 };
const at = (day: number, hour: number, minute = 0) => new Date(2026, 11, day, hour, minute).getTime();

const level = (id: number, percent: number, more: Partial<ScreenLevel> = {}): ScreenLevel => ({ id, percent, builtIn: id === 0, name: "", cable: id === 0 ? "" : "HDMI", ...more });
const TWO: Screens = { screens: [level(0, 70), level(1, 55)], adapts: false };

function coreWith(more: Partial<LocalCore> = {}): LocalCore {
  return { takeKeyboard: vi.fn(), searchCities: () => Promise.resolve([]), copyText: () => Promise.resolve(), ...more };
}

beforeEach(() => {
  window.localStorage.clear();
});

afterEach(cleanup);

describe("Slider", () => {
  const key = (name: string) => {
    fireEvent.keyDown(screen.getByRole("slider"), { key: name });
  };

  it("moves with the keys and stays within 0 and 100", () => {
    const onSet = vi.fn();
    render(<Slider value={95} label="Brightness" onSet={onSet} />);
    for (const name of ["ArrowRight", "ArrowDown", "PageUp", "Home", "End", "a"]) key(name);
    expect(onSet.mock.calls.flat()).toEqual([97, 93, 100, 0, 100]);
  });

  it("turns with the wheel", () => {
    const onSet = vi.fn();
    render(<Slider value={50} label="Brightness" onSet={onSet} />);
    fireEvent.wheel(screen.getByRole("slider"), { deltaY: -100 });
    fireEvent.wheel(screen.getByRole("slider"), { deltaY: 100 });
    expect(onSet.mock.calls.flat()).toEqual([52, 48]);
  });

  it("follows the pointer while it is held, whatever is read meanwhile", () => {
    const onSet = vi.fn();
    const { rerender } = render(<Slider value={50} label="Brightness" onSet={onSet} />);
    const slider = screen.getByRole("slider");
    slider.getBoundingClientRect = () => ({ left: 0, width: 116 }) as DOMRect;
    slider.setPointerCapture = vi.fn();
    fireEvent.pointerDown(slider, { button: 0, clientX: 28 });
    fireEvent.pointerMove(slider, { clientX: 88 });
    rerender(<Slider value={51} label="Brightness" onSet={onSet} />);
    expect(slider.getAttribute("aria-valuenow")).toBe("80");
    fireEvent.pointerUp(slider);
    expect(slider.getAttribute("aria-valuenow")).toBe("51");
    fireEvent.pointerMove(slider, { clientX: 8 });
    expect(onSet.mock.calls.flat()).toEqual([20, 80]);
  });
});

describe("Brightness", () => {
  it("names a screen by what it says it is", () => {
    expect(screenName(level(0, 1))).toBe("Built-in display");
    expect(screenName(level(1, 1))).toBe("Monitor, HDMI");
    expect(screenName(level(1, 1, { cable: "" }))).toBe("Monitor");
    expect(screenName(level(1, 1, { name: "DELL U2723QE" }))).toBe("DELL U2723QE");
  });

  it("shows every screen in L and sets the one that is moved", () => {
    const setScreen = vi.fn();
    render(<BrightnessWidget size="L" calendar={calendar} core={coreWith({ setScreen })} screens={TWO} warm={{ on: true, offAt: at(7, 7) }} />);
    expect(screen.getByText("2 displays")).toBeTruthy();
    expect(screen.getByText("Warm screen on until 07:00")).toBeTruthy();
    fireEvent.keyDown(screen.getByRole("slider", { name: "Brightness, Monitor, HDMI" }), { key: "ArrowUp" });
    expect(setScreen).toHaveBeenCalledWith(1, 57);
    // At once, before it is read again.
    expect(screen.getByText("57%")).toBeTruthy();
    expect(screen.getByText("70%")).toBeTruthy();
  });

  it("leads to Windows' own switch for the light, only where there is a sensor", () => {
    const openSettings = vi.fn();
    const { rerender } = render(<BrightnessWidget size="L" calendar={calendar} core={coreWith({ openSettings })} screens={TWO} />);
    fireEvent.click(screen.getByRole("button", { name: "Change with the light in the room, off. Open display settings" }));
    expect(openSettings).toHaveBeenCalledWith("display");
    rerender(<BrightnessWidget size="L" calendar={calendar} core={coreWith()} screens={{ ...TWO, adapts: null }} />);
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("says when no screen can be dimmed", () => {
    const openSettings = vi.fn();
    render(<BrightnessWidget size="M" calendar={calendar} core={coreWith({ openSettings })} screens={{ screens: [], adapts: null }} />);
    expect(screen.queryByRole("slider")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Display settings" }));
    expect(openSettings).toHaveBeenCalledWith("display");
  });
});

describe("the evening's hours", () => {
  it("run over midnight, from yesterday's on", () => {
    const nights = nightsOf(HOURS, null, NOW);
    expect(nights?.[0]).toEqual({ from: at(5, 21), to: at(6, 7) });
    expect(nights?.[1]).toEqual({ from: at(6, 21), to: at(7, 7) });
    expect(nightNow(nights, NOW)).toEqual({ from: at(6, 21), to: at(7, 7) });
    expect(nextOn(nights, NOW)).toBe(at(7, 21));
    expect(nights?.length).toBeGreaterThan(13);
  });

  it("within one day are that day's", () => {
    expect(nightsOf({ ...HOURS, from: 60, to: 120 }, null, NOW)?.[1]).toEqual({ from: at(6, 1), to: at(6, 2) });
  });

  it("follow the sun where the user is", () => {
    const nights = nightsOf({ ...HOURS, mode: "sun" }, LONDON, at(6, 12)) ?? [];
    expect(nights.length).toBeGreaterThan(10);
    // Winter in London: about 16 hours of dark, one after the other.
    for (const { from, to } of nights.slice(1, -1)) expect((to - from) / HOUR).toBeCloseTo(16, 0);
    nights.slice(1).forEach(({ from }, place) => {
      expect(from).toBeGreaterThan(nights[place]?.to ?? 0);
    });
  });

  it("near the poles are one long night, or none", () => {
    const north = { name: "Longyearbyen", latitude: 78.22, longitude: 15.65 };
    expect(nightsOf({ ...HOURS, mode: "sun" }, north, at(6, 12))).toHaveLength(1);
    expect(nightsOf({ ...HOURS, mode: "sun" }, north, new Date(2026, 5, 20, 12).getTime())).toEqual([]);
  });

  it("are none by hand, or before the city is known", () => {
    expect(nightsOf({ ...HOURS, mode: "hand" }, LONDON, NOW)).toBeNull();
    expect(nightsOf({ ...HOURS, mode: "sun" }, null, NOW)).toBeNull();
  });

  it("are not read back broken", () => {
    expect(eveningStore.read({ ...HOURS, from: 1440 })).toBeNull();
    expect(eveningStore.read({ ...HOURS, mode: "moon" })).toBeNull();
    expect(eveningStore.read(HOURS)).toEqual(HOURS);
  });
});

describe("Warm screen", () => {
  const show = (size: "S" | "M" | "L", evening: Evening, warm: Warm, core = coreWith()) =>
    render(<WarmWidget id={1} size={size} calendar={calendar} core={core} evening={evening} warm={warm} home={LONDON} now={NOW} />);
  const ON: Warm = { on: true, offAt: at(7, 7) };
  const OFF: Warm = { on: false, offAt: null };

  it("says until when it is on, and when it comes on", () => {
    show("S", HOURS, ON);
    expect(screen.getByText("Until 07:00")).toBeTruthy();
    cleanup();
    show("S", HOURS, OFF);
    expect(screen.getByText("On at 21:00")).toBeTruthy();
    cleanup();
    show("M", HOURS, ON);
    expect(screen.getByText("Warmer until 07:00")).toBeTruthy();
    expect(screen.getByText("21:00 to 07:00")).toBeTruthy();
    cleanup();
    show("M", { ...HOURS, mode: "hand" }, OFF);
    expect(screen.getByText("Until you turn it on")).toBeTruthy();
  });

  it("turns on and off at once", () => {
    const setWarm = vi.fn();
    show("S", HOURS, OFF, coreWith({ setWarm }));
    fireEvent.click(screen.getByRole("switch", { name: "Warm screen" }));
    expect(setWarm).toHaveBeenCalledWith(true);
    expect(screen.getByText("On")).toBeTruthy();
  });

  it("leads to Windows' Night light", () => {
    const openSettings = vi.fn();
    show("L", HOURS, ON, coreWith({ openSettings }));
    fireEvent.click(screen.getByRole("button", { name: "Windows Night light settings" }));
    expect(openSettings).toHaveBeenCalledWith("nightLight");
  });

  it("tells the core of its nights and strength, and lets go when it is removed", () => {
    const setEvening = vi.fn<NonNullable<LocalCore["setEvening"]>>(() => Promise.resolve());
    const setWarmStrength = vi.fn();
    const { unmount } = render(<WarmWidget id={4} size="L" calendar={calendar} core={coreWith({ setEvening, setWarmStrength })} warm={OFF} now={NOW} />);
    expect(setEvening.mock.lastCall?.[0]).toBe(4);
    expect(setEvening.mock.lastCall?.[1]?.[1]).toEqual({ from: at(6, 21), to: at(7, 7) });
    expect(setWarmStrength).toHaveBeenLastCalledWith(40);
    fireEvent.keyDown(screen.getByRole("slider", { name: "Strength" }), { key: "End" });
    expect(setWarmStrength).toHaveBeenLastCalledWith(100);
    fireEvent.click(screen.getByText("By hand"));
    expect(setEvening).toHaveBeenLastCalledWith(4, null);
    fireEvent.click(screen.getByText("Set hours"));
    unmount();
    expect(setEvening).toHaveBeenLastCalledWith(4, null);
  });

  it("says its hours as every other time, not as the browser's field does (KD-251)", () => {
    render(<WarmWidget id={1} size="L" calendar={{ ...calendar, locale: "en-US", hour12: true }} core={coreWith()} warm={OFF} now={NOW} />);
    const said = screen.getByLabelText("Turn on").parentElement?.textContent.replace(/\s/g, " ");
    expect(said).toBe("Turn on9:00 PM");
  });

  it("takes a new hour once the field is left", () => {
    render(<WarmWidget id={1} size="L" calendar={calendar} core={coreWith()} warm={OFF} now={NOW} />);
    const field = screen.getByLabelText("Turn on");
    fireEvent.change(field, { target: { value: "22:30" } });
    expect(load(eveningStore, 0).from).toBe(21 * 60);
    fireEvent.blur(field);
    expect(load(eveningStore, 0).from).toBe(22 * 60 + 30);
    // Emptied, it goes back.
    fireEvent.change(field, { target: { value: "" } });
    fireEvent.blur(field);
    expect(load(eveningStore, 0).from).toBe(22 * 60 + 30);
  });

  it("asks for a city before it can follow the sun", () => {
    save(eveningStore, 0, { ...HOURS, mode: "sun" });
    render(<WarmWidget id={1} size="L" calendar={calendar} core={coreWith()} warm={OFF} now={NOW} />);
    fireEvent.click(screen.getByRole("button", { name: "Set city" }));
    expect(screen.getByPlaceholderText("Search for a city")).toBeTruthy();
  });
});

describe("Uptime", () => {
  const since = NOW - 3 * DAY - 6 * HOUR - 15 * MINUTE;
  const on: Stretch[] = [
    { from: at(2, 20), to: at(3, 2) },
    { from: at(3, 8), to: at(3, 21) },
    { from: at(6, 20), to: NOW },
  ];
  const UPTIME: Uptime = { since, restart: true, history: { sleeps: 4, on } };

  it("writes the time without the parts that are nothing", () => {
    expect(wholeSpan(NOW - since)).toBe("3d 6h 15m");
    expect(wholeSpan(3 * DAY)).toBe("3d");
    expect(wholeSpan(3 * DAY + 15 * MINUTE)).toBe("3d 15m");
    expect(wholeSpan(40 * MINUTE)).toBe("40 min");
    expect(hoursText(12.6 * HOUR)).toBe("13h");
    expect(hoursText(40 * MINUTE)).toBe("40 min");
  });

  it("says since when, by weekday while that is clear", () => {
    expect(sinceText(calendar, at(6, 9, 12), NOW)).toBe("Since 09:12");
    expect(sinceText(calendar, since, NOW)).toBe("Since Thu 15:12");
    expect(sinceText(calendar, NOW - 7 * DAY, NOW)).toBe("Since 29 Nov");
    expect(sinceText(calendar, NOW - 400 * DAY, NOW)).toBe("Since 1 Nov 2025");
  });

  it("sets a span too long for S smaller", () => {
    const digits = (days: number) => {
      const { container, unmount } = render(<UptimeWidget size="S" calendar={calendar} core={coreWith()} uptime={{ ...UPTIME, since: NOW - days * DAY - 23 * HOUR }} now={NOW} />);
      const look = container.querySelector(".kl-digits")?.className;
      unmount();
      return look;
    };
    expect(digits(3)).toContain("kd-w-display-l");
    expect(digits(1234)).toContain("kd-w-display-m");
  });

  it("splits the hours on at midnight", () => {
    const days = week(on, NOW);
    expect(days).toHaveLength(7);
    expect(days.map((day) => day.on / HOUR)).toEqual([0, 0, 4, 15, 0, 0, 1.45]);
  });

  it("shows the week in L, and opens Windows Update when a restart waits", () => {
    const openSettings = vi.fn();
    render(<UptimeWidget size="L" calendar={calendar} core={coreWith({ openSettings })} uptime={UPTIME} now={NOW} />);
    expect(screen.getByText("Since Thursday 3 December, 15:12")).toBeTruthy();
    expect(screen.getAllByRole("listitem")).toHaveLength(7);
    expect(screen.getByText("Thursday, 15h")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Restart pending" }));
    expect(openSettings).toHaveBeenCalledWith("windowsUpdate");
  });

  it("says so when Windows' log can't be read", () => {
    render(<UptimeWidget size="M" calendar={calendar} core={coreWith()} uptime={{ ...UPTIME, restart: false, history: null }} now={NOW} />);
    expect(screen.getByText("Not known")).toBeTruthy();
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("reads the log only for the sizes that show it", async () => {
    const readUptime = vi.fn(() => Promise.resolve(UPTIME));
    const core = coreWith({ readUptime });
    const { rerender } = render(<UptimeWidget size="S" calendar={calendar} core={core} now={NOW} />);
    await act(async () => Promise.resolve());
    expect(screen.getByText("3d 6h")).toBeTruthy();
    expect(readUptime.mock.calls).toEqual([[false]]);
    rerender(<UptimeWidget size="M" calendar={calendar} core={core} now={NOW} />);
    await act(async () => Promise.resolve());
    expect(readUptime.mock.calls).toEqual([[false], [true]]);
  });
});

describe("the tiles", () => {
  const tile = async (kind: "brightness" | "warmScreen" | "uptime", core: LocalCore) => {
    render(
      <LocalTile
        kind={kind}
        id={1}
        calendar={calendar}
        core={core}
        now={NOW}
        frame={({ label, onPress, children }) => (
          <button type="button" aria-label={label} onClick={onPress}>
            {children}
          </button>
        )}
      />,
    );
    await act(async () => Promise.resolve());
    return screen.getByRole("button");
  };

  it("say what they show", async () => {
    const core = coreWith({ readScreens: () => Promise.resolve(TWO), readUptime: () => Promise.resolve({ since: NOW - 3 * DAY - 6 * HOUR, restart: false, history: null }) });
    expect((await tile("brightness", core)).getAttribute("aria-label")).toBe("Brightness, Built-in display, 70%");
    cleanup();
    expect((await tile("uptime", core)).textContent).toBe("3d 6h");
  });

  it("Warm screen's switches it", async () => {
    const setWarm = vi.fn();
    const button = await tile("warmScreen", coreWith({ setWarm, readWarm: () => Promise.resolve({ on: true, offAt: at(7, 7) }) }));
    expect(button.getAttribute("aria-label")).toBe("Warm screen on until 07:00. Turn off");
    fireEvent.click(button);
    expect(setWarm).toHaveBeenCalledWith(false);
    expect(button.textContent).toBe("Offat 21:00");
  });
});
