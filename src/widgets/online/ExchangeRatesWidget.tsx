import { Amount, MoneyFrame, Moved, PairCurve } from "./MoneyFrame";
import type { MoneyProps, Ready } from "./MoneyFrame";
import { lately, nameOf, percent, rateText } from "./money";
import { Chip } from "./parts";
import { fitted } from "../local/figure";

function Change({ change, locales }: { change: number | null; locales: string[] }) {
  if (change === null) return null;
  const { words, tone } = percent(change, locales);
  return tone ? (
    <Chip icon={tone === "up" ? "arrow-up" : "arrow-down"} tone={tone}>
      {words}
    </Chip>
  ) : (
    <Chip>{words}</Chip>
  );
}

function Face({ size, ready, takeKeyboard }: Pick<MoneyProps, "size" | "takeKeyboard"> & { ready: Ready }) {
  const { money, change, choose, pair, worth, dated, crowded, credit, locales, head } = ready;
  const first = money.to[0] ?? "";
  const main = pair(first);
  if (size === "S") {
    const text = main ? rateText(main.rate, locales) : "";
    return (
      <div className="kd-on" data-size="S">
        {head(`${money.from} to ${first}`)}
        <span className={`kd-w-display-${fitted(text, 130, "l") ?? "s"}`}>{text}</span>
        <span className="kd-on-foot kd-on-last" data-close="">
          <Change change={main?.change ?? null} locales={locales} />
          <span className="kd-w-caption kd-on-quiet kd-on-clip">{dated(true)}</span>
        </span>
      </div>
    );
  }
  const row = (code: string, at: number, figure: string, moved: number | null, end: React.ReactNode) => (
    <button
      key={code}
      type="button"
      className="kd-on-row kd-on-rate"
      aria-label={`${[nameOf(code), figure, moved === null ? "" : percent(moved, locales).words].filter(Boolean).join(", ")}. Choose another currency`}
      onClick={() => {
        choose(at + 1);
      }}
    >
      <span className="kd-w-label">{code}</span>
      <span className={size === "M" ? "kd-w-display-s" : "kd-w-title"}>{figure}</span>
      {end}
    </button>
  );
  if (size === "M") {
    // Beside "ECB, 18. Dez., update due" the whole name has no room.
    const name = crowded ? "Rates" : "Exchange rates";
    return (
      <div className="kd-on" data-size="M" data-gap="12">
        {head(money.from === "USD" ? name : `${name}, 1 ${money.from}`, <Chip icon="clock">{dated(false)}</Chip>)}
        <span className="kd-on-rows" data-gap="8">
          {money.to.slice(0, 3).map((code, at) => {
            const one = pair(code);
            const moved = one?.change ?? null;
            return row(code, at, one ? rateText(one.rate, locales) : "", moved, <Change change={moved} locales={locales} />);
          })}
        </span>
      </div>
    );
  }
  const month = main ? lately(main, 30) : [];
  return (
    <div className="kd-on" data-size="L">
      {head("Exchange rates", <Chip icon="clock">{dated(false)}</Chip>)}
      <span className="kd-on-stack" data-gap="8">
        <span className="kd-on-sum">
          <Amount money={money} change={change} takeKeyboard={takeKeyboard} className="kd-w-display-s" />
          <button
            type="button"
            className="kd-on-change kd-w-label"
            aria-label={`${nameOf(money.from)}. Choose another currency`}
            onClick={() => {
              choose(0);
            }}
          >
            {money.from}
          </button>
        </span>
        <span className="kd-on-rows">
          {money.to.map((code, at) => {
            const moved = pair(code)?.change ?? null;
            return row(code, at, worth(code), moved, <Moved change={moved} locales={locales} />);
          })}
        </span>
        <PairCurve days={month} height={84} words={`${money.from} to ${first} over 30 days`} />
      </span>
      <span className="kd-on-foot kd-w-caption kd-on-quiet">
        <span className="kd-on-stay">{`${first} over 30 days`}</span>
        {credit("Rates free at ecb.europa.eu")}
      </span>
    </div>
  );
}

/**
 * Exchange rates (Figma 289:30690): one currency against others, and how
 * each moved since the working day before.
 */
export function ExchangeRatesWidget(props: MoneyProps) {
  return (
    <MoneyFrame {...props} name="Exchange rates" icon="exchange">
      {(ready) => <Face size={props.size} takeKeyboard={props.takeKeyboard} ready={ready} />}
    </MoneyFrame>
  );
}
