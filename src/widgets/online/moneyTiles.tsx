import { useMemo } from "react";
import { Icon } from "../../design/Icon";
import { localesOf } from "../../tray/clock";
import { useOnline } from "./core";
import { amountText, briefRate, codesOf, nameOf, pairOf, percent, settle } from "./money";
import { Figure, labelled } from "./tile";
import { told } from "./words";
import { useMinute } from "../useMinute";
import { typedAmount, useMoney } from "./useMoney";
import type { TileProps } from "./tile";

/** The pair the tile's desktop widget shows first. */
function usePair({ id, calendar, core, now: fixed }: TileProps) {
  const [kept] = useMoney(id, calendar.locale);
  const reading = useOnline(core.money.rates, core.money.backOnline);
  const say = told(reading, useMinute(fixed));
  const rates = reading?.value ?? null;
  const locales = useMemo(() => localesOf(calendar.locale), [calendar.locale]);
  const money = rates ? settle(kept, codesOf(rates)) : kept;
  const to = money.to[0] ?? "";
  return { money, to, pair: rates && pairOf(rates, money.from, to), locales, say };
}

export function ExchangeRatesTile(props: TileProps) {
  const { money, to, pair, locales, say } = usePair(props);
  const change = pair && percent(pair.change, locales);
  const rate = pair ? briefRate(pair.rate, locales) : "";
  return props.frame({
    label: labelled(change ? `1 ${nameOf(money.from)} is ${rate} ${nameOf(to)}, ${change.words}` : "Exchange rates", say),
    children: (
      <>
        <Icon name="exchange" size={20} />
        {change && (
          <>
            <span className="dock-w-label kd-on-ink">{`${to} ${rate}`}</span>
            {!say && (
              <span className="dock-w-label kd-on-moved" data-tone-ink={change.tone}>
                {change.words}
              </span>
            )}
          </>
        )}
        <Figure say={say} />
      </>
    ),
  });
}

export function CurrencyConverterTile(props: TileProps) {
  const { money, to, pair, locales, say } = usePair(props);
  const worth = pair && amountText(typedAmount(money.text, locales) * pair.rate, to, locales);
  return props.frame({
    label: labelled(worth ? `${money.text} ${nameOf(money.from)} is ${worth} ${nameOf(to)}` : "Currency converter", say),
    children: (
      <>
        <Icon name="currency-exchange" size={20} />
        <Figure value={worth} unit={to} say={say} />
      </>
    ),
  });
}
