import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CalendarView, WeatherHour, WeatherView, WidgetSize } from "../../ipc/bindings";
import type { WeatherCore } from "../useWeather";
import type { Reading } from "./core";
import { NEW_YORK, hourFormatter, savePlace } from "../weather";
import { FORECAST_NOW, forecast } from "./fixtures/forecast";
import {
  beaufort,
  compass,
  level,
  nextRain,
  onGauge,
  pace,
  rainBars,
  sharedPlace,
  strongest,
  uvDay,
  week,
  wetDay,
} from "./forecast";
import { load, save } from "./keep";
import { quietOnlineCore } from "./quiet";
import { OnlineFace } from "./registry";
import { OnlineTile } from "./tiles";
import { forgetSpots } from "../local/spots";

const HOUR = 3_600_000;
const calendar = { locale: "en-GB", hour12: false } as CalendarView;
const KINDS = ["hourlyForecast", "fiveDayForecast", "uvIndex", "wind"] as const;
const SIZES: WidgetSize[] = ["S", "M", "L"];
type Kind = (typeof KINDS)[number];
const EVERY = KINDS.flatMap((kind) => SIZES.map((size) => [kind, size] as const));

const time = (date: Date) => `${String(date.getHours()).padStart(2, "0")}:00`;
const weekday = (date: Date) => new Intl.DateTimeFormat("en", { weekday: "long" }).format(date);
const changed = (change: Partial<WeatherHour>): WeatherView => ({
  ...forecast,
  hours: forecast.hours.map((hour) => ({ ...hour, ...change })),
});
const AMSTERDAM = { name: "Amsterdam", latitude: 52.37, longitude: 4.9 };
const NAIROBI = { name: "Nairobi", latitude: -1.28, longitude: 36.82 };

function fake(view: WeatherView | null = forecast, answer: Partial<Reading<WeatherView>> = {}) {
  const reading = {
    value: view,
    updatedMs: FORECAST_NOW,
    health: "good",
    nextMs: FORECAST_NOW + HOUR / 2,
    ...answer,
  } as const;
  const weather = {
    read: vi.fn<WeatherCore["read"]>(() => Promise.resolve(reading)),
    backOnline: vi.fn(() => Promise.resolve()),
    search: vi.fn<WeatherCore["search"]>(() => Promise.resolve([{ ...NAIROBI, country: "Kenya" }])),
    takeKeyboard: vi.fn(),
  };
  return { ...quietOnlineCore, weather };
}

const draw = (kind: Kind, size: WidgetSize, core = fake(), now = FORECAST_NOW, id = 7) =>
  render(<OnlineFace id={id} kind={kind} size={size} calendar={calendar} core={core} now={now} />);

beforeEach(() => {
  window.localStorage.clear();
  // Another widget's city, picked last.
  savePlace(30, NEW_YORK);
});

afterEach(cleanup);

describe("the widgets", () => {
  it.each([
    ["hourlyForecast", "S", "Drizzle from 02:00"],
    ["hourlyForecast", "M", "60%"],
    ["hourlyForecast", "L", "Peaks at 60% around 03:00"],
    ["fiveDayForecast", "S", "Rain Sunday, 60%"],
    ["fiveDayForecast", "M", "Wed"],
    ["fiveDayForecast", "L", "Coldest on Wednesday, 43°"],
    ["uvIndex", "S", "Peaks at 2 around 12:00"],
    ["uvIndex", "M", "Low right now"],
    ["uvIndex", "L", "Stays low all day tomorrow, peak 2"],
    ["wind", "S", "NW, gusts 15 mph"],
    ["wind", "M", "Gusts up to 15 mph"],
    ["wind", "L", "Gentle breeze"],
  ] as const)("%s at %s says %s", async (kind, size, words) => {
    draw(kind, size);
    expect(await screen.findByText(words)).toBeTruthy();
  });

  it("reads each of the next days as a phrase", async () => {
    draw("fiveDayForecast", "L");
    const days = await screen.findAllByRole("listitem");
    expect(days.map((day) => day.getAttribute("aria-label"))).toEqual([
      "Today, partly cloudy, 20% chance of rain, 60° to 64°",
      "Sun, partly cloudy, 60% chance of rain, 54° to 66°",
      "Mon, cloudy, 20% chance of rain, 49° to 58°",
      "Tue, showers, 60% chance of rain, 45° to 54°",
      "Wed, clear, 43° to 51°",
      "Thu, clear, 44° to 52°",
    ]);
  });

  it.each(KINDS)("%s credits MET Norway at L", async (kind) => {
    draw(kind, "L");
    expect(await screen.findByText("Weather: MET Norway")).toBeTruthy();
  });

  it.each(EVERY)("%s at %s says when the weather isn't reached", async (kind, size) => {
    draw(kind, size, fake(null, { updatedMs: 0, health: "offline" }));
    expect(await screen.findByText("Can’t reach MET Norway. Trying again soon.")).toBeTruthy();
  });

  it.each(EVERY)("%s at %s says how old an old forecast is", async (kind, size) => {
    draw(kind, size, fake(), FORECAST_NOW + 2 * HOUR);
    expect(await screen.findByText("2 h old")).toBeTruthy();
    cleanup();
    draw(kind, size, fake(forecast, { health: "offline" }), FORECAST_NOW + 2 * HOUR);
    expect(await screen.findByText("No answer, 2 h old")).toBeTruthy();
  });

  it("does without gusts, which MET seldom gives outside the Nordics", async () => {
    const core = fake(changed({ gust: null }));
    draw("wind", "M", core);
    expect(await screen.findByText("Up to 8 mph today")).toBeTruthy();
    cleanup();
    draw("wind", "L", core);
    expect(await screen.findByText("Most today")).toBeTruthy();
  });

  it("points nowhere when it is calm", async () => {
    const { container } = draw("wind", "M", fake(changed({ wind: 0.1 })));
    expect(await screen.findByText("Calm")).toBeTruthy();
    expect(container.querySelector(".kd-on-dial-arrow")).toBeNull();
  });

  it("says when MET leaves the UV index or the wind out", async () => {
    draw("uvIndex", "M", fake(changed({ uv: null })));
    expect(await screen.findByText("MET Norway has no UV index here right now.")).toBeTruthy();
    draw("wind", "S", fake(changed({ wind: null })));
    expect(await screen.findByText("MET Norway has no wind forecast here right now.")).toBeTruthy();
  });
});

