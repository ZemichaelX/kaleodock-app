import { useMemo, useState } from "react";
import type { ReactNode } from "react";
import { Icon } from "../../design/Icon";
import type { IconName } from "../../design/icons";
import type { CalendarView, CurrencyRates as Rates, WidgetSize } from "../../ipc/bindings";
import { localesOf } from "../../tray/clock";
import { useMinute } from "../NextEventWidget";
import { evaluate, marksOf } from "../local/calc";
import { useOnline } from "./core";
import { useKept } from "./keep";
import { RATES_PAGE, SOURCE, amountText, asOf, codesOf, firstMoney, isMoney, nameOf, pairOf, percent, put, settle } from "./money";
import type { Money, MoneyCore, Pair } from "./money";
import { Head, Quiet, Tabs } from "./parts";
import { curvePath } from "./StarsWidget";
import { missing } from "./words";

export interface MoneyProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  core: MoneyCore;
  takeKeyboard: () => void;
  /** For tests and the design shots. */
  now?: number | undefined;
}

/** What the widget keeps; the dock's tile follows it from another window. */
export function useMoney(id: number, locale: string): [Money, (money: Money) => void] {
  const first = useMemo(() => firstMoney(locale), [locale]);
  const [money, change] = useKept(id, isMoney, first);
  return [
    money,
    (next) => {
      change(() => next);
    },
  ];
}

/** The amount typed, a sum too; 0 while it can't be read. */
export function typedAmount(text: string, locales: string[]): number {
  return Math.min(1e12, Math.max(0, evaluate(text, marksOf(locales)) ?? 0));
}

export interface Ready {
  rates: Rates;
  money: Money;
  change: (money: Money) => void;
  /** Opens the list of currencies for one place: 0 is the one asked about. */
  choose: (place: number) => void;
  /** What was typed, as a number. */
  amount: number;
  pair: (code: string) => Pair | null;
  /** The amount in another currency; empty while there is no rate. */
  worth: (code: string) => string;
  /** "ECB, Friday": the ECB's credit, which opens its page of the rates. */
  dated: (short: boolean) => ReactNode;
  /** The same in other words. */
  credit: (words: string) => ReactNode;
  locales: string[];
  head: (label: string, children?: ReactNode) => ReactNode;
}

/**
 * What the two currency widgets share: the reading, the currencies behind
 * the heading, and what to say before there is a reading.
 */
export function MoneyFrame({
  id,
  size,
  calendar,
  core,
  now: fixed,
  name,
  icon,
  children,
}: MoneyProps & {
  /** The widget's name, for Narrator. */
  name: string;
  icon: IconName;
  children: (ready: Ready) => ReactNode;
}) {
  const [kept, change] = useMoney(id, calendar.locale);
  const [place, setPlace] = useState<number | null>(null);
  const reading = useOnline(core.rates, core.backOnline);
  const now = useMinute(fixed);
  const locales = useMemo(() => localesOf(calendar.locale), [calendar.locale]);
  const rates = reading?.value ?? null;
  const head = (label: string, extra?: ReactNode) => (
    <Head
      mark={<Icon name={icon} size={16} />}
      label={label}
      name={label === name ? name : `${name}, ${label}`}
      opens="Choose currencies"
      onOpen={() => {
        if (rates) setPlace(0);
      }}
    >
      {extra}
    </Head>
  );
  if (!reading || !rates) {
    return (
      <Quiet size={size} head={head(name)}>
        {reading === null || reading.health === "waiting" ? "Reading today's rates" : missing("The ECB", reading)}
      </Quiet>
    );
  }
  const codes = codesOf(rates);
  const money = settle(kept, codes);
  if (place !== null) {
    return (
      <Currencies
        size={size}
        codes={codes}
        money={money}
        place={place}
        onPlace={setPlace}
        onPick={(code) => {
          change(put(money, place, code));
          setPlace(null);
        }}
        onDone={() => {
          setPlace(null);
        }}
      />
    );
  }
  const amount = typedAmount(money.text, locales);
  const pair = (code: string) => pairOf(rates, money.from, code);
  const credit = (words: string) => (
    <button
      type="button"
      className="kd-on-source"
      title={`${SOURCE}. ${asOf(reading, rates, now, locales, false)}`}
      aria-label={`${words}. Opens the European Central Bank's page of the rates`}
      onClick={() => {
        core.open(RATES_PAGE);
      }}
    >
      {words}
    </button>
  );
  return children({
    rates,
    money,
    change,
    choose: setPlace,
    amount,
    pair,
    worth: (code) => {
      const rate = pair(code)?.rate;
      return rate === undefined ? "" : amountText(amount * rate, code, locales);
    },
    dated: (short) => credit(asOf(reading, rates, now, locales, short)),
    credit,
    locales,
    head,
  });
}

