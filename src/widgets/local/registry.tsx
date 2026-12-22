import { useState } from "react";
import type { ReactNode } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { localesOf } from "../../tray/clock";
import { AlarmWidget } from "./AlarmWidget";
import { Base64Widget } from "./Base64Widget";
import { BluetoothWidget } from "./BluetoothWidget";
import { BreakWidget } from "./BreakWidget";
import { BreathWidget } from "./BreathWidget";
import { BrightnessWidget, screenName, useScreens } from "./BrightnessWidget";
import { CalculatorWidget } from "./CalculatorWidget";
import { ClockWidget } from "./ClockWidget";
import { CodesWidget } from "./CodesWidget";
import { ColourWidget } from "./ColourWidget";
import { ContrastWidget } from "./ContrastWidget";
import { ControllerWidget } from "./ControllerWidget";
import { EyeWidget } from "./EyeWidget";
import { Glyph } from "./Glyph";
import type { GlyphName } from "./Glyph";
import { HeadphonesWidget, headphonesOf } from "./HeadphonesWidget";
import { HolidaysWidget, inDays } from "./HolidaysWidget";
import { JsonWidget, useJson } from "./JsonWidget";
import { NetworkWidget } from "./NetworkWidget";
import { PaletteWidget } from "./PaletteWidget";
import { QuickNoteWidget } from "./QuickNoteWidget";
import { StandWidget } from "./StandWidget";
import { StickyWidget } from "./StickyWidget";
import { SunWidget } from "./SunWidget";
import { TimeUntilWidget } from "./TimeUntilWidget";
import { TimeZonesWidget, zonesStore } from "./TimeZonesWidget";
import { TimerWidget } from "./TimerWidget";
import { TodosWidget } from "./TodosWidget";
import { TripWidget } from "./TripWidget";
import { UnitConverterWidget } from "./UnitConverterWidget";
import { UptimeWidget } from "./UptimeWidget";
import { UuidWidget, useUuids } from "./UuidWidget";
import { WarmWidget, useWarm, warmWhen } from "./WarmWidget";
import { WaterWidget } from "./WaterWidget";
import { WifiWidget, wifiWords } from "./WifiWidget";
import { WorldClockWidget, worldStore } from "./WorldClockWidget";
import { HOURS, standingHours, useUse } from "./activity";
import { alarmStore, comingRings, ringingNow, stop } from "./alarms";
import { convert as recode, guess, length } from "./base64";
import { STAND, breakDay, breakStore, standStore } from "./breaks";
import { WORDS, phase, useBreath } from "./breath";
import { marksOf, show } from "./calc";
import { resultOf, sumStore } from "./calculator";
import type { LocalCore } from "./core";
import { countdownStore, leftUntil } from "./countdowns";
import { padsOf, useDevices } from "./devices";
import { eveningStore, nightsOf } from "./evening";
import { eyeDay, eyeStore } from "./eyes";
import { comingHolidays, regionOf, regionStore, useHolidays } from "./holidays";
import { useHome } from "./home";
import { lineFor, ratioText } from "./colour";
import { Swatch, usePicks } from "./colourParts";
import { pairName, pairStore, paletteStore, ratioOf } from "./palettes";
import { countText } from "./json";
import { signalIcon, speedNow, speedParts, speedText, useLinks, useRadios } from "./network";
import { lineOf, noteStore } from "./notes";
import { stickyStore } from "./stickies";
import { prune, useStore } from "./store";
import { nextSun } from "./sunday";
import { useTick } from "./ticker";
import { change, clockOf, left, press, running, timerStore } from "./timers";
import { amount, convert, converterStore, typed, unitOf } from "./units";
import { sinceText, useUptime } from "./uptime";
import { useCopied } from "./useCopied";
import { shortUuid, uuidStore } from "./uuids";
import { kept, todoStore, undone } from "./todos";
import { tripStore } from "./trips";
import { addGlass, poured, today, waterStore } from "./water";
import { daysBetween, midnight, spanText, timeText, untilMinute } from "./when";
import { aheadText, homeZone, timeFormatter, zoneTime } from "./zones";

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
function Shown({ icon, figure, words }: { icon?: GlyphName; figure: string; words?: string | undefined }) {
  return (
    <>
      {icon ? <Glyph name={icon} size={20} /> : null}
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

function ClockTile({ calendar, frame, now: fixedNow }: TileProps) {
  const time = timeText(calendar, useTick("minute", fixedNow));
  return frame({ label: `Clock, ${time}`, children: <Shown figure={time} /> });
}

function AlarmTile({ id, calendar, core, frame, now: fixedNow }: TileProps) {
  const [alarms, set] = useStore(alarmStore, id, undefined);
  const now = useTick("minute", fixedNow);
  const ringing = ringingNow(alarms, now);
  if (ringing) {
    return frame({
      label: "Alarm ringing. Stop",
      onPress: () => {
        set(stop);
        void core.hush?.();
      },
      children: <Shown icon="alarm" figure={timeText(calendar, ringing.at)} words="Stop" />,
    });
  }
  const next = comingRings(alarms, now)[0];
  const time = next ? timeText(calendar, next.at) : "Off";
  return frame({ label: next ? `Next alarm, ${time}` : "Alarm, off", children: <Shown icon="alarm" figure={time} /> });
}

function SunTile({ calendar, core, frame, now: fixedNow }: TileProps) {
  const now = useTick("minute", fixedNow);
  const { spot } = useHome(core.searchCities, undefined);
  const next = spot ? nextSun(now, spot) : null;
  const time = next ? timeText(calendar, next.at) : "None";
  const word = next?.kind === "set" ? "Sunset" : "Sunrise";
  return frame({ label: `${word}, ${time}`, children: <Shown icon={next?.kind === "set" ? "sunset" : "sunrise"} figure={time} /> });
}

function UntilTile({ id, frame, now: fixedNow }: TileProps) {
  const [list] = useStore(countdownStore, id, undefined);
  const now = useTick("minute", fixedNow);
  const main = list[0];
  if (!main) return null;
  const left = main.at <= now ? "Now" : spanText(untilMinute(main.at, now));
  return frame({ label: `Time until ${main.name === "" ? "your date" : main.name}, ${left}`, children: <Shown icon="timer" figure={left} /> });
}

function ZonesTile({ id, calendar, frame, now: fixedNow }: TileProps) {
  const [places] = useStore(zonesStore, id, undefined);
  const now = useTick("minute", fixedNow);
  const place = places[0];
  if (!place) return null;
  const time = `${place.name} ${timeText(calendar, now, place.zone)}`;
  const ahead = aheadText(zoneTime(place.zone, homeZone(), now).ahead);
  return frame({
    label: `${time}, ${ahead}`,
    children: (
      <>
        <Glyph name="globe" size={20} />
        <span className="dock-w-label kl-tile-name">{time}</span>
        <span className="dock-w-label">{ahead}</span>
      </>
    ),
  });
}

function TripTile({ id, frame, now: fixedNow }: TileProps) {
  const [trip] = useStore(tripStore, id, undefined);
  const now = useTick("minute", fixedNow);
  const days = trip ? leftUntil(trip.at, now).days : 0;
  const left = `${String(days)} ${days === 1 ? "day" : "days"}`;
  return frame({
    label: trip ? `${trip.place}, ${left}` : "Trip countdown, no trip yet",
    children: (
      <>
        <Glyph name="suitcase" size={20} />
        <span className="dock-w-label kl-tile-name">{trip ? trip.place : "No trip yet"}</span>
        {trip ? <span className="dock-w-label">{left}</span> : null}
      </>
    ),
  });
}

function TodosTile({ frame, now: fixedNow }: TileProps) {
  const [saved] = useStore(todoStore, 0, undefined);
  const now = useTick(saved.length > 0 ? "minute" : null, fixedNow);
  const list = kept(saved, now);
  const left = undone(list).length;
  const figure = list.length === 0 ? "No to-dos" : left === 0 ? "All done" : `${String(left)} left`;
  return frame({ label: `To-dos, ${figure}`, children: <Shown icon="checkbox" figure={figure} /> });
}

function NoteTile({ frame }: TileProps) {
  const [notes] = useStore(noteStore, 0, undefined);
  const line = notes[0] ? lineOf(notes[0]) : "";
  return frame({
    label: line === "" ? "Quick note, empty" : `Note: ${line}`,
    children: (
      <>
        <Glyph name="note" size={20} />
        <span className="dock-w-label kl-tile-name">{line === "" ? "No note yet" : line}</span>
      </>
    ),
  });
}

function StickyTile({ id, frame }: TileProps) {
  const [notes] = useStore(stickyStore, id, undefined);
  const figure = notes.length === 0 ? "No notes" : notes.length === 1 ? "1 note" : `${String(notes.length)} notes`;
  return frame({ label: `Sticky notes, ${figure}`, children: <Shown icon="note" figure={figure} /> });
}

function HolidaysTile({ id, calendar, frame, now: fixedNow }: TileProps) {
  const [picked] = useStore(regionStore, id, undefined);
  const table = useHolidays(undefined);
  const now = useTick("minute", fixedNow);
  const region = picked ?? regionOf(calendar.locale);
  const next = table && region !== null ? comingHolidays(table, region, now, 1)[0] : undefined;
  if (!next) return frame({ label: "Holidays", children: <Shown icon="calendar" figure={table ? "No list" : ""} /> });
  const days = daysBetween(now, next.at);
  const figure = days === 0 ? "Today" : days === 1 ? "Tomorrow" : `${String(days)} days`;
  return frame({
    label: `${next.name}, ${inDays(days)}`,
    children: (
      <>
        <Glyph name="calendar" size={20} />
        <span className="dock-w-figure">{figure}</span>
        <span className="dock-w-label kl-tile-words">{next.name}</span>
      </>
    ),
  });
}

function BreakTile({ id, calendar, core, frame, now: fixedNow }: TileProps) {
  const [breaks] = useStore(breakStore, id, undefined);
  const now = useTick("minute", fixedNow);
  const { on, due } = breakDay(breaks, useUse(core.readUse, now, undefined), now);
  const figure = on ? "On a break" : untilMinute(due, now) <= 0 ? "Now" : timeText(calendar, due);
  return frame({ label: on ? figure : `Next break, ${figure}`, children: <Shown icon="coffee" figure={figure} words={on ? undefined : "break"} /> });
}

function StandTile({ core, frame, now: fixedNow }: TileProps) {
  const now = useTick("minute", fixedNow);
  const hours = standingHours(useUse(core.readUse, now, undefined), STAND, now);
  const figure = `${String(hours.filter(({ stood }) => stood).length)} of ${String(HOURS)}`;
  return frame({ label: `Stand up, ${figure} hours`, children: <Shown icon="person-standing" figure={figure} words="hours" /> });
}

function EyeTile({ id, calendar, core, frame, now: fixedNow }: TileProps) {
  const [eyes] = useStore(eyeStore, id, undefined);
  const now = useTick("minute", fixedNow);
  const time = timeText(calendar, eyeDay(eyes, useUse(core.readUse, now, undefined), now).due);
  return frame({ label: `Next eye rest, ${time}`, children: <Shown icon="eye" figure={time} words="rest" /> });
}

function WaterTile({ calendar, frame, now: fixedNow }: TileProps) {
  const [water, set] = useStore(waterStore, 0, undefined);
  const now = useTick("minute", fixedNow);
  const had = poured(today(water, now).length, water.glass, calendar.locale);
  const goal = poured(water.goal, water.glass, calendar.locale).figure;
  const figure = `${had.figure} ${had.unit}`;
  return frame({
    label: `Water, ${figure} of ${goal}. Add a glass`,
    onPress: () => {
      set(addGlass);
    },
    children: <Shown icon="water" figure={figure} words={`of ${goal}`} />,
  });
}

function BreathTile({ frame, now: fixedNow }: TileProps) {
  const { breath, now, session, press } = useBreath(undefined, undefined, fixedNow);
  const words = `${String(breath.minutes)} min`;
  return frame({
    label: session ? "Breathing. Stop" : `Breathe, ${words}. Start`,
    onPress: press,
    children: <Shown icon="leaf" figure={session ? WORDS[phase(session, now)] : "Breathe"} words={session ? clockOf(Math.min(session.to - now, session.to - session.from)) : words} />,
  });
}

function JsonTile({ core, frame }: TileProps) {
  const [pasted, paste] = useJson(core.pasteText, undefined);
  const json = pasted === null || typeof pasted === "string" ? null : pasted.json;
  const figure = pasted === null ? "JSON" : json === null ? (pasted === "long" ? "Too long" : "No text") : json.ok ? "Valid" : "Not valid";
  const words = pasted === null ? "Check" : json === null ? undefined : json.ok ? countText(json) : `Line ${String(json.line)}`;
  return frame({
    label: `JSON formatter${pasted === null ? "" : `, ${figure}${words ? `, ${words}` : ""}`}. Check the clipboard`,
    onPress: paste,
    children: <Shown icon="braces" figure={figure} words={words} />,
  });
}

/** Turns what is on the clipboard into Base64 or back, and copies the result. */
function Base64Tile({ core, frame }: TileProps) {
  const [done, setDone] = useState<{ figure: string; words?: string } | null>(null);
  const press = async () => {
    const text = await core.pasteText?.();
    if (!text) {
      setDone({ figure: "No text" });
      return;
    }
    const mode = guess(text);
    const coded = recode(text, mode);
    if (coded.kind !== "text") return;
    await core.copyText(coded.text);
    setDone({ figure: mode === "decode" ? "Decoded" : "Encoded", words: `${String(length(coded.text))} chars` });
  };
  return frame({
    label: `Base64${done ? `, ${done.figure}${done.words ? `, ${done.words}, copied` : ""}` : ""}. Convert the clipboard`,
    onPress: () => {
      void press().catch(() => {
        setDone({ figure: "No text" });
      });
    },
    children: <Shown icon="exchange" figure={done?.figure ?? "Base64"} words={done ? done.words : "Convert"} />,
  });
}

function UuidTile({ id, core, frame }: TileProps) {
  const { uuids, copy, copied } = useUuids(id, core.copyText, undefined);
  return frame({
    label: `UUID ${uuids.id}. Copy`,
    onPress: copy,
    children: (
      <>
        <Glyph name="key" size={20} />
        <span className="kl-tile-code">{shortUuid(uuids.id)}</span>
        {copied ? <Glyph name="check" size={16} /> : null}
      </>
    ),
  });
}

/** `picks`: the tile picks a new colour; otherwise it copies the last one. */
function ColourTile({ core, frame, picks }: TileProps & { picks: boolean }) {
  // The dock never takes the keyboard.
  const { all, copied, copy, pick } = usePicks(core.copyText, undefined, undefined);
  const hex = all.picks[0]?.hex;
  const press = picks || hex === undefined ? pick : () => { copy(hex); };
  return frame({
    label: `${picks ? "Colour picker" : "Colour codes"}${hex === undefined ? "" : `, ${hex}`}. ${picks || hex === undefined ? "Pick a colour" : "Copy"}`,
    onPress: press,
    children: hex === undefined ? (
      <Shown icon="eyedropper" figure="Pick" words="a colour" />
    ) : (
      <>
        <Swatch hex={hex} className="kl-tile-swatch" />
        <span className="kl-tile-code">{copied === hex ? "Copied" : hex}</span>
      </>
    ),
  });
}

function PaletteTile({ id, core, frame }: TileProps) {
  const [{ name, colours }] = useStore(paletteStore, id, undefined);
  const [copied, copy] = useCopied(core.copyText);
  return frame({
    label: `${name}, ${colours.map((one) => one.name).join(", ")}. Copy all`,
    onPress: () => {
      copy(colours.map(lineFor).join("\n"));
    },
    children: (
      <>
        <Glyph name={copied ? "check" : "palette"} size={20} />
        <span className="kl-tile-strip">
          {colours.map(({ hex }, at) => (
            <Swatch key={at} hex={hex} className="" />
          ))}
        </span>
      </>
    ),
  });
}

function ContrastTile({ id, frame }: TileProps) {
  const [[main]] = useStore(pairStore, id, undefined);
  if (!main) return null;
  const figure = `${ratioText(ratioOf(main))}:1`;
  return frame({ label: `Contrast, ${pairName(main)}, ${figure}`, children: <Shown icon="eye" figure={figure} /> });
}

function BrightnessTile({ core, frame }: TileProps) {
  const [view] = useScreens(core, undefined);
  const main = view?.screens[0];
  const figure = main ? `${String(main.percent)}%` : "–";
  return frame({ label: main ? `Brightness, ${screenName(main)}, ${figure}` : "Brightness, not known", children: <Shown icon="sun" figure={figure} /> });
}

function WarmTile({ calendar, core, frame, now: fixedNow }: TileProps) {
  const [evening] = useStore(eveningStore, 0, undefined);
  const [on, turn] = useWarm(core, undefined);
  const { spot } = useHome(core.searchCities, undefined);
  const now = useTick("minute", fixedNow);
  const when = warmWhen(calendar, on, nightsOf(evening, spot, midnight(now)), now);
  const figure = on ? "On" : "Off";
  return frame({
    label: `Warm screen ${figure.toLowerCase()}${when === undefined ? "" : on ? ` ${when}` : `, on ${when}`}. Turn ${on ? "off" : "on"}`,
    onPress: () => {
      turn(!on);
    },
    children: <Shown icon="sunset" figure={figure} words={when} />,
  });
}

function UptimeTile({ calendar, core, frame, now: fixedNow }: TileProps) {
  const now = useTick("minute", fixedNow);
  const uptime = useUptime(core.readUptime, false, now, undefined);
  if (!uptime) return frame({ label: "Uptime, not known", children: <Shown icon="history" figure="–" /> });
  const figure = spanText(Math.max(0, now - uptime.since));
  return frame({ label: `Uptime ${figure}, ${sinceText(calendar, uptime.since, now).toLowerCase()}`, children: <Shown icon="history" figure={figure} /> });
}

function NetworkTile({ calendar, core, frame }: TileProps) {
  const links = useLinks(core, null, undefined);
  const link = links?.find(({ main }) => main) ?? links?.[0];
  if (!link) return frame({ label: links ? "Network, not connected" : "Network, not known", children: <Shown icon="download" figure="–" /> });
  const { down, up } = speedNow(link);
  const { figure, unit } = speedParts(calendar.locale, down, true);
  return frame({ label: `Network, ${speedText(calendar.locale, down)} down, ${speedText(calendar.locale, up)} up`, children: <Shown icon="download" figure={`${figure} ${unit}`} /> });
}

function WifiTile({ core, frame }: TileProps) {
  const [radios] = useRadios(core, undefined);
  const link = useLinks(core, null, undefined)?.find(({ wireless }) => wireless);
  const words = wifiWords(radios, link);
  const on = radios?.wifi === "on";
  return frame({
    label: `Wi-Fi, ${words.toLowerCase() === words || link ? words : words.toLowerCase()}. Choose a network`,
    onPress: () => {
      core.openSettings?.("wifi");
    },
    children: <Shown icon={!on ? "wifi-off" : link ? signalIcon(link.bars) : "wifi-no-internet"} figure={words} />,
  });
}

function BluetoothTile({ core, frame }: TileProps) {
  const [radios] = useRadios(core, undefined);
  const connected = useDevices(core, undefined)?.devices.filter((device) => device.connected).length ?? 0;
  const on = radios?.bluetooth === "on";
  return frame({
    label: `Bluetooth ${on ? `on, ${String(connected)} connected` : "off"}. Open its settings`,
    onPress: () => {
      core.openSettings?.("bluetooth");
    },
    children: on && connected > 0 ? <Shown icon="bluetooth" figure={String(connected)} words="connected" /> : <Shown icon={on ? "bluetooth" : "bluetooth-off"} figure={on ? "On" : "Off"} />,
  });
}

function HeadphonesTile({ core, frame }: TileProps) {
  const main = headphonesOf(useDevices(core, undefined))?.[0];
  const battery = main?.connected ? main.battery : null;
  const figure = battery === null ? "–" : `${String(battery)}%`;
  return frame({ label: main ? `${main.name}, ${battery === null ? (main.connected ? "battery not known" : "not connected") : figure}` : "No headphones", children: <Shown icon="headphones" figure={figure} /> });
}

function ControllerTile({ core, frame }: TileProps) {
  const read = useDevices(core, undefined);
  const main = read ? padsOf(read)[0] : undefined;
  return frame({ label: main ? `${main.name}, ${main.share === null ? main.by.toLowerCase() : main.figure}` : "No controller connected", children: <Shown icon="gamepad" figure={main?.figure ?? "–"} /> });
}

/** Every local widget in this folder, by its kind (kaleo-core widgets.rs `WidgetKind`). */
export const LOCAL = {
  timer: {
    name: "Timer",
    Face: ({ core, ...face }) => <TimerWidget {...face} takeKeyboard={core.takeKeyboard} setRings={core.setRings} />,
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
  clock: {
    name: "Clock",
    Face: ({ size, calendar, core }) => <ClockWidget size={size} calendar={calendar} search={core.searchCities} takeKeyboard={core.takeKeyboard} />,
    Tile: ClockTile,
  },
  alarm: {
    name: "Alarm",
    Face: AlarmWidget,
    Tile: AlarmTile,
    keeps: alarmStore.prefix,
  },
  sun: {
    name: "Sunrise and sunset",
    Face: ({ size, calendar, core }) => <SunWidget size={size} calendar={calendar} search={core.searchCities} takeKeyboard={core.takeKeyboard} />,
    Tile: SunTile,
  },
  timeUntil: {
    name: "Time until",
    Face: ({ core, ...face }) => <TimeUntilWidget {...face} takeKeyboard={core.takeKeyboard} />,
    Tile: UntilTile,
    keeps: countdownStore.prefix,
  },
  timeZones: {
    name: "Time zones",
    Face: ({ core, ...face }) => <TimeZonesWidget {...face} takeKeyboard={core.takeKeyboard} />,
    Tile: ZonesTile,
    keeps: zonesStore.prefix,
  },
  trip: {
    name: "Trip countdown",
    Face: ({ core, ...face }) => <TripWidget {...face} takeKeyboard={core.takeKeyboard} />,
    Tile: TripTile,
    keeps: tripStore.prefix,
  },
  // To-dos and notes are the user's own work: they stay when a widget is removed.
  todos: {
    name: "To-dos",
    Face: ({ size, calendar, core }) => <TodosWidget size={size} calendar={calendar} takeKeyboard={core.takeKeyboard} />,
    Tile: TodosTile,
  },
  quickNote: {
    name: "Quick note",
    Face: ({ size, calendar, core }) => <QuickNoteWidget size={size} calendar={calendar} takeKeyboard={core.takeKeyboard} />,
    Tile: NoteTile,
  },
  stickyNote: {
    name: "Sticky note",
    Face: ({ core, ...face }) => <StickyWidget {...face} takeKeyboard={core.takeKeyboard} />,
    Tile: StickyTile,
    keeps: stickyStore.prefix,
  },
  holidays: {
    name: "Holidays",
    Face: ({ core, ...face }) => <HolidaysWidget {...face} takeKeyboard={core.takeKeyboard} />,
    Tile: HolidaysTile,
    keeps: regionStore.prefix,
  },
  breakReminder: {
    name: "Break reminder",
    Face: BreakWidget,
    Tile: BreakTile,
    keeps: breakStore.prefix,
  },
  // One log of the day for every widget, so a second one doesn't start at nothing.
  water: {
    name: "Water",
    Face: WaterWidget,
    Tile: WaterTile,
  },
  standUp: {
    name: "Stand up",
    Face: StandWidget,
    Tile: StandTile,
    keeps: standStore.prefix,
  },
  breathing: {
    name: "Breathing",
    Face: ({ size }) => <BreathWidget size={size} />,
    Tile: BreathTile,
  },
  eyeRest: {
    name: "Eye rest",
    Face: EyeWidget,
    Tile: EyeTile,
    keeps: eyeStore.prefix,
  },
  jsonFormatter: {
    name: "JSON formatter",
    Face: ({ size, core }) => <JsonWidget size={size} core={core} />,
    Tile: JsonTile,
  },
  base64: {
    name: "Base64",
    Face: ({ size, core }) => <Base64Widget size={size} core={core} />,
    Tile: Base64Tile,
  },
  uuid: {
    name: "UUID",
    Face: UuidWidget,
    Tile: UuidTile,
    keeps: uuidStore.prefix,
  },
  colourPicker: {
    name: "Colour picker",
    Face: ({ size, core }) => <ColourWidget size={size} core={core} />,
    Tile: (props) => <ColourTile {...props} picks />,
  },
  colourCodes: {
    name: "Colour codes",
    Face: CodesWidget,
    Tile: (props) => <ColourTile {...props} picks={false} />,
  },
  palette: {
    name: "Palette",
    Face: PaletteWidget,
    Tile: PaletteTile,
    keeps: paletteStore.prefix,
  },
  contrastChecker: {
    name: "Contrast checker",
    Face: ContrastWidget,
    Tile: ContrastTile,
    keeps: pairStore.prefix,
  },
  brightness: {
    name: "Brightness",
    Face: ({ size, calendar, core }) => <BrightnessWidget size={size} calendar={calendar} core={core} />,
    Tile: BrightnessTile,
  },
  // One tint, so one set of hours for every widget.
  warmScreen: {
    name: "Warm screen",
    Face: WarmWidget,
    Tile: WarmTile,
  },
  uptime: {
    name: "Uptime",
    Face: ({ size, calendar, core }) => <UptimeWidget size={size} calendar={calendar} core={core} />,
    Tile: UptimeTile,
  },
  networkSpeed: {
    name: "Network speed",
    Face: ({ size, calendar, core }) => <NetworkWidget size={size} calendar={calendar} core={core} />,
    Tile: NetworkTile,
  },
  wifi: {
    name: "Wi-Fi",
    Face: ({ size, calendar, core }) => <WifiWidget size={size} calendar={calendar} core={core} />,
    Tile: WifiTile,
  },
  bluetooth: {
    name: "Bluetooth",
    Face: ({ size, calendar, core }) => <BluetoothWidget size={size} calendar={calendar} core={core} />,
    Tile: BluetoothTile,
  },
  headphoneBattery: {
    name: "Headphone battery",
    Face: ({ size, calendar, core }) => <HeadphonesWidget size={size} calendar={calendar} core={core} />,
    Tile: HeadphonesTile,
  },
  controllerBattery: {
    name: "Controller battery",
    Face: ({ size, core }) => <ControllerWidget size={size} core={core} />,
    Tile: ControllerTile,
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
