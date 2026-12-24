import { useMemo } from "react";
import { Icon } from "../../design/Icon";
import { Small } from "../../dock/Small";
import { brief } from "../../dock/brief";
import { localesOf } from "../../tray/clock";
import { useOnline } from "./core";
import { amountText, briefRate, codesOf, nameOf, pairOf, percent, settle } from "./money";
import { Figure } from "./tile";
import { typedAmount, useMoney } from "./useMoney";
import type { TileProps } from "./tile";

/** The pair the tile's desktop widget shows first. */
function usePair({ id, calendar, core }: TileProps) {
  const [kept] = useMoney(id, calendar.locale);
  const rates = useOnline(core.money.rates, core.money.backOnline)?.value ?? null;
  const locales = useMemo(() => localesOf(calendar.locale), [calendar.locale]);
  const money = rates ? settle(kept, codesOf(rates)) : kept;
  const to = money.to[0] ?? "";
  return { money, to, pair: rates && pairOf(rates, money.from, to), locales };
}

export function ExchangeRatesTile(props: TileProps) {
  const { money, to, pair, locales } = usePair(props);
  const change = pair && percent(pair.change, locales);
  const rate = pair ? briefRate(pair.rate, locales) : "";
  return props.frame({
    label: change ? `1 ${nameOf(money.from)} is ${rate} ${nameOf(to)}, ${change.words}` : "Exchange rates",
    children: (
      <>
        <Icon name="exchange" size={20} />
        {change && (
          <>
            <span className="dock-w-label kd-on-ink">{`${to} ${rate}`}</span>
            <span className="dock-w-label kd-on-moved" data-tone-ink={change.tone}>
              {change.words}
            </span>
            <Small forms={[rate, ...brief(pair.rate, locales)].map((one) => `${to} ${one}`)} />
          </>
        )}
      </>
    ),
  });
}

export function CurrencyConverterTile(props: TileProps) {
  const { money, to, pair, locales } = usePair(props);
  const worth = pair && amountText(typedAmount(money.text, locales) * pair.rate, to, locales);
  return props.frame({
    label: worth ? `${money.text} ${nameOf(money.from)} is ${worth} ${nameOf(to)}` : "Currency converter",
    children: (
      <>
        <Icon name="currency-exchange" size={20} />
        {worth && <Figure value={worth} short={brief(typedAmount(money.text, locales) * pair.rate, locales)} unit={to} />}
      </>
    ),
  });
}