describe("the city", () => {
  it("is searched for behind the heading, and kept", async () => {
    const core = fake();
    draw("wind", "L", core);
    // The heading is drawn anew with the first reading.
    await screen.findByText("Gentle breeze");
    fireEvent.click(await screen.findByRole("button", { name: "Wind, New York. Choose another city" }));
    expect(core.weather.takeKeyboard).toHaveBeenCalled();
    fireEvent.change(screen.getByLabelText("Search for a city"), { target: { value: "nai" } });
    fireEvent.click(await screen.findByText("Nairobi"));
    expect(await screen.findByText("Wind, Nairobi")).toBeTruthy();
    expect(core.weather.read).toHaveBeenLastCalledWith(NAIROBI.latitude, NAIROBI.longitude);
    expect(load(7, (value): value is unknown => value !== null)).toMatchObject({ name: "Nairobi" });
  });

  it("follows the other weather widgets until one is picked here", async () => {
    draw("hourlyForecast", "M");
    expect(await screen.findByText("New York")).toBeTruthy();
    act(() => {
      savePlace(3, AMSTERDAM);
    });
    expect(await screen.findByText("Amsterdam")).toBeTruthy();
    act(() => {
      save(7, NAIROBI);
      savePlace(3, NEW_YORK);
    });
    expect(await screen.findByText("Nairobi")).toBeTruthy();
  });

  it("comes from the oldest widget that has one", () => {
    expect(sharedPlace()).toEqual(NEW_YORK);
    save(9, NAIROBI);
    save(2, { owner: "fieldnote" });
    savePlace(4, AMSTERDAM);
    expect(sharedPlace()).toEqual(AMSTERDAM);
  });
});

