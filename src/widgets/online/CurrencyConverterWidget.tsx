import { Amount, MoneyFrame, Moved, PairCurve } from "./MoneyFrame";
import type { MoneyProps, Ready } from "./MoneyFrame";
import { lately, moved, nameOf, put, quoteText } from "./money";
import type { Money } from "./money";
import { Chip } from "./parts";
import { fitted } from "../local/figure";
import { GlyphButton } from "../local/parts";

function Named({ code, alone }: { code: string; alone?: boolean }) {
  return (
    <>
      <span className="kd-w-title">{code}</span>
      {!alone && <span className="kd-w-caption kd-on-quiet kd-on-clip">{nameOf(code)}</span>}
    </>
  );
}

function Face({ size, ready, takeKeyboard }: Pick<MoneyProps, "size" | "takeKeyboard"> & { ready: Ready }) {
  const { money, change, choose, pair, worth, dated, credit, locales, head } = ready;
  const to = money.to[0] ?? "";
  const main = pair(to);
  const result = worth(to);
  const quote = main ? quoteText(main.rate, money.from, to, locales) : "";
  const amount = (className: string) => <Amount money={money} change={change} takeKeyboard={takeKeyboard} className={className} />;

  if (size === "S") {
    return (
      <div className="kd-on" data-size="S">
        {head("Convert")}
        <span className="kd-on-convert-s">
          <span className="kd-on-figure kd-on-quiet">
            {amount("kd-w-label")}
            <span className="kd-w-label">{money.from}</span>
          </span>
          <span className="kd-on-figure">
            <span className={`kd-w-display-${fitted(result, 98, "l") ?? "s"}`} aria-live="polite">
              {result}
            </span>
            <span className="kd-w-title">{to}</span>
          </span>
        </span>
        <span className="kd-on-foot kd-on-last kd-w-caption kd-on-quiet">
          <span className="kd-on-clip" title={quote}>
            {quote}
          </span>
          {credit("ECB")}
        </span>
      </div>
    );
  }

  // Beside a long number a name would be two letters: the code stands alone.
  const name = (place: number, code: string, beside = "") => (
    <button
      type="button"
      className="kd-on-change kd-on-currency-name"
      aria-label={`${nameOf(code)}. Choose another currency`}
      onClick={() => {
        choose(place);
      }}
    >
      <Named code={code} alone={beside.length > 9} />
    </button>
  );

  if (size === "M") {
    const also = money.to.slice(1, 3).map((code) => `${worth(code)} ${code}`);
    return (
      <div className="kd-on" data-size="M">
        {head("Currency", <span className="kd-w-label kd-on-aside">{quote}</span>)}
        <span className="kd-on-convert-m">
          <span className="kd-on-sum">
            {name(0, money.from, money.text)}
            {amount(fitted(money.text, 60, "s") ? "kd-w-display-s" : "kd-w-label")}
          </span>
          <GlyphButton
            icon="exchange"
            label={`Swap ${money.from} and ${to}`}
            onClick={() => {
              change(swap(money));
            }}
          />
          <span className="kd-on-sum">
            {name(1, to, result)}
            <span className={fitted(result, 60, "s") ? "kd-w-display-s" : "kd-w-label"} aria-live="polite">
              {result}
            </span>
          </span>
        </span>
        <span className="kd-on-credit kd-w-caption">
          <span className="kd-on-clip">{`Also ${also.join(", ")}`}</span>
          <span className="kd-on-stay">{dated(true)}</span>
        </span>
      </div>
    );
  }

  const week = main ? lately(main, 7) : [];
  return (
    <div className="kd-on" data-size="L">
      {head("Currency converter", <Chip icon="clock">{dated(false)}</Chip>)}
      <span className="kd-on-stack" data-gap="8">
        <span className="kd-on-rows">
          <span className="kd-on-sum" data-tall="">
            {name(0, money.from)}
            {amount("kd-w-title")}
          </span>
          {money.to.slice(0, 3).map((code, at) => (
            <button
              key={code}
              type="button"
              className="kd-on-sum"
              data-tall=""
              aria-label={`${worth(code)} ${nameOf(code)}. Choose another currency`}
              onClick={() => {
                choose(at + 1);
              }}
            >
              <span className="kd-on-currency-name">
                <Named code={code} />
              </span>
              <span className="kd-w-title kd-on-count">{worth(code)}</span>
            </button>
          ))}
        </span>
        <span className="kd-on-foot">
          <span className="kd-w-label">{`${money.from} to ${to}, 7 days`}</span>
          <Moved change={moved(week)} locales={locales} />
        </span>
        <PairCurve days={week} height={28} words={`${money.from} to ${to} over 7 days`} />
      </span>
      <span className="kd-on-foot kd-w-caption kd-on-quiet">{credit("European Central Bank rates, free at ecb.europa.eu")}</span>
    </div>
  );
}

const swap = (money: Money): Money => put(money, 0, money.to[0] ?? money.from);

/** Currency converter (Figma 213:2142): an amount in one currency, in others. */
export function CurrencyConverterWidget(props: MoneyProps) {
  return (
    <MoneyFrame {...props} name="Currency converter" icon="currency-exchange">
      {(ready) => <Face size={props.size} takeKeyboard={props.takeKeyboard} ready={ready} />}
    </MoneyFrame>
  );
}
