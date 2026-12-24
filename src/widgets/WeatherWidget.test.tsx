import { act, fireEvent, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CalendarView, WeatherHour, WeatherView } from "../ipc/bindings";
import { WeatherWidget } from "./WeatherWidget";
import type { WeatherCore } from "./WeatherWidget";
import type { Reading } from "./online/core";
import {
  NEW_YORK,
  current,
  days,
  degrees,
  loadPlace,
  prune,
  rainLine,
  savePlace,
  sky,
  today,
  upcoming,
} from "./weather";

const gb: CalendarView = {
  locale: "en-GB",
  firstDay: 0,
  firstWeek: 2,
  hour12: false,
};
const HOUR = 3_600_000;
// Sunday 20 December 2026, 21:30 on the PC's clock.
const now = new Date(2026, 11, 20, 21, 30).getTime();
const nine = new Date(2026, 11, 20, 21, 0).getTime();
const time = (date: Date) =>
  `${String(date.getHours()).padStart(2, "0")}:${String(date.getMinutes()).padStart(2, "0")}`;

function hour(
  at: number,
  temperature: number,
  symbol: string,
  rainMm = 0,
  chance: number | null = 5,
): WeatherHour {
  return {
    timeMs: at,
    temperature,
    feels: temperature - 1.5,
    symbol,
    rainMm,
    chance,
    wind: null,
    gust: null,
    windFrom: null,
    uv: null,
  };
}

// Figma 62:105 in °C: 18° now and partly cloudy, drizzle from 02:00 to 04:00.
const view: WeatherView = {
  fahrenheit: false,
  mph: false,
  hours: [
    hour(nine, 17.8, "partlycloudy_night"),
    hour(nine + HOUR, 16.7, "partlycloudy_night"),
    hour(nine + 2 * HOUR, 15.6, "partlycloudy_night"),
    hour(nine + 3 * HOUR, 15, "partlycloudy_night"),
    hour(nine + 4 * HOUR, 13.9, "partlycloudy_night"),
    hour(nine + 5 * HOUR, 13.3, "lightrain", 0.2, 40),
    hour(nine + 6 * HOUR, 12.8, "lightrain", 0.4, 60),
    hour(nine + 7 * HOUR, 12.2, "cloudy", 0, 10),
    ...Array.from({ length: 40 }, (_, at) =>
      hour(nine + (8 + at) * HOUR, 14 + (at % 12) / 2, "cloudy"),
    ),
  ],
  blocks: [0, 6, 12, 18].flatMap((offset) => [
    {
      timeMs: new Date(2026, 11, 23, offset).getTime(),
      min: 7,
      max: 12,
      symbol: "rainshowers_day",
      chance: 30,
    },
  ]),
};

function fakeCore(answer: Partial<Reading<WeatherView>> = {}): WeatherCore {
  const reading = { value: view, updatedMs: now, health: "good", nextMs: now + HOUR / 2, ...answer } as const;
  return {
    takeKeyboard: vi.fn(),
    backOnline: vi.fn(() => Promise.resolve()),
    read: vi.fn(() => Promise.resolve(reading)),
    search: vi.fn(() =>
      Promise.resolve([
        {
          name: "Nairobi",
          country: "Kenya",
          latitude: -1.2833,
          longitude: 36.8167,
        },
        {
          name: "Nairobi West",
          country: "Kenya",
          latitude: -1.3,
          longitude: 36.82,
        },
      ]),
    ),
  };
}

async function settled() {
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
    await Promise.resolve();
  });
}

afterEach(() => {
  window.localStorage.clear();
});

