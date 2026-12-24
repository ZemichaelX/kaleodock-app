import type { ReactNode } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { countText, sumsOf, useClaude } from "./claude";
import type { ClaudeUse, LocalCore } from "./core";
import { Bar, Chip, Head, Ring } from "./parts";
import { useTick } from "./ticker";
import { timeText } from "./when";

interface ClaudeWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "readClaude">;
  /** For tests and the design shots. */
  use?: ClaudeUse;
  now?: number;
}

/** The highest day at L. */
const TALL = 61;

/** A name and its figure over a bar, with a line about it. */
function Part({ name, figure, share, words, well }: { name: string; figure: string; share: number; words: string; well?: boolean }) {
  return (
    <span className={well ? "kl-well kl-claude-part" : "kl-claude-part"}>
      <span className="kl-between">
        <span className={well ? "kd-w-label kl-ink" : "kd-w-title"}>{name}</span>
        <span className="kd-w-title kl-digits">{figure}</span>
      </span>
      <Bar share={share} />
      <span className="kd-w-caption kl-cut">{words}</span>
    </span>
  );
}

/**
 * Claude Code usage (Figma 65:4581): today's tokens and the five hours going
 * on, from the logs Claude Code keeps on this PC. They don't say how much
 * of a plan is left, so nothing here claims to.
 */
export function ClaudeWidget({ size, calendar, core, use: fixed, now: fixedNow }: ClaudeWidgetProps) {
  const use = useClaude(core, fixed);
  const now = useTick("minute", fixedNow);
  const { locale } = calendar;
  const frame = (children: ReactNode, chip?: ReactNode) => (
    <div className="kl kl-claude" data-size={size}>
      <Head icon="claude-code" title="Claude Code">
        {chip}
      </Head>
      {children}
    </div>
  );
  if (!use) return frame(<span className="kd-w-label kl-say">Reading its logs</span>);
  if (!use.found) return frame(<span className="kd-w-label kl-say">{size === "S" ? "Not used on this PC yet." : "Claude Code hasn’t been used on this PC yet. Its tokens show up here once it has."}</span>);

  const { block } = use;
  const share = block ? (now - block.from) / (block.to - block.from) : 0;
  const tokens = countText(locale, block?.tokens ?? 0);
  // The logs hold no reset time: this is the hour of the first answer and five more.
  const resets = block ? `Resets about ${timeText(calendar, block.to)}` : "No block going on";

  if (size === "S") {
    return frame(
      <>
        <span className="kl-claude-ring" title="Tokens in this 5-hour block">
          <Ring px={81} stroke={7} share={share}>
            <span className={`${tokens.length > 4 ? "kd-w-title" : "kd-w-display-s"} kl-digits`}>{tokens}</span>
          </Ring>
        </span>
        <span className="kd-w-caption kl-claude-foot">{resets}</span>
      </>,
    );
  }

  const { today, week, lastWeek, days } = sumsOf(use, now, locale, calendar.firstDay);
  const figure = countText(locale, today.tokens);
  const most = Math.max(week, lastWeek, 1);
  const parts = (well: boolean) => (
    <>
      <Part name="5-hour block" figure={tokens} share={share} words={resets} well={well} />
      <Part name="This week" figure={countText(locale, week)} share={week / most} words={lastWeek > 0 ? `Last week ${countText(locale, lastWeek)}` : "Nothing last week"} well={well} />
    </>
  );

  if (size === "M") {
    return (
      <div className="kl kl-claude kl-claude-m" data-size="M">
        <span className="kl-times-left">
          <Head icon="claude-code" title="Claude Code" />
          <span className="kl-stack">
            <span className="kd-w-display-l kl-digits">{figure}</span>
            <span className="kd-w-label">tokens today</span>
          </span>
        </span>
        <span className="kl-claude-parts">{parts(false)}</span>
      </div>
    );
  }

  const high = Math.max(...days.map((day) => day.tokens), 1);
  return frame(
    <>
      <span className="kl-time">
        <span className="kd-w-display-xl kl-digits">{figure}</span>
        <span className="kd-w-label">tokens today</span>
      </span>
      <span className="kl-claude-wells">{parts(true)}</span>
      <span className="kl-claude-days" role="list">
        {days.map((day, at) => (
          <span key={day.name} role="listitem" aria-label={`${day.name}, ${countText(locale, day.tokens)} tokens`} title={`${countText(locale, day.tokens)} tokens`} data-now={at === days.length - 1 ? "" : undefined}>
            <span style={{ height: Math.max(2, Math.round((day.tokens / high) * TALL)) }} />
            <span className="kd-w-caption">{day.name}</span>
          </span>
        ))}
      </span>
      <span className="kl-foot kd-w-caption">{today.cached > 0 ? `And ${countText(locale, today.cached)} read again from its cache.` : "Read from Claude Code’s own logs."}</span>
    </>,
    <Chip icon="monitor">This PC</Chip>,
  );
}
