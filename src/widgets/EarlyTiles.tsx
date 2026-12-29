// The dock tiles (Figma's Size=Dock) of the widgets that had only S, M and L
// at first: Date, Week number, Analog clock, Battery, Keep awake and Recycle
// Bin. The dock loads them with the first of them it shows
// (dock/DockWidgets.tsx).
import "../design/allIcons";
import type { ReactNode } from "react";
import { lengthText } from "../island/length";
import { Icon } from "../design/Icon";
import { Fit } from "../dock/Small";
import { batteryIcon } from "../design/iconState";
import type { CalendarView } from "../ipc/bindings";
import type { DockWidgetsCore } from "../ipc/core";
import { FACE, handAngles } from "./AnalogClock";
import { timeLine, useBattery } from "./BatteryWidget";
import { minutesLeft, useKeepAwake, useNow } from "./KeepAwakeWidget";
import { itemsText, useBin, useSizes } from "./RecycleBinWidget";
import { asDate, weekNumber } from "./calendar";
import { useTick } from "./local/ticker";
import type { Frame } from "./local/tiles";
import { dayMonth, halfFirst, longDay, shortDay, timeParts, timeWords } from "./local/when";
import { useToday } from "./useToday";
import type { Day } from "./calendar";
import "./EarlyTiles.css";

export type EarlyKind = "date" | "weekNumber" | "analogClock" | "battery" | "keepAwake" | "recycleBin";

interface TileProps {
  calendar: CalendarView;
  core: Pick<DockWidgetsCore, "readBattery" | "keepAwake" | "recycleBin">;
  frame: Frame;
  /** For tests and the design shots: the time now. */
  now?: number | undefined;
}

/** A figure in Display/Dock, its unit in ink 2. */
function Figure({ value, unit }: { value: string; unit?: string | undefined }) {
  return (
    <span className="dock-w-figure">
      {value}
      {unit ? <span className="dock-w-unit">{unit}</span> : null}
    </span>
  );
}

const dayAt = (ms: number): Day => {
  const date = new Date(ms);
  return { year: date.getFullYear(), month: date.getMonth(), date: date.getDate() };
};

/** Figma 169:3093: "Sat 5 Dec". */
function DateTile({ calendar, frame, now }: TileProps) {
  const day = asDate(useToday(now === undefined ? undefined : dayAt(now))).getTime();
  return frame({
    label: longDay(calendar.locale, day),
    children: (
      <>
        <Icon name="calendar" className="dock-w-icon" />
        <Fit figure={shortDay(calendar.locale, day)} short={[dayMonth(calendar.locale, day), String(new Date(day).getDate())]} />
      </>
    ),
  });
}

/** Figma 171:1515: "Week 49". */
function WeekTile({ calendar, frame, now }: TileProps) {
  const day = useToday(now === undefined ? undefined : dayAt(now));
  const week = `Week ${String(weekNumber(day, calendar))}`;
  return frame({
    label: week,
    children: (
      <>
        <Icon name="calendar-week" className="dock-w-icon" />
        <Fit figure={week} />
      </>
    ),
  });
}

/** The dial's diameter in the dock (Figma 169:253). */
const DIAL = 20;

/** One mark or hand of the dial, `from` and `to` in fractions of it, outward from its centre. */
function Mark({ angle, from, to, width }: { angle: number; from: number; to: number; width: number }) {
  return (
    <line
      y1={-from * DIAL}
      y2={-to * DIAL}
      strokeWidth={width}
      strokeLinecap="round"
      transform={`rotate(${angle.toFixed(2)})`}
    />
  );
}

