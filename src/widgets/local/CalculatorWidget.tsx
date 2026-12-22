import type { KeyboardEvent } from "react";
import { useMemo } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { localesOf } from "../../tray/clock";
import { Glyph } from "./Glyph";
import type { Marks } from "./calc";
import { marksOf, pretty, show } from "./calc";
import type { Sum } from "./calculator";
import { keyFor, pressSum, resultOf, sumStore } from "./calculator";
import type { DisplayStyle } from "./figure";
import { fitted } from "./figure";
import { Head } from "./parts";
import { useStore } from "./store";
import { useCopied } from "./useCopied";

interface CalculatorProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  takeKeyboard: () => void;
  copyText: (text: string) => Promise<void>;
  /** For tests and the design shots. */
  sum?: Sum;
}

/** M has room for 16 keys: + takes the place Figma gives %, which can still be typed. */
const KEYS_M = ["7", "8", "9", "÷", "4", "5", "6", "×", "1", "2", "3", "−", "0", ".", "+", "="] as const;
const KEYS_L = ["C", "( )", "%", "÷", "7", "8", "9", "×", "4", "5", "6", "−", "1", "2", "3", "+", "0", ".", "Del", "="] as const;

const SAID: Readonly<Record<string, string>> = {
  C: "Clear",
  "( )": "Bracket",
  "%": "Percent",
  "÷": "Divide by",
  "×": "Times",
  "−": "Minus",
  "+": "Plus",
  ".": "Decimal point",
  Del: "Delete",
  "=": "Equals",
};

/** The result in words and figures, in the largest style that fits `room`. */
export function resultText(result: number | null, sum: Sum, room: number, top: DisplayStyle, locales: string[]): { text: string; style: DisplayStyle } {
  if (result === null) return { text: sum.done ? "No result" : "0", style: sum.done ? "s" : top };
  const text = show(result, locales);
  const style = fitted(text, room, top);
  if (style) return { text, style };
  return { text: new Intl.NumberFormat(locales, { notation: "scientific", maximumSignificantDigits: 5 }).format(result), style: "s" };
}

function Keys({ keys, marks, onPress }: { keys: readonly string[]; marks: Marks; onPress: (key: string) => void }) {
  return (
    <span className="kl-keys">
      {keys.map((key) => (
        <button
          key={key}
          type="button"
          className="kl-key kd-w-title"
          data-sign={/^[\d.=]$/.test(key) ? undefined : ""}
          data-equals={key === "=" ? "" : undefined}
          aria-label={SAID[key]}
          onClick={() => {
            onPress(key === "." ? marks.decimal : key);
          }}
        >
          {key === "." ? marks.decimal : key}
        </button>
      ))}
    </span>
  );
}

/**
 * Calculator (Figma 103:2335): S is the sum and its result with Copy, M and
 * L add keys. Click it and type; the last sum stays in the widget.
 */
export function CalculatorWidget({ id, size, calendar, takeKeyboard, copyText, sum: fixed }: CalculatorProps) {
  const [sum, change] = useStore(sumStore, id, fixed);
  const [copied, copy] = useCopied(copyText);
  const locales = useMemo(() => localesOf(calendar.locale), [calendar.locale]);
  const marks = useMemo(() => marksOf(locales), [locales]);
  const result = resultOf(sum, marks);
  const press = (key: string) => {
    change((was) => pressSum(was, key, marks, locales));
  };
  const written = sum.text === "" ? "Type a sum" : pretty(sum.text, marks, locales);
  const typing = {
    className: "kl kl-calc",
    "data-size": size,
    role: "group",
    "aria-label": "Calculator. Type a sum",
    tabIndex: 0,
    onFocus: () => {
      takeKeyboard();
    },
    onKeyDown: (event: KeyboardEvent<HTMLElement>) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "c" && result !== null) {
        copy(show(result, locales));
        return;
      }
      if (event.ctrlKey || event.altKey || event.metaKey) return;
      // Enter and Space on a key press that key.
      if (event.key === "Enter" && event.target !== event.currentTarget) return;
      const key = keyFor(event.key, marks);
      if (key === null) return;
      event.preventDefault();
      press(key);
    },
  };

  if (size === "S") {
    const { text, style } = resultText(result, sum, 130, "xl", locales);
    return (
      <div {...typing}>
        <Head icon="calculator" title="Calculator" />
        <span className="kl-body">
          <span className="kl-sum kd-w-label" data-empty={sum.text === "" ? "" : undefined}>
            <span>{written}</span>
          </span>
          <span className={`kd-w-display-${style}`} aria-live="polite">
            {text}
          </span>
        </span>
        <button
          type="button"
          className="kl-plain kl-between"
          disabled={result === null}
          onClick={() => {
            if (result !== null) copy(show(result, locales));
          }}
        >
          <span className="kd-w-caption">{copied ? "Copied" : "Copy result"}</span>
          <Glyph name="copy" size={16} />
        </button>
      </div>
    );
  }

  if (size === "M") {
    const { text, style } = resultText(result, sum, 112, "xl", locales);
    return (
      <div {...typing}>
        <span className="kl-calc-side">
          <Head icon="calculator" title="Calculator" />
          <span className="kl-body">
            <span className="kl-sum kd-w-label" data-empty={sum.text === "" ? "" : undefined}>
              <span>{written}</span>
            </span>
            <span className={`kd-w-display-${style}`} aria-live="polite">
              {text}
            </span>
          </span>
        </span>
        <Keys keys={KEYS_M} marks={marks} onPress={press} />
      </div>
    );
  }

  const { text, style } = resultText(result, sum, 286, "xl", locales);
  return (
    <div {...typing}>
      <span className="kl-screen">
        <span className="kl-sum kd-w-label">
          <span>{sum.before}</span>
        </span>
        <span className="kl-sum kd-w-label" data-empty={sum.text === "" ? "" : undefined}>
          <span>{sum.done ? `${written} =` : written}</span>
        </span>
        <span className={`kd-w-display-${style}`} aria-live="polite">
          {text}
        </span>
      </span>
      <Keys keys={KEYS_L} marks={marks} onPress={press} />
    </div>
  );
}
