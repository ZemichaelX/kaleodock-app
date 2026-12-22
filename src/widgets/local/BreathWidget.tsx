import type { WidgetSize } from "../../ipc/bindings";
import type { Breath, Length, Session } from "./breath";
import { IN, LENGTHS, OUT, WORDS, phase, useBreath } from "./breath";
import { Head, Tabs, TextButton } from "./parts";
import { clockOf } from "./timers";
import { midnight } from "./when";

interface BreathWidgetProps {
  size: WidgetSize;
  /** For tests and the design shots. */
  breath?: Breath;
  session?: Session;
  now?: number;
}

const COUNT = { 1: "One minute", 3: "Three minutes", 5: "Five minutes" } as const;
const BREATHS = { 1: "Six", 3: "Eighteen", 5: "Thirty" } as const;

/** Three circles that open and close with the breath (CSS moves them; no script runs in between). */
function Circle({ px, session, open }: { px: number; session: Session | null; open: boolean }) {
  return (
    <span
      className="kl-breath"
      data-state={session ? (open ? "going" : "ready") : undefined}
      style={{ width: px, height: px }}
      aria-hidden="true"
    >
      <span />
      <span />
      <span />
    </span>
  );
}

/**
 * Breathing (Figma 274:30607): four seconds in, six out. S starts with a
 * press on the circle, M with Start, L picks one, three or five minutes.
 */
export function BreathWidget({ size, breath: fixed, session: fixedSession, now: fixedNow }: BreathWidgetProps) {
  const { breath, set, now, session, press } = useBreath(fixed, fixedSession, fixedNow);
  const { minutes } = breath;
  const step = session ? phase(session, now) : null;
  const left = session ? `${clockOf(Math.min(session.to - now, session.to - session.from))} left` : "";
  const button = (
    <TextButton primary={!session} icon={session ? "close" : "play"} onClick={press}>
      {session ? "Stop" : "Start"}
    </TextButton>
  );
  const circle = (px: number) => <Circle px={px} session={session} open={step !== "ready"} />;
  /** Narrator reads it once per change, not every second. */
  const word = (look: string, idle: string) => (
    <span className={look} role="status">
      {step ? WORDS[step] : idle}
    </span>
  );

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        <Head icon="leaf" title={step ? WORDS[step] : "Breathe"} />
        <button type="button" className="kl-plain kl-breath-press" aria-label={session ? "Stop" : `Breathe for ${COUNT[minutes].toLowerCase()}. Start`} onClick={press}>
          {circle(88)}
        </button>
      </div>
    );
  }

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        <Head icon="leaf" title="Breathe" />
        <span className="kl-beside kl-breath-m">
          {circle(88)}
          <span className="kl-stack kl-gap-8">
            <span className="kl-stack">
              {word("kd-w-title", COUNT[minutes])}
              <span className="kd-w-label kl-say">{session ? left : `In for ${String(IN)} seconds, out for ${String(OUT)}. ${BREATHS[minutes]} slow breaths.`}</span>
            </span>
            {button}
          </span>
        </span>
      </div>
    );
  }

  const from = midnight(now);
  const done = breath.done.filter(({ at }) => at >= from);
  const total = done.reduce((sum, one) => sum + one.minutes, 0);
  return (
    <div className="kl" data-size="L">
      <Head icon="leaf" title="Breathe">
        <Tabs<string>
          label="Minutes"
          tabs={LENGTHS.map((length) => ({ key: String(length), name: `${String(length)} min` }))}
          picked={String(minutes)}
          onPick={(key) => {
            const picked = LENGTHS.find((length) => String(length) === key);
            if (picked !== undefined && !session) set((was): Breath => ({ ...was, minutes: picked satisfies Length }));
          }}
        />
      </Head>
      <span className="kl-body kl-breath-l">
        {circle(120)}
        <span className="kl-stack kl-gap-8">
          {word("kd-w-display-s", COUNT[minutes])}
          <span className="kd-w-label">{session ? left : `${String(IN)} seconds in, ${String(OUT)} out`}</span>
        </span>
      </span>
      <span className="kl-foot kl-between">
        <span className="kd-w-caption">{done.length === 0 ? "No sessions yet today" : `Today: ${String(done.length)} ${done.length === 1 ? "session" : "sessions"}, ${String(total)} min`}</span>
        {button}
      </span>
    </div>
  );
}
