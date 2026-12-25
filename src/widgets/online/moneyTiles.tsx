import { useMemo } from "react";
import { Small } from "../../dock/Small";
import { brief } from "../../dock/brief";
import { localesOf } from "../../tray/clock";
import { useOnline } from "./core";
import { amountText, briefRate, codesOf, nameOf, pairOf, percent, settle } from "./money";
import { Beside, Figure, TileIcon, labelled } from "./tile";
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
  const change = pair && pair.change !== null ? percent(pair.change, locales) : null;
  const rate = pair ? briefRate(pair.rate, locales) : "";
  return props.frame({
    label: labelled(pair ? `1 ${nameOf(money.from)} is ${rate} ${nameOf(to)}${change ? `, ${change.words}` : ""}` : "Exchange rates", say),
    children: (
      <>
        <TileIcon name="exchange" />
        {pair && (
          <>
            <span className="dock-w-label kd-on-ink">{`${to} ${rate}`}</span>
            {!say && change && (
              <span className="dock-w-label kd-on-moved" data-tone-ink={change.tone}>
                {change.words}
              </span>
            )}
            <Small forms={[rate, ...brief(pair.rate, locales)].map((one) => `${to} ${one}`)} />
            <Beside say={say} />
          </>
        )}
        {!pair && <Figure say={say} />}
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
        <TileIcon name="currency-exchange" />
        <Figure value={worth} short={pair ? brief(typedAmount(money.text, locales) * pair.rate, locales) : []} unit={to} say={say} />
      </>
    ),
  });
}
