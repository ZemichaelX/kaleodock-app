import { useMemo } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { localesOf } from "../../tray/clock";
import { marksOf } from "./calc";
import { fitted } from "./figure";
import { GlyphButton, Head, Tabs } from "./parts";
import { useStore } from "./store";
import type { Conversion, Converter, Unit } from "./units";
import { MEASURES, amount, convert, converterStore, edit, fact, remember, step, swap, typed, unitOf } from "./units";

interface UnitConverterProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  takeKeyboard: () => void;
  /** For tests and the design shots. */
  converter?: Converter;
}

const capital = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);

/** Where the number is typed: as wide as what is in it. */
function Amount({
  text,
  label,
  className,
  takeKeyboard,
  onText,
  onDone,
}: {
  text: string;
  label: string;
  className: string;
  takeKeyboard: () => void;
  onText: (text: string) => void;
  onDone: () => void;
}) {
  return (
    <input
      className={`kl-amount ${className}`}
      inputMode="decimal"
      size={Math.max(1, text.length)}
      value={text}
      aria-label={label}
      spellCheck={false}
      maxLength={24}
      onFocus={(event) => {
        takeKeyboard();
        event.target.select();
      }}
      onChange={(event) => {
        onText(event.target.value);
      }}
      onBlur={onDone}
      onKeyDown={(event) => {
        if (event.key === "Enter") onDone();
      }}
    />
  );
}

/**
 * Unit converter (Figma 103:2869): S is one conversion, M has both sides
 * and a swap, L keeps the last three. Press a unit's name for the next
 * unit. A sum can be typed in place of a number.
 */
export function UnitConverterWidget({ id, size, calendar, takeKeyboard, converter: fixed }: UnitConverterProps) {
  const [converter, change] = useStore(converterStore, id, fixed);
  const locales = useMemo(() => localesOf(calendar.locale), [calendar.locale]);
  const marks = useMemo(() => marksOf(locales), [locales]);
  const { measure } = converter;
  const now = converter.set[measure];
  const from = unitOf(measure, now.from);
  const to = unitOf(measure, now.to);
  const value = typed(now.text, marks);
  const result = value === null ? null : convert(value, from, to);
  const shown = result === null ? "" : amount(result, locales);
  const told = value === null ? "Type a number" : fact(value, from, to, measure, locales, size === "S");
  const keep = () => {
    change((was) => remember(was, marks));
  };
  const field = (className: string) => (
    <Amount
      text={now.text}
      label={`Amount in ${from.many}`}
      className={className}
      takeKeyboard={takeKeyboard}
      onText={(text) => {
        change((was) => edit(was, { text }));
      }}
      onDone={keep}
    />
  );
  const next = (side: "from" | "to") => () => {
    change((was) => step(was, side));
  };
  const name = (side: "from" | "to", one: Unit, words: string) => (
    <button type="button" className="kl-plain kl-unit kd-w-label" aria-label={`${side === "from" ? "From" : "To"} ${one.many}. Next unit`} onClick={next(side)}>
      {words}
    </button>
  );
  const swapButton = (
    <GlyphButton
      icon="exchange"
      label={`Swap ${from.many} and ${to.many}`}
      onClick={() => {
        change((was) => remember(swap(was), marks));
      }}
    />
  );
  const tabs = (
    <Tabs
      label="Measure"
      tabs={MEASURES.map((one) => ({ key: one.key, name: one.short }))}
      picked={measure}
      onPick={(key) => {
        change((was) => ({ ...was, measure: key }));
      }}
    />
  );
  const line = (one: Conversion) => {
    const a = unitOf(one.measure, one.from);
    const b = unitOf(one.measure, one.to);
    const left = typed(one.text, marks) ?? 0;
    return { left: `${amount(left, locales)} ${a.symbol}`, right: `${amount(convert(left, a, b), locales)} ${b.symbol}` };
  };

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        <button
          type="button"
          className="kl-plain"
          aria-label={`${MEASURES.find((one) => one.key === measure)?.name ?? ""}. Next measure`}
          onClick={() => {
            const at = MEASURES.findIndex((one) => one.key === measure);
            const key = MEASURES[(at + 1) % MEASURES.length]?.key ?? "length";
            change((was) => ({ ...was, measure: key }));
          }}
        >
          <Head icon="exchange" title={MEASURES.find((one) => one.key === measure)?.name ?? ""} />
        </button>
        <span className="kl-body kl-gap-4">
          <span className="kl-typed">
            {field("kd-w-title kl-quiet")}
            <button type="button" className="kl-plain kd-w-title kl-quiet" aria-label={`${from.many}. Next unit`} onClick={next("from")}>
              {from.symbol}
            </button>
          </span>
          <span className={`kl-result kd-w-display-${fitted(shown, 130, "l") ?? "s"}`} aria-live="polite">
            {shown}
          </span>
          {name("to", to, to.label)}
        </span>
        <span className="kd-w-caption kl-cut">{told}</span>
      </div>
    );
  }

  if (size === "M") {
    return (
      <div className="kl kl-convert-m" data-size="M">
        <Head icon="exchange" title="Convert">
          {tabs}
        </Head>
        <span className="kl-sides">
          <span className="kl-well kl-side">
            {name("from", from, capital(from.label))}
            {field(`kd-w-display-${fitted(now.text, 100, "l") ?? "s"}`)}
          </span>
          {swapButton}
          <span className="kl-well kl-side">
            {name("to", to, capital(to.label))}
            <span className={`kl-result kd-w-display-${fitted(shown, 100, "l") ?? "s"}`} aria-live="polite">
              {shown}
            </span>
          </span>
        </span>
        <span className="kd-w-caption kl-cut kl-foot">{told}</span>
      </div>
    );
  }

  return (
    <div className="kl kl-convert-l" data-size="L">
      <Head icon="exchange" title="Convert">
        {tabs}
      </Head>
      <span className="kl-body kl-gap-8">
        <span className="kl-well kl-side">
          {name("from", from, `From, ${from.label}`)}
          <span className="kl-typed">
            {field(`kd-w-display-${fitted(now.text, 220, "xl") ?? "s"}`)}
            <span className="kd-w-title kl-quiet">{from.symbol}</span>
          </span>
        </span>
        <span className="kl-centre">{swapButton}</span>
        <span className="kl-well kl-side">
          {name("to", to, `To, ${to.label}`)}
          <span className="kl-typed">
            <span className={`kl-result kd-w-display-${fitted(shown, 220, "xl") ?? "s"}`} aria-live="polite">
              {shown}
            </span>
            <span className="kd-w-title kl-quiet">{to.symbol}</span>
          </span>
        </span>
      </span>
      <span className="kl-stack kl-recent">
        <span className="kd-w-label">Recent</span>
        {converter.recent.length === 0 ? <span className="kd-w-caption">Nothing yet</span> : null}
        {converter.recent.map((one) => {
          const { left, right } = line(one);
          return (
            <button
              key={`${one.measure} ${one.text} ${one.from} ${one.to}`}
              type="button"
              className="kl-plain kl-between"
              aria-label={`${left} is ${right}. Show again`}
              onClick={() => {
                change((was) => ({ ...edit({ ...was, measure: one.measure }, { from: one.from, to: one.to, text: one.text }) }));
              }}
            >
              <span className="kd-w-body kl-quiet">{left}</span>
              <span className="kd-w-title">{right}</span>
            </button>
          );
        })}
      </span>
    </div>
  );
}
