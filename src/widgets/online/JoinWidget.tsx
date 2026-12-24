import { Icon } from "../../design/Icon";
import type { AgendaGuest } from "../../ipc/bindings";
import { dayWord, span, untilWord, wordsFor } from "../agenda";
import type { AgendaEvent, Words } from "../agenda";
import { AgendaFrame } from "./AgendaFrame";
import type { AgendaProps, AgendaReady } from "./AgendaFrame";
import { callOf, canJoin, initials, isOn } from "./agendaDays";
import { Chip, Quiet } from "./parts";
import { age, ago } from "./words";

const REPLIES: Record<AgendaGuest["reply"], [words: string, tone: string]> = {
  yes: ["Coming", "up"],
  maybe: ["Maybe", "warn"],
  no: ["Not coming", "down"],
  none: ["No answer yet", "none"],
};

/** Join meeting (Figma 196:4821): the call that is on or comes next, and its Join button. */
export function JoinWidget(props: AgendaProps) {
  return (
    <AgendaFrame {...props} icon="video" label={props.size === "S" ? "Video" : "Video call"} name="Join meeting">
      {(ready) => <Join {...props} {...ready} />}
    </AgendaFrame>
  );
}

/** "Started 27 min ago", "21:00, in 10 min", "Tomorrow, 10:00". */
function startWord(call: AgendaEvent, now: number, words: Words): string {
  if (call.startMs <= now) return now - call.startMs < 60_000 ? "Just started" : `Started ${age(now - call.startMs)} ago`;
  const day = dayWord(words, call.startMs, now);
  const time = words.time(new Date(call.startMs));
  return day === "Today" ? `${time}, ${untilWord(words, call, now).toLowerCase()}` : `${day}, ${time}`;
}

function Join({ size, calendar, core, events, now, old, head }: AgendaProps & AgendaReady) {
  const words = wordsFor(calendar.locale, calendar.hour12);
  const call = callOf(events, now);
  if (!call) {
    return (
      <Quiet size={size} head={head()}>
        {old ? `No calls in the next seven days. ${old}` : "No calls in the next seven days"}
      </Quiet>
    );
  }
  const on = isOn(call, now);
  const chip = (
    <Chip accent={on} dot={on}>
      {on ? "Live" : untilWord(words, call, now)}
    </Chip>
  );
  const join = (
    <button
      type="button"
      className="kd-wbtn kd-w-title"
      data-primary={canJoin(call, now) ? "" : undefined}
      aria-label={`Join ${call.title}`}
      onClick={() => {
        if (call.link !== null) core.open(call.link);
      }}
    >
      <Icon name="video" size={16} />
      Join
    </button>
  );
  if (size === "S") {
    return (
      <div className="kd-on" data-size={size} data-gap="8">
        {head(on && chip)}
        <div className="kd-on-call">
          <span className={old ? "kd-w-title kd-on-ink kd-on-clip" : "kd-w-title kd-on-lines"} data-lines="2" dir="auto" title={call.title}>
            {call.title}
          </span>
          <span className="kd-w-label kd-on-quiet kd-on-clip">{startWord(call, now, words)}</span>
          {old && <span className="kd-w-caption kd-on-clip">{old}</span>}
        </div>
        {join}
      </div>
    );
  }
  const day = dayWord(words, call.startMs, now);
  const when = [
    day === "Today" ? null : day,
    span(words, call),
    on ? (now - call.startMs < 60_000 ? "just started" : `started ${ago(call.startMs, now)}`) : null,
  ]
    .filter((part) => part !== null)
    .join(", ");
  const names = call.guests.map((guest) => guest.name).join(", ");
  if (size === "M") {
    return (
      <div className="kd-on" data-size={size}>
        {head(chip)}
        <div className="kd-on-call">
          <span className="kd-w-display-s kd-on-lines" data-lines="2" dir="auto" title={call.title}>
            {call.title}
          </span>
          <span className="kd-w-label kd-on-quiet kd-on-clip">{old ?? when}</span>
        </div>
        <div className="kd-on-foot kd-on-last">
          <span className="kd-on-guests" title={names}>
            {call.guests.length > 0 && (
              <span className="kd-on-faces">
                {call.guests.slice(0, 2).map((guest, at) => (
                  <Face key={at} name={guest.name} />
                ))}
              </span>
            )}
            <span className="kd-w-label kd-on-quiet kd-on-clip" dir="auto">{names}</span>
          </span>
          {join}
        </div>
      </div>
    );
  }
  const more = call.guests.length - 4;
  return (
    <div className="kd-on" data-size={size}>
      {head(chip)}
      <div className="kd-on-call">
        <span className="kd-w-display-m kd-on-lines" data-lines="2" dir="auto" title={call.title}>
          {call.title}
        </span>
        <span className="kd-w-label kd-on-quiet kd-on-clip">{old ?? when}</span>
      </div>
      {call.guests.length > 0 && (
        <ul className="kd-on-people">
          {call.guests.slice(0, more > 0 ? 3 : 4).map((guest, at) => {
            const [reply, tone] = REPLIES[guest.reply];
            return (
              <li key={at} className="kd-on-person" aria-label={`${guest.name}, ${reply.toLowerCase()}`}>
                <Face name={guest.name} />
                <span className="kd-on-row-text">
                  <span className="kd-w-title kd-on-clip" dir="auto">{guest.name}</span>
                  <span className="kd-w-caption kd-on-quiet">{reply}</span>
                </span>
                <span className="kd-on-reply" data-tone-ink={tone} />
              </li>
            );
          })}
          {more > 0 && <li className="kd-w-label kd-on-quiet">{`${String(more + 1)} more`}</li>}
        </ul>
      )}
      <div className="kd-on-join-l kd-on-last">{join}</div>
    </div>
  );
}

function Face({ name }: { name: string }) {
  return (
    <span className="kd-on-face kd-w-caption" aria-hidden="true">
      {initials(name)}
    </span>
  );
}
