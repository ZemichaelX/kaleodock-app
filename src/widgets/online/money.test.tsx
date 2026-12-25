import { letters } from "../local/figure";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CalendarView, CurrencyRates, WidgetSize } from "../../ipc/bindings";
import file from "./fixtures/rates.json";
import { load, save } from "./keep";
import {
  RATES_PAGE,
  amountText,
  asOf,
  briefRate,
  dayText,
  quoteText,
  codesOf,
  firstMoney,
  isMoney,
  lately,
  moved,
  pairOf,
  percent,
  put,
  rateText,
  settle,
} from "./money";
import type { Money, RatesReading } from "./money";
import { quietOnlineCore } from "./quiet";
import { OnlineFace } from "./registry";
import { typedAmount } from "./useMoney";
import { OnlineTile } from "./tiles";

const EN = ["en-US"];
const HOUR = 3_600_000;
const reading = file as RatesReading;
const rates = file.value satisfies CurrencyRates;
const NOW = file.updatedMs;
const calendar = { locale: "en-US", hour12: false } as CalendarView;
const KINDS = ["exchangeRates", "currencyConverter"] as const;
const SIZES: WidgetSize[] = ["S", "M", "L"];
const EVERY = KINDS.flatMap((kind) => SIZES.map((size) => [kind, size] as const));
const START: Money = { text: "100", from: "USD", to: ["EUR", "GBP", "JPY", "CAD", "CHF"] };

function fake(answer: RatesReading = reading) {
  const money = {
    rates: vi.fn(() => Promise.resolve({ ...answer, nextMs: Date.now() + HOUR })),
    backOnline: vi.fn(() => Promise.resolve()),
    open: vi.fn(),
  };
  return { ...quietOnlineCore, money, takeKeyboard: vi.fn() };
}

const draw = (kind: (typeof KINDS)[number], size: WidgetSize, core = fake(), now = NOW) =>
  render(<OnlineFace id={7} kind={kind} size={size} calendar={calendar} core={core} now={now} />);

beforeEach(() => {
  window.localStorage.clear();
});

afterEach(cleanup);