describe("before a city is picked", () => {
  const zone = (timeZone: string) => {
    const options = { ...new Intl.DateTimeFormat("en-GB").resolvedOptions(), timeZone };
    vi.spyOn(Intl.DateTimeFormat.prototype, "resolvedOptions").mockReturnValue(options);
  };
  const tile = (core: ReturnType<typeof fake>) =>
    render(<OnlineTile kind="wind" id={7} calendar={calendar} core={core} now={FORECAST_NOW} frame={({ label, children }) => <div role="group" aria-label={label}>{children}</div>} />);

  beforeEach(() => {
    window.localStorage.clear();
    forgetSpots();
  });
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("shows the weather in the city the PC's time zone is named after", async () => {
    zone("Africa/Nairobi");
    const core = fake();
    draw("wind", "M", core);
    expect(await screen.findByRole("button", { name: "Wind, Nairobi. Choose another city" })).toBeTruthy();
    expect(core.weather.search).toHaveBeenCalledWith("Nairobi");
    // Asked for once the city's name is drawn, on a busy PC a moment later.
    await vi.waitFor(() => {
      expect(core.weather.read).toHaveBeenCalledWith(NAIROBI.latitude, NAIROBI.longitude);
    });
    expect(core.weather.read).toHaveBeenCalledTimes(1);
    cleanup();
    tile(core);
    expect(await screen.findByLabelText(/^Wind in Nairobi, /)).toBeTruthy();
  });

  it.each(EVERY)("%s at %s asks for one where the time zone names none, and asks nobody for weather", async (kind, size) => {
    zone("Etc/UTC");
    const core = fake();
    draw(kind, size, core);
    expect(await screen.findByText("Set your city to see the weather.")).toBeTruthy();
    expect(core.weather.read).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Set city" }));
    fireEvent.change(screen.getByLabelText("Search for a city"), { target: { value: "nai" } });
    fireEvent.click(await screen.findByText("Nairobi"));
    await vi.waitFor(() => {
      expect(core.weather.read).toHaveBeenCalledWith(NAIROBI.latitude, NAIROBI.longitude);
    });
  });

  it("asks for one where the city list doesn't have the time zone's", async () => {
    zone("Africa/Nairobi");
    const core = fake();
    core.weather.search.mockResolvedValue([]);
    draw("wind", "M", core);
    expect(await screen.findByRole("button", { name: "Set city" })).toBeTruthy();
  });

  it("says so on the tile", async () => {
    zone("Etc/UTC");
    tile(fake());
    expect((await screen.findByLabelText("Wind, set your city on the desktop widget")).textContent).toBe("No city yet");
  });

  it("keeps the picked one while what is kept can't be read", async () => {
    zone("Africa/Nairobi");
    save(7, AMSTERDAM);
    draw("wind", "M");
    const amsterdam = { name: "Wind, Amsterdam. Choose another city" };
    expect(await screen.findByRole("button", amsterdam)).toBeTruthy();
    vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("busy");
    });
    act(() => {
      window.dispatchEvent(new StorageEvent("storage"));
    });
    expect(screen.getByRole("button", amsterdam)).toBeTruthy();
  });
});

describe("the dock's tiles", () => {
  it.each([
    ["hourlyForecast", "New York at 22:00, 62°, Partly cloudy"],
    ["fiveDayForecast", "New York today, high 64°, low 60°"],
    ["uvIndex", "UV index in New York, 0, low"],
    ["wind", "Wind in New York, 8 mph from the northwest"],
  ] as const)("%s reads as %s", async (kind, label) => {
    render(
      <OnlineTile
        kind={kind}
        id={7}
        calendar={calendar}
        core={fake()}
        now={FORECAST_NOW}
        frame={(tile) => (
          <div role="group" aria-label={tile.label}>
            {tile.children}
          </div>
        )}
      />,
    );
    expect(await screen.findByRole("group", { name: label })).toBeTruthy();
  });
});

describe("the hours", () => {
  const when = (locale: string, hour12: boolean, minute = 0) =>
    hourFormatter({ locale, hour12 })(new Date(2026, 11, 5, 22, minute)).replace(/\s/g, " ");

  it("are short on a 12-hour clock, and keep minutes that say something", () => {
    expect(when("en-US", true)).toBe("10 PM");
    expect(when("en-US", true, 30)).toBe("10:30 PM");
    expect(when("en-GB", false)).toBe("22:00");
    expect(when("de-DE", false)).toBe("22:00");
  });
});

describe("rain", () => {
  it("keeps a day named in Arabic apart from the number after it", async () => {
    const arabic = { ...calendar, locale: "ar-EG" };
    render(<OnlineFace id={9} kind="fiveDayForecast" size="M" calendar={arabic} core={fake()} now={FORECAST_NOW} />);
    expect(await screen.findByText("Rain \u2068الأحد\u2069, 60%")).toBeTruthy();
  });

  it("says when it stops, and when there is none", () => {
    expect(nextRain(forecast, FORECAST_NOW + 5 * HOUR, time)).toBe("Drizzle until 05:00");
    expect(nextRain(changed({ rainMm: 0 }), FORECAST_NOW, time)).toBe("No rain in 12 hours");
    // The last hours of an old forecast say nothing about the ones after them.
    const end = (change: Partial<WeatherHour>) => ({ ...forecast, hours: changed(change).hours.slice(0, 4) });
    expect(nextRain(end({ rainMm: 0 }), FORECAST_NOW, time)).toBe("Rain not known");
    expect(nextRain(end({ rainMm: 1, symbol: "rain" }), FORECAST_NOW, time)).toBe("Rain for 4 hours");
    expect(nextRain(changed({ rainMm: 1, symbol: "heavyrain" }), FORECAST_NOW, time)).toBe("Rain for 12 hours");
    expect(nextRain(changed({ rainMm: 1, symbol: "cloudy", temperature: -4 }), FORECAST_NOW, time)).toBe(
      "Snow for 12 hours",
    );
  });

  it("shows how much falls where MET gives no chance", () => {
    const none = changed({ chance: null }).hours.slice(0, 12);
    expect(rainBars(none, time, "en")).toMatchObject({ label: "Rain", words: "Up to 0.3 mm around 02:00", peak: 5 });
    expect(rainBars(none.slice(0, 3), time, "en")).toMatchObject({ words: "None expected", peak: -1 });
  });

  it("keeps a dry night's bars low", () => {
    const { bars, words } = rainBars(changed({ chance: 4 }).hours.slice(0, 12), time, "en");
    expect(Math.max(...bars)).toBeLessThan(0.2);
    expect(words).toBe("Stays under 10%");
  });

  it("names the first wet day", () => {
    const ahead = week(forecast, FORECAST_NOW, 5);
    expect(ahead).toHaveLength(5);
    expect(wetDay(ahead.slice(2), FORECAST_NOW, weekday)).toBe("Showers Tuesday, 60%");
    expect(wetDay(ahead.slice(0, 1), FORECAST_NOW, weekday)).toBe("No rain today");
  });
});