describe("Weather readings", () => {
  it("names MET's skies, by day and night", () => {
    expect(sky("partlycloudy_night")).toEqual({
      icon: "cloud-moon",
      words: "Partly cloudy",
    });
    expect(sky("partlycloudy_day").icon).toBe("cloud-sun");
    expect(sky("clearsky_day")).toEqual({ icon: "sun", words: "Clear" });
    expect(sky("clearsky_night").icon).toBe("moon");
    expect(sky("lightrain")).toEqual({
      icon: "cloud-drizzle",
      words: "Light rain",
    });
    expect(sky("rainshowers_day")).toEqual({
      icon: "cloud-sun-rain",
      words: "Showers",
    });
    expect(sky("heavyrainandthunder").icon).toBe("cloud-lightning");
    expect(sky("lightsnowshowers_night")).toEqual({
      icon: "cloud-snow",
      words: "Snow showers",
    });
    expect(sky("fog").icon).toBe("cloud-fog");
    expect(sky("cloudy").words).toBe("Cloudy");
    // A word MET has never used.
    for (const symbol of ["", "duststorm_day", "clear"])
      expect(sky(symbol)).toEqual({ icon: "temperature", words: "Sky not known" });
  });

  it("shows whole degrees in the region's unit", () => {
    expect(degrees(17.8, false)).toBe("18°");
    expect(degrees(17.8, true)).toBe("64°");
    expect(degrees(-0.4, false)).toBe("0°");
  });

  it("finds this hour, the hours ahead, today and the days ahead", () => {
    expect(current(view, now)?.temperature).toBe(17.8);
    expect(
      upcoming(view, now, 4).map((next) => time(new Date(next.timeMs ?? 0))),
    ).toEqual(["22:00", "23:00", "00:00", "01:00"]);
    expect(today(view, now)).toMatchObject({ min: 15.6, max: 17.8 });
    const ahead = days(view, now, 3);
    expect(ahead.map((day) => new Date(day.start).getDate())).toEqual([
      21, 22, 23,
    ]);
    expect(ahead[2]).toMatchObject({
      min: 7,
      max: 12,
      symbol: "rainshowers_day",
      chance: 30,
    });
  });

  it("says when the next rain comes", () => {
    expect(rainLine(view, now, time)).toBe(
      "Light rain 02:00 to 04:00, 60% at 03:00",
    );
    const dry = {
      ...view,
      hours: view.hours.map((one) => ({ ...one, rainMm: 0 })),
    };
    expect(rainLine(dry, now, time)).toBe("No rain in the next 12 hours");
  });

  it("keeps each widget's city", () => {
    expect(loadPlace(4)).toBeNull();
    savePlace(4, { name: "Nairobi", latitude: -1.2833, longitude: 36.8167 });
    expect(loadPlace(4)?.name).toBe("Nairobi");
    window.localStorage.setItem(
      "kaleo.weather.5",
      '{"name":"Nowhere","latitude":300,"longitude":0}',
    );
    expect(loadPlace(5)).toBeNull();
    prune([5]);
    expect(loadPlace(4)).toBeNull();
  });
});

describe("Weather widget", () => {
  beforeEach(() => {
    // Another widget's city, picked last.
    savePlace(30, NEW_YORK);
  });

  it("S: the temperature, the sky and today's high and low", async () => {
    const { getByText, container } = render(
      <WeatherWidget
        id={1}
        size="S"
        calendar={gb}
        core={fakeCore()}
        now={now}
      />,
    );
    await settled();
    expect(getByText("New York")).toBeTruthy();
    expect(getByText("18°")).toBeTruthy();
    expect(getByText("Partly cloudy")).toBeTruthy();
    expect(container.querySelector(".kd-weather-hl")?.textContent).toBe(
      "H 18°  L 16°",
    );
  });

  it("M: the next four hours", async () => {
    const { getByText, queryByText } = render(
      <WeatherWidget
        id={1}
        size="M"
        calendar={gb}
        core={fakeCore()}
        now={now}
      />,
    );
    await settled();
    for (const label of ["22:00", "23:00", "00:00", "01:00"])
      expect(getByText(label)).toBeTruthy();
    expect(queryByText("02:00")).toBeNull();
  });

  it("L: feels-like, rain, three days, the next rain and MET's credit", async () => {
    const { getByText } = render(
      <WeatherWidget
        id={1}
        size="L"
        calendar={gb}
        core={fakeCore()}
        now={now}
      />,
    );
    await settled();
    expect(getByText("Feels 16°")).toBeTruthy();
    expect(getByText("Rain 5%")).toBeTruthy();
    expect(getByText("Now")).toBeTruthy();
    expect(getByText("Mon")).toBeTruthy();
    expect(getByText("Wed")).toBeTruthy();
    expect(getByText("Light rain 02:00 to 04:00, 60% at 03:00")).toBeTruthy();
    expect(getByText("Weather: MET Norway")).toBeTruthy();
  });

  it("°F where the region measures in US units", async () => {
    const { getByText } = render(
      <WeatherWidget
        id={1}
        size="S"
        calendar={gb}
        core={fakeCore({ value: { ...view, fahrenheit: true } })}
        now={now}
      />,
    );
    await settled();
    expect(getByText("64°")).toBeTruthy();
  });

  it("reads the weather for its city, and says so while it waits", async () => {
    const core = fakeCore({ value: null, updatedMs: 0, health: "offline" });
    const { getByText } = render(
      <WeatherWidget id={2} size="M" calendar={gb} core={core} now={now} />,
    );
    expect(getByText("Reading the weather")).toBeTruthy();
    expect(core.read).toHaveBeenCalledWith(40.7143, -74.006);
    await settled();
    expect(getByText("Can’t reach MET Norway. Trying again soon.")).toBeTruthy();
  });

  it.each(["S", "M", "L"] as const)("%s: says why there is no weather", async (size) => {
    const says = async (answer: Partial<Reading<WeatherView>>) => {
      const { getByRole, unmount } = render(
        <WeatherWidget id={2} size={size} calendar={gb} core={fakeCore(answer)} now={now} />,
      );
      await settled();
      const words = getByRole("status").textContent;
      unmount();
      return words;
    };
    const none = { value: null, updatedMs: 0 };
    expect(await says({ ...none, health: "refused" })).toBe("MET Norway had a problem. Trying again soon.");
    expect(await says({ ...none, health: "limited" })).toBe("MET Norway asked us to slow down. Trying again later.");
    expect(await says({ ...none, health: "offline", clockWrong: true })).toBe(
      "Set this PC's clock right to reach MET Norway.",
    );
    expect(await says({ value: { ...view, hours: [] }, clockWrong: true })).toBe(
      "This PC's clock is wrong, so there is no hour to show.",
    );
  });

  it.each(["S", "M", "L"] as const)("%s: an old forecast stays, with why and how old", async (size) => {
    const says = async (words: string, answer: Partial<Reading<WeatherView>>) => {
      const { getByText, getAllByText, unmount } = render(
        <WeatherWidget id={2} size={size} calendar={gb} core={fakeCore(answer)} now={now} />,
      );
      await settled();
      expect(getByText(words)).toBeTruthy();
      expect(getAllByText("18°").length).toBeGreaterThan(0);
      unmount();
    };
    const old = { updatedMs: now - 2 * HOUR };
    await says("No answer, 2 h old", { ...old, health: "offline" });
    await says("No answer, 2 h old", { ...old, health: "refused" });
    await says("On hold, 2 h old", { ...old, health: "limited" });
    // Nothing failed yet, but nobody answered since it ran out.
    await says("2 h old", { ...old, nextMs: now - HOUR });
    await says("PC clock is wrong", { clockWrong: true });
  });

  it("chooses another city from the search, and keeps it", async () => {
    const core = fakeCore();
    const { getByRole, getByText, findByText } = render(
      <WeatherWidget
        id={3}
        size="L"
        calendar={gb}
        core={core}
        now={now}
      />,
    );
    await settled();
    fireEvent.click(
      getByRole("button", { name: "New York. Choose another city" }),
    );
    fireEvent.change(getByRole("textbox", { name: "Search for a city" }), {
      target: { value: "nairo" },
    });
    expect(await findByText("Nairobi West")).toBeTruthy();
    expect(core.search).toHaveBeenCalledWith("nairo");
    fireEvent.click(getByText("Nairobi"));
    expect(getByText("Nairobi")).toBeTruthy();
    expect(loadPlace(3)?.latitude).toBe(-1.2833);
  });

  it("Escape leaves the search without a change", async () => {
    const { getByRole, getByText } = render(
      <WeatherWidget
        id={3}
        size="M"
        calendar={gb}
        core={fakeCore()}
        now={now}
      />,
    );
    await settled();
    fireEvent.click(
      getByRole("button", { name: "New York. Choose another city" }),
    );
    fireEvent.keyDown(getByRole("textbox", { name: "Search for a city" }), {
      key: "Escape",
    });
    expect(getByText("New York")).toBeTruthy();
    expect(loadPlace(3)).toBeNull();
  });
});