/** Every currency the ECB quotes, for one place in the widget. */
function Currencies({
  size,
  codes,
  money,
  place,
  onPlace,
  onPick,
  onDone,
}: {
  size: WidgetSize;
  codes: readonly string[];
  money: Money;
  place: number;
  onPlace: (place: number) => void;
  onPick: (code: string) => void;
  onDone: () => void;
}) {
  const picked = [money.from, ...money.to][place];
  return (
    <div
      className="kd-on"
      data-size={size}
      data-gap="8"
      onKeyDown={(event) => {
        if (event.key === "Escape") onDone();
      }}
    >
      <div className="kd-on-head">
        {place < 2 ? (
          <Tabs
            label="Which currency"
            tabs={[
              ["0", "From"],
              ["1", "To"],
            ]}
            picked={String(place)}
            onPick={(tab) => {
              onPlace(Number(tab));
            }}
          />
        ) : (
          <span className="kd-w-label">{`In place of ${picked ?? ""}`}</span>
        )}
        <button type="button" className="kd-on-close" aria-label="Back" onClick={onDone}>
          <Icon name="close" size={16} />
        </button>
      </div>
      <div className="kd-on-list" role="listbox" aria-label="Currency">
        {codes.map((code) => (
          <button
            key={code}
            type="button"
            role="option"
            aria-selected={code === picked}
            className="kd-on-pick kd-on-currency kd-w-label"
            title={nameOf(code)}
            onClick={() => {
              onPick(code);
            }}
          >
            <span>{code}</span>
            <span className="kd-on-clip kd-on-quiet">{nameOf(code)}</span>
            {code === picked && <Icon name="check" size={16} />}
          </button>
        ))}
      </div>
    </div>
  );
}

/** Where the amount is typed: as wide as what is in it. */
export function Amount({
  money,
  change,
  takeKeyboard,
  className,
}: {
  money: Money;
  change: (money: Money) => void;
  takeKeyboard: () => void;
  className: string;
}) {
  return (
    <input
      className={`kl-amount kd-on-amount ${className}`}
      inputMode="decimal"
      size={Math.max(1, money.text.length)}
      maxLength={16}
      value={money.text}
      aria-label={`Amount in ${nameOf(money.from)}`}
      spellCheck={false}
      onFocus={(event) => {
        takeKeyboard();
        event.target.select();
      }}
      onChange={(event) => {
        change({ ...money, text: event.target.value });
      }}
    />
  );
}

/** "+0.2%" in its ink. */
export function Moved({ change, locales }: { change: number; locales: string[] }) {
  const { words, tone } = percent(change, locales);
  return (
    <span className="kd-w-label kd-on-moved" data-tone-ink={tone}>
      {words}
    </span>
  );
}

/** A pair over some days. Under half a percent is drawn as the little it is. */
export function PairCurve({ days, height, words }: { days: Pair["days"]; height: number; words: string }) {
  const points = days.map(({ rate }) => rate);
  const { line, area } = curvePath(points, 310, height, (points.at(-1) ?? 0) * 0.005);
  return (
    <svg className="kd-on-curve" width={310} height={height} viewBox={`0 0 310 ${String(height)}`} role="img" aria-label={words}>
      <path className="kd-on-curve-area" d={area} />
      <path className="kd-on-curve-line" d={line} />
    </svg>
  );
}
