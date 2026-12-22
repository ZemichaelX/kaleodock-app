import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import type { LocalCore } from "./core";
import type { Quote } from "./daily";
import { dayShown, loadQuotes, nextTurn, placeFor, skipStore, useList } from "./daily";
import { Glyph } from "./Glyph";
import { Chip, GlyphButton, Head } from "./parts";
import { useStore } from "./store";
import { useTick } from "./ticker";
import { useCopied } from "./useCopied";
import { daysBetween, shortDay, timeText } from "./when";

interface QuoteWidgetProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "copyText">;
  /** For tests and the design shots. */
  quotes?: readonly Quote[];
  now?: number;
}

/** A long quote is set smaller, so that every one shows whole. */
const lengthOf = ({ text }: Quote) => (text.length > 98 ? "long" : text.length > 62 ? "mid" : undefined);

/** Quote of the day (Figma 332:35753): one a day from the app's own list, new at 06:00. */
export function QuoteWidget({ id, size, calendar, core, quotes: fixed, now: fixedNow }: QuoteWidgetProps) {
  const quotes = useList(loadQuotes, fixed);
  const [skipped, skip] = useStore(skipStore, id, undefined);
  const now = useTick("minute", fixedNow);
  const [copied, copy] = useCopied(core.copyText);
  const quote = quotes?.[placeFor(now, quotes.length, skipped)];

  if (size === "S") {
    return (
      <div className="kl kl-gap-8 kl-quote" data-size="S" data-length={quote ? lengthOf(quote) : undefined}>
        <span className="kl-quote-mark">
          <Glyph name="quote" size={20} />
        </span>
        <span className="kl-quote-text">{quote?.text}</span>
        <span className="kd-w-caption kl-foot">{quote?.author ?? "Quote of the day"}</span>
      </div>
    );
  }

  const head = (
    <Head icon="quote" title="Quote of the day">
      <Chip plain>{shortDay(calendar.locale, dayShown(now))}</Chip>
    </Head>
  );
  if (size === "M") {
    return (
      <div className="kl kl-gap-8 kl-quote" data-size="M" data-length={quote ? lengthOf(quote) : undefined}>
        {head}
        <span className="kl-quote-text">{quote?.text}</span>
        <span className="kd-w-caption kl-foot">{quote ? `${quote.author}, ${quote.work}` : null}</span>
      </div>
    );
  }

  const comes = timeText(calendar, nextTurn(now));
  return (
    <div className="kl kl-quote" data-size="L" data-length={quote ? lengthOf(quote) : undefined}>
      {head}
      <span className="kl-body">
        <span className="kl-quote-mark kl-accent">
          <Glyph name="quote" size={24} />
        </span>
        <span className="kl-quote-text">{quote?.text}</span>
        <span className="kd-w-label">{quote ? `${quote.author}, ${quote.work}` : null}</span>
        {quotes ? <span className="kd-w-caption">{`From a list of ${String(quotes.length)}${skipped === 0 ? ", no repeats this year" : ""}`}</span> : null}
      </span>
      <span className="kl-between">
        <span className="kd-w-caption">{daysBetween(now, nextTurn(now)) === 0 ? `The next one comes at ${comes}` : `Tomorrow’s comes at ${comes}`}</span>
        <span className="kl-actions kl-daily-buttons">
          <GlyphButton
            icon={copied ? "check" : "copy"}
            label={copied ? "Copied" : "Copy the quote"}
            disabled={!quote}
            onClick={() => {
              if (quote) copy(`${quote.text}\n${quote.author}, ${quote.work}`);
            }}
          />
          <GlyphButton
            icon="refresh"
            label="Another quote"
            disabled={!quote}
            onClick={() => {
              skip((was) => was + 1);
            }}
          />
        </span>
      </span>
    </div>
  );
}