describe("an answer with something missing", () => {
  const large = async (change: Partial<WeatherHour>, reading: Partial<Reading<WeatherView>> = {}, at = now) => {
    const value = { ...view, hours: view.hours.map((hour) => ({ ...hour, ...change })), blocks: [] };
    const core: WeatherCore = {
      read: () =>
        Promise.resolve({ value, updatedMs: now, health: "good", nextMs: Date.now() + HOUR, ...reading } as Reading<WeatherView>),
      backOnline: () => Promise.resolve(),
      search: () => Promise.resolve([]),
      takeKeyboard: () => undefined,
    };
    savePlace(3, NEW_YORK);
    const { container } = render(<WeatherWidget id={3} size="L" calendar={gb} core={core} now={at} />);
    await act(async () => {
      await Promise.resolve();
      await Promise.resolve();
    });
    return container.textContent;
  };

  it("tells how much rain falls where MET gives no chance of it, never 0%", async () => {
    expect(await large({ chance: null, rainMm: 0.4 })).toContain("Rain 1.2 mm");
    expect(await large({ chance: null, rainMm: 0 })).toContain("Rain 0 mm");
    expect(await large({ chance: 40 })).toContain("Rain 40%");
  });

  it("leaves out what MET doesn't say", async () => {
    const none = await large({ chance: null, rainMm: null, feels: null, symbol: "duststorm" });
    expect(none).not.toMatch(/Rain \d|Feels|Clear|No rain/);
    expect(none).toContain("18°");
    expect(none).toContain("Sky not known");
  });

  it("dates an old forecast, and shows no hour of a later day as now", async () => {
    const made = { health: "old", updatedMs: now - 73 * HOUR } as const;
    expect(await large({}, made)).toContain("3 d old");
    expect(await large({}, made, now + 72 * HOUR)).toContain("MET Norway sent old data. Trying again soon.");
    expect(await large({}, {}, now - 5 * HOUR)).not.toContain("18°");
  });

  it("goes by the sky where MET gives no amount", () => {
    const wet = { ...view, hours: view.hours.map((hour) => ({ ...hour, rainMm: null, chance: null })) };
    expect(rainLine(wet, now, time)).toBe("Light rain 02:00 to 04:00");
  });
});