/** Figma 169:252: a small dial with its four main hours, and the time. It moves on once a minute. */
function AnalogTile({ calendar, frame, now: fixedNow }: TileProps) {
  const now = useTick("minute", fixedNow);
  const time = timeParts(calendar, now);
  // The unit stands after the figure, so a half that doesn't is part of the figure.
  const whole = time.half === "" || halfFirst(time);
  const { hour, minute } = handAngles(new Date(now));
  const hand = ({ tip, tail }: { tip: number; tail: number }, angle: number, width: number) => (
    <Mark angle={angle} from={-tail} to={tip} width={width} />
  );
  return frame({
    label: `Analog clock, ${timeWords(time)}`,
    children: (
      <>
        <svg className="dock-w-dial" width={DIAL} height={DIAL} viewBox="-10 -10 20 20" aria-hidden="true">
          <circle className="dock-w-dial-face" r={DIAL / 2} />
          {[0, 90, 180, 270].map((angle) => (
            <Mark key={angle} angle={angle} from={FACE.cardinal.inner} to={FACE.rim} width={1.25} />
          ))}
          {hand(FACE.hourHand, hour, 2.08)}
          {hand(FACE.minuteHand, minute, 1.67)}
          <circle className="dock-w-dial-hub" r={1.67} />
        </svg>
        <Figure value={whole ? timeWords(time) : time.clock} unit={whole ? undefined : ` ${time.half}`} />
      </>
    ),
  });
}

/** Figma 64:1471: the charge, with the tray's battery icon. */
function BatteryTile({ core, frame }: TileProps) {
  const box = useBattery(core.readBattery, undefined);
  if (!box?.battery) {
    return frame({
      label: box ? "This PC has no battery" : "Battery, not known",
      children: (
        <>
          <Icon name="battery" />
          {box ? <Fit figure="No battery" short={["None"]} /> : <Figure value="–" />}
        </>
      ),
    });
  }
  const { battery } = box;
  return frame({
    label: `Battery ${String(battery.percent)}%, ${timeLine(battery)}`,
    children: (
      <>
        <Icon {...batteryIcon(battery, battery.saver)} />
        <Figure value={String(battery.percent)} unit="%" />
      </>
    ),
  });
}

/** Figma 101:863: the time left. A press starts it as the widget's switch does, or stops it. */
function AwakeTile({ core, frame, now: fixedNow }: TileProps) {
  const view = useKeepAwake(core.keepAwake, undefined);
  const until = view?.on ? view.untilMs : null;
  const now = useNow(until ?? null, fixedNow);
  const left = until == null ? null : lengthText(minutesLeft(until, now));
  if (!view) return frame({ label: "Keep awake", children: <Icon name="coffee" className="dock-w-icon" /> });
  const figure = !view.on ? "Off" : (left ?? "On");
  const paused = view.on && view.paused;
  const state = !view.on ? "off" : left === null ? "on until you stop it" : `${left} left`;
  return frame({
    label: `Keep awake, ${state}${paused ? ", paused on battery" : ""}. ${view.on ? "Stop" : "Start"}`,
    onPress: () => {
      if (view.on) core.keepAwake.stop();
      else core.keepAwake.start(view.minutes ?? 60);
    },
    children: (
      <>
        <span className="dock-w-awake" data-side="glyph" data-on={(view.on && !paused) || undefined}>
          <Icon name="coffee" className="dock-w-icon" />
        </span>
        <Figure value={figure} />
        {paused ? <span className="dock-w-label">Paused</span> : null}
      </>
    ),
  });
}

/** Figma 211:2020: how much the bin holds. A press opens it; emptying it stays with the widget, which asks first. */
function BinTile({ calendar, core, frame }: TileProps) {
  const view = useBin(core.recycleBin.read, undefined);
  const { parts } = useSizes(calendar.locale);
  const items = view?.items ?? 0;
  const size = parts(view?.bytes ?? 0);
  const words = !view ? "" : items === 0 ? ", empty" : `, ${size.value} ${size.unit}, ${itemsText(items, calendar.locale)}`;
  return frame({
    label: `Recycle Bin${words}. Open`,
    onPress: core.recycleBin.open,
    children: (
      <>
        <Icon name="trash" className="dock-w-icon" />
        {!view ? (
          <Figure value="–" />
        ) : items === 0 ? (
          <Figure value="Empty" />
        ) : (
          <Figure value={size.value} unit={` ${size.unit}`} />
        )}
      </>
    ),
  });
}

const TILES: Record<EarlyKind, (props: TileProps) => ReactNode> = {
  date: DateTile,
  weekNumber: WeekTile,
  analogClock: AnalogTile,
  battery: BatteryTile,
  keepAwake: AwakeTile,
  recycleBin: BinTile,
};

export function EarlyTile({ kind, ...props }: TileProps & { kind: EarlyKind }) {
  const Tile = TILES[kind];
  return <Tile {...props} />;
}
