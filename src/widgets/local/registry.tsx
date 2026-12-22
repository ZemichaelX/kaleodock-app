import type { ReactNode } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { localesOf } from "../../tray/clock";
import { CalculatorWidget } from "./CalculatorWidget";
import { Glyph } from "./Glyph";
import type { GlyphName } from "./Glyph";
import { TimerWidget } from "./TimerWidget";
import { UnitConverterWidget } from "./UnitConverterWidget";
import { WorldClockWidget, worldStore } from "./WorldClockWidget";
import { marksOf, show } from "./calc";
import { resultOf, sumStore } from "./calculator";
import type { LocalCore } from "./core";
import { prune, useStore } from "./store";
import { useTick } from "./ticker";
import { change, clockOf, left, press, running, timerStore } from "./timers";
import { amount, convert, converterStore, typed, unitOf } from "./units";
import { homeZone, timeFormatter } from "./zones";

/** What a tile in the dock is given: the shell's own frame draws the pill, its menu and its press. */
export type Frame = (tile: { label: string; onPress?: () => void; children: ReactNode }) => ReactNode;

export interface FaceProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  core: LocalCore;
}

export interface TileProps {
  id: number;
  calendar: CalendarView;
  core: LocalCore;
  frame: Frame;
  /** For tests and the design shots. */
  now?: number | undefined;
}

interface LocalWidget {
  /** As the menus and Narrator say it. */
  name: string;
  Face: (props: FaceProps) => ReactNode;
  Tile?: (props: TileProps) => ReactNode;
  /** The prefix its settings are kept under. */
  keeps?: string;
}

/** A tile's icon, figure and words, in the dock sheet's styles (dock/DockWidgets.css). */
function Shown({ icon, figure, words }: { icon: GlyphName; figure: string; words?: string | undefined }) {
  return (
    <>
      <Glyph name={icon} size={20} />
      <span className="dock-w-figure">{figure}</span>
      {words ? <span className="dock-w-label">{words}</span> : null}
    </>
  );
}

function TimerTile({ id, frame, now: fixedNow }: TileProps) {
  const [timers, set] = useStore(timerStore, id, undefined);
  const now = useTick((at) => (timers[0] && running(timers[0], at) ? "second" : null), fixedNow);
  const main = timers[0];
  if (!main) return null;
  const time = clockOf(left(main, now));
  const name = main.name === "" ? "Timer" : main.name;
  return frame({
    label: `${name}, ${time} left. ${running(main, now) ? "Pause" : "Start"}`,
    onPress: () => {
      set((was, at) => change(was, main.id, (timer) => press(timer, at)));
    },
    children: <Shown icon="hourglass" figure={time} words={name} />,
  });
}

function WorldTile({ id, calendar, frame, now: fixedNow }: TileProps) {
  const [places] = useStore(worldStore, id, undefined);
  const now = useTick("minute", fixedNow);
  const place = places[0];
  const time = timeFormatter(calendar.locale, calendar.hour12, place?.zone ?? homeZone())(now);
  return frame({ label: `${place?.name ?? "Here"}, ${time}`, children: <Shown icon="globe-clock" figure={time} words={place?.name} /> });
}

function CalculatorTile({ id, calendar, core, frame }: TileProps) {
  const [sum] = useStore(sumStore, id, undefined);
  const locales = localesOf(calendar.locale);
  const figure = show(resultOf(sum, marksOf(locales)) ?? 0, locales);
  return frame({
    label: `Calculator, ${figure}. Copy`,
    onPress: () => {
      void core.copyText(figure);
    },
    children: <Shown icon="calculator" figure={figure} />,
  });
}

function ConverterTile({ id, calendar, frame }: TileProps) {
  const [{ measure, set }] = useStore(converterStore, id, undefined);
  const locales = localesOf(calendar.locale);
  const now = set[measure];
  const from = unitOf(measure, now.from);
  const to = unitOf(measure, now.to);
  const value = typed(now.text, marksOf(locales)) ?? 0;
  const figure = `${amount(convert(value, from, to), locales)} ${to.symbol}`;
  return frame({ label: `${amount(value, locales)} ${from.many} is ${figure}`, children: <Shown icon="exchange" figure={figure} /> });
}

/** Every local widget in this folder, by its kind (kaleo-core widgets.rs `WidgetKind`). */
export const LOCAL = {
  timer: {
    name: "Timer",
    Face: ({ core, ...face }) => <TimerWidget {...face} takeKeyboard={core.takeKeyboard} />,
    Tile: TimerTile,
    keeps: timerStore.prefix,
  },
  worldClock: {
    name: "World clock",
    Face: ({ core, ...face }) => <WorldClockWidget {...face} search={core.searchCities} takeKeyboard={core.takeKeyboard} />,
    Tile: WorldTile,
    keeps: worldStore.prefix,
  },
  calculator: {
    name: "Calculator",
    Face: ({ core, ...face }) => <CalculatorWidget {...face} takeKeyboard={core.takeKeyboard} copyText={core.copyText} />,
    Tile: CalculatorTile,
    keeps: sumStore.prefix,
  },
  unitConverter: {
    name: "Unit converter",
    Face: ({ core, ...face }) => <UnitConverterWidget {...face} takeKeyboard={core.takeKeyboard} />,
    Tile: ConverterTile,
    keeps: converterStore.prefix,
  },
} satisfies Record<string, LocalWidget>;

export type LocalKind = keyof typeof LOCAL;

const entryOf = (kind: LocalKind): LocalWidget => LOCAL[kind];

export function isLocal(kind: string): kind is LocalKind {
  return Object.hasOwn(LOCAL, kind);
}

/** A local widget's face on the desktop, for the shell's frame (Desktop.tsx). */
export function LocalFace({ kind, ...face }: FaceProps & { kind: LocalKind }) {
  const { Face } = entryOf(kind);
  return <Face {...face} />;
}

/** A local widget's tile in the dock (DockWidgets.tsx); nothing for a kind that has none. */
export function LocalTile({ kind, ...tile }: TileProps & { kind: LocalKind }) {
  const { Tile } = entryOf(kind);
  return Tile ? <Tile {...tile} /> : null;
}

/** Forgets what removed widgets kept, so a new widget given an old id starts fresh. */
export function pruneLocal(items: readonly { id: number; kind: string }[]): void {
  for (const [kind, { keeps }] of Object.entries<LocalWidget>(LOCAL)) {
    if (keeps !== undefined) prune(keeps, items.filter((item) => item.kind === kind).map((item) => item.id));
  }
}