describe("the widgets", () => {
  it.each([
    ["exchangeRates", "S", "0.8640"],
    ["exchangeRates", "S", "USD to EUR"],
    ["exchangeRates", "S", "ECB Fri"],
    ["exchangeRates", "M", "153.20"],
    ["exchangeRates", "M", "ECB, Friday"],
    ["exchangeRates", "L", "15,320"],
    ["exchangeRates", "L", "EUR over 30 days"],
    ["exchangeRates", "L", "Rates free at ecb.europa.eu"],
    ["currencyConverter", "S", "86.40"],
    ["currencyConverter", "S", "1 USD = 0.864 EUR"],
    ["currencyConverter", "M", "Also 74.10 GBP, 15,320 JPY"],
    ["currencyConverter", "L", "Japanese Yen"],
    ["currencyConverter", "L", "European Central Bank rates, free at ecb.europa.eu"],
  ] as const)("%s at %s says %s", async (kind, size, words) => {
    draw(kind, size);
    expect(await screen.findByText(words)).toBeTruthy();
  });

  it.each(EVERY)("%s at %s says where the rates are free, and who made them", async (kind, size) => {
    const { container } = draw(kind, size);
    await screen.findAllByText(/EUR/);
    expect(container.querySelector('[title*="European Central Bank"][title*="Free at ecb.europa.eu"]')).not.toBeNull();
  });

  it.each(EVERY)("%s at %s names the ECB, online or not, and opens its page of the rates", async (kind, size) => {
    for (const health of ["good", "offline"] as const) {
      const core = fake({ ...reading, health });
      draw(kind, size, core);
      const credits = await screen.findAllByRole("button", { name: /Opens the European Central Bank's page/ });
      expect(credits.map((credit) => credit.textContent).join()).toContain("ECB");
      credits.forEach((credit) => fireEvent.click(credit));
      expect(core.money.open).toHaveBeenCalledWith(RATES_PAGE);
      cleanup();
    }
  });

  it.each(EVERY)("%s at %s says what is wrong when there are no rates yet", async (kind, size) => {
    draw(kind, size, fake({ ...reading, value: null, health: "offline" }));
    expect(await screen.findByText("Can’t reach the ECB. Trying again soon.")).toBeTruthy();
    cleanup();
    draw(kind, size, fake({ ...reading, value: null, health: "limited" }));
    expect(await screen.findByText("The ECB asked us to slow down. Trying again later.")).toBeTruthy();
  });

  it("keeps the last rates offline, and says of when they are", async () => {
    draw("exchangeRates", "M", fake({ ...reading, health: "offline" }), NOW + 24 * HOUR);
    expect(await screen.findByText("ECB, Friday, offline")).toBeTruthy();
    expect(screen.getByText("0.8640")).toBeTruthy();
  });

  it.each(["M", "L"] as const)("a rate's row at %s says its day's change to Narrator", async (size) => {
    const { container } = draw("exchangeRates", size);
    await screen.findByLabelText(/^Euro, /);
    const rows = [...container.querySelectorAll(".kd-on-rate")];
    expect(rows).toHaveLength(size === "M" ? 3 : 5);
    for (const row of rows) {
      const [, figure, change] = [...row.children].map((part) => part.textContent);
      expect(change).toMatch(/^[+−]?\d+\.\d%$/);
      expect(row.getAttribute("aria-label")).toMatch(/\. Choose another currency$/);
      expect(row.getAttribute("aria-label")).toContain(`, ${figure ?? ""}, ${change ?? ""}. `);
    }
  });

  it("works out what is typed at once, and keeps it", async () => {
    const core = fake();
    draw("currencyConverter", "L", core);
    const field = await screen.findByLabelText("Amount in US Dollar");
    fireEvent.focus(field);
    expect(core.takeKeyboard).toHaveBeenCalled();
    fireEvent.change(field, { target: { value: "1,000 + 500" } });
    expect(screen.getByText("1,296.01")).toBeTruthy();
    fireEvent.change(field, { target: { value: "what" } });
    expect(screen.getAllByText("0.00")).toHaveLength(3);
    fireEvent.change(field, { target: { value: "20" } });
    expect(load(7, isMoney)?.text).toBe("20");
    expect(core.money.rates).toHaveBeenCalledTimes(1);
  });

  it("swaps the two currencies", async () => {
    draw("currencyConverter", "M");
    fireEvent.click(await screen.findByLabelText("Swap USD and EUR"));
    expect(screen.getByText("1 EUR = 1.157 USD")).toBeTruthy();
  });

  it("picks both currencies at S, behind the heading", async () => {
    draw("exchangeRates", "S");
    fireEvent.click(await screen.findByLabelText("Exchange rates, USD to EUR. Choose currencies"));
    fireEvent.click(screen.getByRole("option", { name: /SEK/ }));
    fireEvent.click(screen.getByLabelText("Exchange rates, SEK to EUR. Choose currencies"));
    fireEvent.click(screen.getByRole("radio", { name: "To" }));
    expect(screen.getByRole("option", { name: /EUR/ }).getAttribute("aria-selected")).toBe("true");
    fireEvent.click(screen.getByRole("option", { name: /NOK/ }));
    expect(screen.getByText("SEK to NOK")).toBeTruthy();
  });

  it("puts another currency in a row, and Escape leaves it", async () => {
    draw("exchangeRates", "L");
    fireEvent.click(await screen.findByLabelText(/^Canadian Dollar/));
    fireEvent.keyDown(screen.getByText("In place of CAD"), { key: "Escape" });
    fireEvent.click(screen.getByLabelText(/^Canadian Dollar/));
    fireEvent.click(screen.getByRole("option", { name: /THB/ }));
    expect(load(7, isMoney)?.to).toEqual(["EUR", "GBP", "JPY", "THB", "CHF"]);
  });

  it("the tile follows its widget in the other window", async () => {
    const tile = (kind: (typeof KINDS)[number]) => (
      <OnlineTile
        id={7}
        kind={kind}
        calendar={calendar}
        core={fake()}
        frame={({ label, children }) => <div aria-label={label}>{children}</div>}
        now={NOW}
      />
    );
    render(tile("currencyConverter"));
    expect(await screen.findByLabelText("100 US Dollar is 86.40 Euro")).toBeTruthy();
    save(7, put({ ...START, text: "2" }, 1, "GBP"));
    act(() => {
      window.dispatchEvent(new StorageEvent("storage", { key: "kaleo.online.7" }));
    });
    expect(screen.getByLabelText("2 US Dollar is 1.48 British Pound")).toBeTruthy();
    cleanup();
    render(tile("exchangeRates"));
    expect(await screen.findByLabelText(/^1 US Dollar is 0\.741 British Pound, −0\.\d%$/)).toBeTruthy();
  });
});

describe("an answer with something missing", () => {
  const cut = (days: number): RatesReading => ({
    ...reading,
    value: {
      days: rates.days.slice(-days),
      currencies: rates.currencies.map((one) => ({ ...one, perEuro: one.perEuro.slice(-days) })),
    },
  });

  it.each(EVERY)("%s at %s claims no change when there is one day only", async (kind, size) => {
    const { container } = draw(kind, size, fake(cut(1)));
    await screen.findAllByText(/^ECB|free at/);
    expect(container.textContent).not.toMatch(/\d%/);
  });

  it("says that it needs an update, and dates rates that are old", () => {
    expect(asOf({ ...reading, health: "changed" }, rates, NOW, EN, false)).toBe("ECB, Friday, update due");
    expect(asOf({ ...reading, health: "old" }, rates, NOW + 8 * 24 * HOUR, EN, false)).toBe("ECB, Dec 18");
    expect(asOf({ ...reading, health: "old" }, rates, NOW + 8 * 24 * HOUR, EN, true)).toBe("ECB Dec 18");
    // "18. Dez." has no room at S.
    expect(asOf({ ...reading, health: "old" }, rates, NOW + 8 * 24 * HOUR, ["de-DE"], true)).toBe("ECB 18.12.");
  });
});

describe("the sums", () => {
  it("works a pair out from what a euro buys", () => {
    expect(pairOf(rates, "USD", "EUR")?.rate).toBeCloseTo(0.864, 3);
    expect(pairOf(rates, "EUR", "USD")?.rate).toBe(1.1574);
    expect(pairOf(rates, "GBP", "JPY")?.rate).toBeCloseTo(206.75, 1);
    expect(pairOf(rates, "USD", "RUB")).toBeNull();
  });

  it("measures a change against the last day that had a rate", () => {
    const gaps: CurrencyRates = {
      days: ["2026-12-16", "2026-12-17", "2026-12-18"],
      currencies: [{ code: "USD", perEuro: [2, null, 2.2] }],
    };
    const pair = pairOf(gaps, "EUR", "USD");
    expect(pair?.change).toBeCloseTo(10);
    expect(pair?.days).toHaveLength(2);
    expect(moved([])).toBeNull();
  });

  it("says an older day in figures where its words are long", () => {
    // KD-175: "ECB 18. Dez." ran out of S.
    const old = Date.parse(rates.days.at(-1) ?? "") + 20 * 86_400_000;
    const short = (locale: string) => dayText(rates, old, [locale], true);
    const long = (locale: string) => dayText(rates, old, [locale], false);
    expect(short("en-GB")).toBe(long("en-GB"));
    for (const locale of ["de-DE", "zh-TW", "am-ET", "ar-EG"]) {
      expect(letters(short(locale))).toBeLessThan(letters(long(locale)));
      expect(short(locale)).not.toMatch(/\p{L}/u);
    }
  });

  it("goes back by days, not by rates", () => {
    const pair = pairOf(rates, "USD", "EUR");
    expect(pair && lately(pair, 7)).toHaveLength(6);
  });

  it("writes changes with their way, and none for nothing", () => {
    expect(percent(0.21, EN)).toEqual({ words: "+0.2%", tone: "up" });
    expect(percent(-0.1, EN)).toEqual({ words: "−0.1%", tone: "down" });
    expect(percent(-0.04, EN)).toEqual({ words: "0.0%", tone: undefined });
  });

  it("writes rates and amounts as long as they need to be", () => {
    expect([0.864, 153.2, 16712, 0.0000517].map((rate) => rateText(rate, EN))).toEqual(["0.8640", "153.20", "16,712", "0.0000517"]);
    expect([0.864, 153.2, 16712].map((rate) => briefRate(rate, EN))).toEqual(["0.864", "153.2", "16,712"]);
    expect(quoteText(0.864, "USD", "EUR", EN)).toBe("1 USD = 0.864 EUR");
    expect(quoteText(0.0000517, "IDR", "EUR", EN)).toBe("1 EUR = 19,342 IDR");
    // KD-175: "1 TRY = 0,02336 USD" ran out of S.
    expect(quoteText(0.02336, "TRY", "USD", ["tr-TR"])).toBe("1 USD = 42,81 TRY");
    expect(amountText(0, "USD", EN)).toBe("0.00");
    expect(amountText(1532.4, "JPY", EN)).toBe("1,532");
    expect(amountText(1532.4, "USD", EN)).toBe("1,532.40");
    expect(amountText(2.5e12, "IDR", EN)).toBe("2.5T");
    expect(amountText(1532.4, "EUR", ["de-DE"])).toBe("1.532,40");
  });

  it("reads an amount in the user's own marks", () => {
    expect(typedAmount("1.234,5", ["de-DE"])).toBe(1234.5);
    expect(typedAmount("-5", EN)).toBe(0);
    expect(typedAmount("", EN)).toBe(0);
  });

  it("starts with the user's own currency", () => {
    expect(firstMoney("en-US")).toEqual(START);
    expect(firstMoney("en-GB").from).toBe("GBP");
    expect(firstMoney("de-DE").to).toEqual(["USD", "GBP", "JPY", "CAD", "CHF"]);
    expect(firstMoney("not a locale").from).toBe("USD");
  });

  it("lists every currency once, and trades places", () => {
    expect(put(START, 0, "GBP")).toEqual({ ...START, from: "GBP", to: ["EUR", "USD", "JPY", "CAD", "CHF"] });
    const settled = settle({ ...START, from: "RUB", to: ["USD", "XXX", "GBP", "JPY", "CAD"] }, codesOf(rates));
    expect(new Set([settled.from, ...settled.to]).size).toBe(6);
    expect(settled.to[0]).toBe("USD");
    expect(settle(START, codesOf(rates))).toBe(START);
  });

  it("dates the rates by weekday for a week, then by the date", () => {
    expect(asOf(reading, rates, NOW, EN, false)).toBe("ECB, Friday");
    expect(asOf({ ...reading, health: "refused" }, rates, NOW + 200 * HOUR, EN, false)).toBe("ECB, Dec 18, no answer");
    expect(asOf(reading, rates, NOW + 200 * HOUR, EN, true)).toBe("ECB Dec 18");
    // "18. Dez." has no room at S.
    expect(asOf({ ...reading, health: "old" }, rates, NOW + 8 * 24 * HOUR, ["de-DE"], true)).toBe("ECB 18.12.");
    expect(asOf({ ...reading, health: "offline" }, rates, NOW, EN, true)).toBe("ECB Fri");
  });
});