describe("the sun", () => {
  it("has the World Health Organization's levels", () => {
    expect([0, 2.4, 2.6, 5.5, 8, 11].map((uv) => level(uv).word)).toEqual([
      "Low",
      "Low",
      "Moderate",
      "High",
      "Very high",
      "Extreme",
    ]);
    expect(onGauge(4.5)).toEqual({ part: 1, share: 0.5 });
    expect(onGauge(14)).toEqual({ part: 2, share: 1 });
  });

  it("looks at tomorrow once today's sun is spent, on the city's own day", () => {
    // Laid out for the PC's days, so ask as a city whose noon is the PC's.
    const here = -new Date(FORECAST_NOW).getTimezoneOffset() / 4;
    const evening = uvDay(forecast, FORECAST_NOW, here, weekday);
    expect(evening).toMatchObject({ name: "Tomorrow", peak: 2, strong: null });
    expect(evening?.hours.map(({ ms }) => new Date(ms).getHours())).toEqual([8, 9, 10, 11, 12, 13, 14, 15, 16]);
    const morning = uvDay(changed({}), FORECAST_NOW + 14 * HOUR, here, weekday);
    expect(morning).toMatchObject({ name: "Today", peak: 2 });
  });

  it("says when protection is advised", () => {
    const here = -new Date(FORECAST_NOW).getTimezoneOffset() / 4;
    const strong = { ...forecast, hours: forecast.hours.map((hour) => ({ ...hour, uv: (hour.uv ?? 0) * 3 })) };
    const day = uvDay(strong, FORECAST_NOW, here, weekday);
    expect([day?.strong?.from, day?.strong?.to].map((ms) => new Date(ms ?? 0).getHours())).toEqual([9, 15]);
  });
});

describe("the wind", () => {
  it("has eight points", () => {
    expect([0, 22, 23, 315, 338, 359].map((from) => compass(from).short)).toEqual(["N", "N", "NE", "NW", "N", "N"]);
  });

  it("has Beaufort's words", () => {
    expect([0, 3.6, 17.2, 40].map(beaufort)).toEqual(["Calm", "Gentle breeze", "Gale", "Hurricane"]);
  });

  it("comes in the user's unit", () => {
    expect([pace(3.6, true), pace(3.6, false)]).toEqual([8, 13]);
  });

  it("finds a day's strongest", () => {
    expect(strongest(forecast, FORECAST_NOW, 1)).toBe(5.4);
    expect(strongest(forecast, FORECAST_NOW, 9)).toBeNull();
  });
});

describe("an answer with something missing", () => {
  it.each(EVERY)("%s at %s makes up nothing", async (kind, size) => {
    const bare = { chance: null, rainMm: null, wind: null, gust: null, windFrom: null, uv: null, feels: null };
    const view = { ...changed({ ...bare, symbol: "duststorm" }), blocks: [] };
    const { container } = draw(kind, size, fake(view));
    await screen.findByRole("button", { name: /Choose another city/ });
    await screen.findAllByText(/./);
    expect(container.textContent).not.toMatch(/\d+%| 0 (?:mm|mph)|None expected|No rain|NaN|undefined|null/);
  });

  it("names the first wet day where MET gives no chance", () => {
    const none = { ...changed({ chance: null, rainMm: null }), blocks: [] };
    expect(wetDay(week(none, FORECAST_NOW, 2), FORECAST_NOW, weekday)).toMatch(/^(?:Drizzle|Rain) Sunday$/);
  });
});
