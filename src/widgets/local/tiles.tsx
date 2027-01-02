// The local widgets' tiles in the dock, which loads them with the first one
// it shows (dock.tsx). Nothing here may import a widget or parts.tsx: it
// would load all of them (tiles.test.ts).
import "../../design/allIcons";
import { useState } from "react";
import type { ReactNode } from "react";
import { lengthText } from "../../island/length";
import type { CalendarView } from "../../ipc/bindings";
import { Fit, Small } from "../../dock/Small";
import { brief } from "../../dock/brief";
import { useCoreValue } from "../../ipc/useCoreValue";
import { localesOf } from "../../tray/clock";
import { Glyph } from "./Glyph";
import type { GlyphName } from "./Glyph";
import { HOURS, standingHours, useUse } from "./activity";
import { comingRings, ringingNow, useAlarms } from "./alarms";
import { convert as recode, guess, length } from "./base64";
import { STAND, breakDay, breakStore } from "./breaks";
import { WORDS, phase, useBreath } from "./breath";
import { marksOf, show } from "./calc";
import { resultOf, sumStore } from "./calculator";
import type { ObsCore } from "../online/obs";
import type { LocalCore } from "./core";
import { loadQuotes, loadWords, placeFor, shortQuote, skipStore, useList } from "./daily";
import { countdownStore, leftUntil } from "./countdowns";
import { asOf } from "./newYear";
import { useCapacity, wearOf } from "./capacity";
import { useDisks } from "./disks";
import { heatText, useGpu } from "./gpu";
import { megaText } from "./sizes";
import { headphonesOf, padsOf, useDevices } from "./devices";
import { eveningStore, nightsOf } from "./evening";
import { eyeDay, eyeStore } from "./eyes";
import { inDays, comingHolidays, regionOf, regionStore, useHolidays } from "./holidays";
import { useHome } from "./home";
import { lineFor, ratioText } from "./colour";
import { pairName, pairStore, paletteStore, ratioOf } from "./palettes";
import { countText } from "./json";
import { signalIcon, speedNow, speedParts, speedText, useLinks, useRadios, wifiWords } from "./network";
import { countText as eventsText, eventsOn, useMonth } from "./month";
import { lineOf, noteStore } from "./notes";
import { stickyStore } from "./stickies";
import { useAnswers } from "./rings";
import { useStore } from "./store";
import { nextSun } from "./sunday";
import { useTick } from "./ticker";
import { change, clockOf, left, press, running, timerStore } from "./timers";
import { amount, convert, converterStore, typed, unitOf } from "./units";
import { sinceText, useUptime } from "./uptime";
import { useCopied } from "./useCopied";
import { shortUuid } from "./uuids";
import { kept, todoStore, undone } from "./todos";
import { tripStore } from "./trips";
import { addGlass, poured, today, waterStore } from "./water";
import { dayMonth, daysBetween, longDay, midnight, spanText, timeText, untilMinute } from "./when";
import { aheadText, timeFormatter, zoneTime } from "./zones";
import { screenName, useScreens } from "./screens";
import { useJson } from "./useJson";
import { worldStore, zonesStore } from "./places";
import { useUuids } from "./useUuids";
import { useWarm, warmWhen } from "./warm";
import { mainOutput, nextOutput, outputIcon, REFUSED, turned, useSounds, useVolume, volumeIcon, volumeText } from "./sound";
import { leftOf, useSleep } from "./sleep";
import { agoText, usePlayed } from "./played";
import { quietText, useQuiet } from "./quiet";
import { levelText, useMix } from "./mix";
import { clockOf as playedClock, gameWords, lastSession, useArt, useGames, useStart } from "./games";
import { bareName, countToday, dayOrTime, shotName, useFileCopied, useFiles, sizeText } from "./files";
import { downloadWords, leftText, percentOf, useDownloads } from "./downloads";
import { usePlaying } from "./track";
import { Wave } from "./WaveBars";
import type { WaveBox } from "./wave";
import { Swatch } from "./Swatch";
import { usePicks } from "./usePicks";
import { AppIcon } from "./AppIcon";
import { NO_MIC, commandOf, commandStore, useCommands } from "./commands";
import { launchStore, shownApps, useApps } from "./launcher";
import { CANT_READ, CANT_READ_LABEL, useUnread } from "./unread";
import { hoursText, todayTimes, useUsage } from "./usage";
import { countText as tokenText, useClaude } from "./claude";
import { apartText, repoStore, useRepo } from "./git";
import { devServers, fullName, nameOf, usePorts } from "./ports";
import { clipOf, useClips } from "./clips";
import { useDocker } from "./docker";
import { sizeWords } from "./ruler";
import { NotificationsTile } from "../../notifications/NotificationsTile";
import { UNREAD } from "../../notifications/widgetCore";
import { useHeard } from "./useHeard";
import { exportCount, exportSpeed, standing, useExports, useFolders } from "./exports";
import { ShelfDockTile } from "../../shelf/ShelfDockTile";
import { NO_SHELF } from "../../shelf/shelfCore";
import type { PanelOpener } from "../../ipc/core";
import { useOpenApp } from "./openApp";
import "./tiles.css";
import { homeZone } from "../../zone/dates";

const NO_BLUETOOTH = "This PC has no Bluetooth";

/** What a tile in the dock is given: the shell's own frame draws the pill, its menu and its press. */
export type Frame = (tile: {
  label: string;
  onPress?: () => void;
  /** The tile opens a panel above itself: a press on it is its own, so its click closes the panel. */
  opener?: PanelOpener;
  /** The wheel over the tile, a step at a time. */
  onTurn?: (up: boolean) => void;
  children: ReactNode;
}) => ReactNode;

export interface TileProps {
  id: number;
  calendar: CalendarView;
  core: LocalCore;
  frame: Frame;
  /** For tests and the design shots. */
  now?: number | undefined;
}

/** A tile's icon; a few have it in the accent. */
function Face({ name, accent }: { name: GlyphName; accent?: boolean | undefined }) {
  return <Glyph name={name} size={20} className={accent ? "kl-tile-icon kl-tile-accent" : "kl-tile-icon"} />;
}

/**
 * A tile's icon, figure and words, in the dock sheet's styles
 * (dock/DockWidgets.css). A small tile, on a side dock, leaves the words
 * out, and writes the first of `short` that fits when the figure doesn't.
 */
function Shown({ icon, accent, figure, words, short }: { icon?: GlyphName; accent?: boolean; figure: string; words?: string | undefined; short?: readonly string[] }) {
  return (
    <>
      {icon ? <Face name={icon} accent={accent} /> : null}
      <Fit className="kl-tile-figure" figure={figure} short={short} />
      {words ? <span className="dock-w-label kl-tile-rest">{words}</span> : null}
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
    children: <Shown icon="hourglass" accent figure={time} short={[spanText(left(main, now))]} words={name} />,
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
    children: <Shown icon="calculator" figure={figure} short={brief(resultOf(sum, marksOf(locales)) ?? 0, locales)} />,
  });
}

function ConverterTile({ id, calendar, frame }: TileProps) {
  const [{ measure, set }] = useStore(converterStore, id, undefined);
  const locales = localesOf(calendar.locale);
  const now = set[measure];
  const from = unitOf(measure, now.from);
  const to = unitOf(measure, now.to);
  const value = typed(now.text, marksOf(locales)) ?? 0;
  const result = convert(value, from, to);
  const figure = `${amount(result, locales)} ${to.symbol}`;
  const short = brief(result, locales);
  return frame({ label: `${amount(value, locales)} ${from.many} is ${figure}`, children: <Shown icon="exchange" figure={figure} short={[...short.map((one) => `${one} ${to.symbol}`), ...short]} /> });
}

function ClockTile({ calendar, frame, now: fixedNow }: TileProps) {
  const time = timeText(calendar, useTick("minute", fixedNow));
  return frame({
    label: `Clock, ${time}`,
    children: (
      <>
        <Small icon="clock" />
        <Shown figure={time} />
      </>
    ),
  });
}

function AlarmTile({ id, calendar, core, frame, now: fixedNow }: TileProps) {
  useAnswers(id, core.alarm);
  const now = useTick("minute", fixedNow);
  const [alarms] = useAlarms(id, now);
  const ringing = ringingNow(alarms, now);
  if (ringing) {
    return frame({
      label: "Alarm ringing. Stop",
      onPress: () => {
        void core.alarm?.stop(id);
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
  const { spot, looking } = useHome(core.searchCities, undefined);
  // Picked in the widget: the dock has no field to type a city in.
  if (!spot && !looking) return frame({ label: "Sunrise and sunset. Set your city on the desktop widget", children: <Shown icon="sunrise" figure="No city yet" short={["None"]} /> });
  const next = spot ? nextSun(now, spot) : null;
  const time = next ? timeText(calendar, next.at) : looking ? "–" : "None";
  const word = next?.kind === "set" ? "Sunset" : "Sunrise";
  return frame({ label: `${word}, ${time}`, children: <Shown icon={next?.kind === "set" ? "sunset" : "sunrise"} figure={time} /> });
}

function UntilTile({ id, frame, now: fixedNow }: TileProps) {
  const [list] = useStore(countdownStore, id, undefined);
  const now = useTick("minute", fixedNow);
  const main = asOf(list, now)[0];
  if (!main) return null;
  const left = main.at <= now ? "Now" : spanText(untilMinute(main.at, now));
  return frame({ label: `Time until ${main.name === "" ? "your date" : main.name}, ${left}`, children: <Shown icon="calendar-clock" figure={left} /> });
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
        <Face name="globe" />
        <span className="dock-w-label kl-tile-name">{time}</span>
        <span className="dock-w-label">{ahead}</span>
        <Small forms={[timeText(calendar, now, place.zone)]} />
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
        <Face name="suitcase" />
        <span className="dock-w-label kl-tile-name">{trip ? trip.place : "No trip yet"}</span>
        {trip ? <span className="dock-w-label">{left}</span> : null}
        <Small forms={[trip ? left : "No trip"]} />
      </>
    ),
  });
}

function TodosTile({ frame, now: fixedNow }: TileProps) {
  const [saved] = useStore(todoStore, 0, undefined);
  const now = useTick(saved.length > 0 ? "minute" : null, fixedNow);
  const list = kept(saved, now);
  const left = undone(list).length;
  const figure = list.length === 0 ? "No to-dos yet" : left === 0 ? "All done" : `${String(left)} left`;
  return frame({ label: `To-dos, ${figure}`, children: <Shown icon="checkbox" accent figure={figure} short={[list.length === 0 ? "None" : "Done"]} /> });
}

function NoteTile({ frame }: TileProps) {
  const [notes] = useStore(noteStore, 0, undefined);
  const line = notes[0] ? lineOf(notes[0]) : "";
  return frame({
    label: line === "" ? "Quick note, empty" : `Note: ${line}`,
    children: (
      <>
        <Face name="note" accent />
        <span className="dock-w-label kl-tile-name">{line === "" ? "No note yet" : line}</span>
        <Small forms={line === "" ? ["No note"] : [line, "Note"]} />
      </>
    ),
  });
}

function StickyTile({ id, frame }: TileProps) {
  const [notes] = useStore(stickyStore, id, undefined);
  const figure = notes.length === 0 ? "No notes yet" : notes.length === 1 ? "1 note" : `${String(notes.length)} notes`;
  return frame({ label: `Sticky notes, ${figure}`, children: <Shown icon="note" figure={figure} short={["None"]} /> });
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
        <Face name="calendar" />
        <Fit figure={figure} short={["1 day"]} />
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

/** A small tile's words for a breath. */
const SHORT = { ready: "Ready", in: "In", out: "Out" } as const;

function BreathTile({ frame, now: fixedNow }: TileProps) {
  const { breath, now, session, press } = useBreath(undefined, undefined, fixedNow);
  const words = `${String(breath.minutes)} min`;
  return frame({
    label: session ? "Breathing. Stop" : `Breathe, ${words}. Start`,
    onPress: press,
    children: <Shown icon="leaf" figure={session ? WORDS[phase(session, now)] : "Breathe"} short={[session ? SHORT[phase(session, now)] : words]} words={session ? clockOf(Math.min(session.to - now, session.to - session.from)) : words} />,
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
    children: <Shown icon="exchange" figure={done?.figure ?? "Base64"} short={["Done"]} words={done ? done.words : "Convert"} />,
  });
}

function UuidTile({ id, core, frame }: TileProps) {
  const { uuids, copyFresh, copied } = useUuids(id, core.copyText, undefined);
  return frame({
    label: `UUID ${uuids.id}${uuids.copied === null ? ". Copy" : ", copied. Copy a new one"}`,
    onPress: copyFresh,
    children: (
      <>
        <Face name="key" />
        <span className="kl-tile-code">{shortUuid(uuids.id)}</span>
        {copied ? <Glyph name="check" size={16} /> : null}
        <Small forms={copied ? ["Copied", "Done"] : [shortUuid(uuids.id).replace("…", "…\u200b"), "UUID"]} />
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
        <Small forms={copied === hex ? ["Copied", "Done"] : [hex, `${hex.slice(0, 4)}\u200b${hex.slice(4)}`]} />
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
        <Face name={copied ? "check" : "palette"} />
        <span className="kl-tile-strip" data-side="body">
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
  const figure = main ? `${String(main.percent)}%` : view ? "Can’t dim" : "–";
  return frame({ label: main ? `Brightness, ${screenName(main)}, ${figure}` : view ? "This screen can’t be dimmed from here" : "Brightness, not known", children: <Shown icon="sun" figure={figure} short={["None"]} /> });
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
  const [radios] = useRadios(core, undefined);
  const link = links?.find(({ main }) => main) ?? links?.[0];
  // Windows' networks, as Wi-Fi has them. Without Wi-Fi there are none to choose from.
  const none = radios?.wifi === null;
  const hint = none ? "" : ". Choose a network";
  const choose = none
    ? {}
    : {
        onPress: () => {
          core.openSettings?.("wifi");
        },
      };
  if (!link) return frame({ label: `Network, ${links ? "this PC is offline" : "not known"}${hint}`, ...choose, children: <Shown icon="download" figure={links ? "Offline" : "–"} short={["None"]} /> });
  const { down, up } = speedNow(link);
  const { figure, unit } = speedParts(calendar.locale, down, true);
  return frame({ label: `Network, ${speedText(calendar.locale, down)} down, ${speedText(calendar.locale, up)} up${hint}`, ...choose, children: <Shown icon="download" accent figure={`${figure} ${unit}`} /> });
}

function WifiTile({ core, frame }: TileProps) {
  const [radios] = useRadios(core, undefined);
  const link = useLinks(core, null, undefined)?.find(({ over }) => over === "wifi");
  const words = wifiWords(radios, link);
  const on = radios?.wifi === "on";
  // Nothing to choose from.
  if (radios?.wifi === null) return frame({ label: "This PC has no Wi-Fi", children: <Shown icon="wifi-off" figure={words} short={["None"]} /> });
  return frame({
    label: `Wi-Fi, ${words.toLowerCase() === words || link ? words : words.toLowerCase()}. Choose a network`,
    onPress: () => {
      core.openSettings?.("wifi");
    },
    children: <Shown icon={!on ? "wifi-off" : link ? signalIcon(link.bars) : "wifi-no-internet"} figure={words} short={[on ? (link ? "On" : "No link") : "Off"]} />,
  });
}

function BluetoothTile({ core, frame }: TileProps) {
  const [radios] = useRadios(core, undefined);
  const connected = useDevices(core, undefined)?.devices.filter((device) => device.connected).length ?? 0;
  const on = radios?.bluetooth === "on";
  if (radios?.bluetooth === null) return frame({ label: NO_BLUETOOTH, children: <Shown icon="bluetooth-off" figure="No Bluetooth" short={["None"]} /> });
  return frame({
    label: `Bluetooth ${on ? `on, ${String(connected)} connected` : "off"}. Open its settings`,
    onPress: () => {
      core.openSettings?.("bluetooth");
    },
    children: on && connected > 0 ? <Shown icon="bluetooth" figure={String(connected)} words="connected" /> : <Shown icon={on ? "bluetooth" : "bluetooth-off"} figure={on ? "On" : "Off"} />,
  });
}

function HeadphonesTile({ core, frame }: TileProps) {
  const list = headphonesOf(useDevices(core, undefined));
  const main = list?.[0];
  const battery = main?.connected ? main.battery : null;
  const figure = battery !== null ? `${String(battery)}%` : !list ? "–" : !main ? "No headphones" : main.connected ? "Connected" : "Not connected";
  return frame({ label: main ? `${main.name}, ${battery === null ? (main.connected ? "battery not known" : "not connected") : figure}` : "No headphones", children: <Shown icon="headphones" figure={figure} short={[main?.connected ? "On" : "None"]} /> });
}

function ControllerTile({ core, frame }: TileProps) {
  const read = useDevices(core, undefined);
  const main = read ? padsOf(read)[0] : undefined;
  return frame({ label: main ? `${main.name}, ${main.share === null ? main.by.toLowerCase() : main.figure}` : "No controller connected", children: <Shown icon="gamepad" figure={main ? (main.figure === "–" ? main.by : main.figure) : read ? "No controller" : "–"} short={[main ? "On" : "None"]} /> });
}

function GpuTile({ core, frame }: TileProps) {
  const gpu = useGpu(core, false, undefined);
  const card = gpu?.card;
  const figure = card ? `${String(card.load)}%` : gpu ? "No GPU" : "–";
  return frame({ label: card ? `Graphics card, load ${figure}` : gpu ? "This PC has no graphics card" : "Graphics card, not known", children: <Shown icon="cpu" figure={figure} short={["None"]} words={card ? "GPU" : undefined} /> });
}

function GpuHeatTile({ core, frame }: TileProps) {
  const gpu = useGpu(core, false, undefined);
  const heat = gpu?.card?.heat ?? null;
  const figure = heat !== null ? heatText(heat) : !gpu ? "–" : !gpu.card ? "No GPU" : gpu.card.resting ? "Resting" : "Not shared";
  return frame({
    label: `Graphics card, ${heat !== null ? figure : gpu?.card?.resting ? "resting" : "temperature not shared with Windows"}`,
    children: <Shown icon="temperature" figure={figure} short={[gpu?.card?.resting ? "Rests" : "None"]} words={heat === null ? undefined : "GPU"} />,
  });
}

function DiskTile({ calendar, core, frame }: TileProps) {
  const main = useDisks(core, undefined)?.[0];
  const figure = main ? megaText(calendar.locale, main.freeMb) : "–";
  return frame({ label: main ? `Disk ${main.letter} ${figure} free` : "Disk space, not known", children: <Shown icon="hard-drive" figure={figure} words={main ? "free" : undefined} /> });
}

function BatteryHealthTile({ id, core, frame }: TileProps) {
  const read = useCapacity(core, id, undefined);
  const figure = read?.battery ? `${String(read.battery.health)}%` : read ? "No battery" : "–";
  return frame({ label: read?.battery ? `Battery health ${figure}, ${wearOf(read.battery.health).word.toLowerCase()}` : read ? "This PC has no battery" : "Battery health, not known", children: <Shown icon="battery-full" figure={figure} short={["None"]} words={read?.battery ? "health" : undefined} /> });
}

/** A tile that is a line of words, cut when it is long. */
function Line({ icon, line, theirs, words, short }: { icon: GlyphName; line: string; theirs?: boolean; words?: string; short: readonly string[] }) {
  return (
    <>
      <Face name={icon} />
      <span className="dock-w-label kl-tile-name" dir={theirs ? "auto" : undefined}>{line}</span>
      {words ? <span className="dock-w-label kl-tile-words">{words}</span> : null}
      <Small forms={short} />
    </>
  );
}

function MonthTile({ calendar, core, frame, now: fixedNow }: TileProps) {
  const now = useTick("minute", fixedNow);
  const month = useMonth(core.month, undefined);
  const count = month ? eventsOn(month.events, now).length : 0;
  const words = count === 0 ? undefined : eventsText(count);
  const label = longDay(calendar.locale, now) + (words === undefined ? "" : `, ${words}`);
  return frame({ label, children: <Shown icon="calendar" figure={dayMonth(calendar.locale, now)} short={[String(new Date(now).getDate())]} words={words} /> });
}

function QuoteTile({ id, frame, now: fixedNow }: TileProps) {
  const now = useTick("minute", fixedNow);
  const quotes = useList(loadQuotes, undefined);
  const [skipped] = useStore(skipStore, id, undefined);
  const quote = quotes?.[placeFor(now, quotes.length, skipped)];
  if (!quote) return frame({ label: "Quote of the day", children: <Line icon="quote" line="Quote of the day" short={["Quote"]} /> });
  return frame({ label: `${quote.text} ${quote.author}`, children: <Line icon="quote" line={shortQuote(quote.text)} theirs words={quote.author} short={["Quote"]} /> });
}

function WordTile({ frame, now: fixedNow }: TileProps) {
  const now = useTick("minute", fixedNow);
  const words = useList(loadWords, undefined);
  const word = words?.[placeFor(now, words.length)];
  return frame({ label: word ? `${word.word}: ${word.meaning}` : "Word of the day", children: <Line icon="book-open" line={word?.word ?? "Word of the day"} short={word ? [word.word, "Word"] : ["Word"]} /> });
}

/** The cover, and the three buttons; the tile itself has no press. */
function PlayerTile({ core, frame }: TileProps) {
  const view = usePlaying(core, undefined);
  const music = useOpenApp(core.apps, "music");
  if (!view) {
    return frame({
      label: `Mini player, ${music.missing ?? `nothing playing${music.open ? ". Open a music app" : ""}`}`,
      ...(music.open && { onPress: music.open }),
      children: <Line icon="music" line={music.missing ? "No music app" : "Nothing playing"} short={["Music"]} />,
    });
  }
  const cover = view.art ?? view.appIcon;
  const button = (name: "previous" | "playPause" | "next", icon: GlyphName, label: string, able: boolean) => (
    <button
      type="button"
      className="dock-w-play kl-tile-play"
      aria-label={label}
      disabled={!able}
      onClick={(event) => {
        event.stopPropagation();
        core.playing?.press(name);
      }}
    >
      <Glyph name={icon} />
    </button>
  );
  return frame({
    label: `Mini player, ${view.title}, ${view.artist}`,
    children: (
      <>
        {cover ? <img className="dock-w-art" src={cover} alt="" width={20} height={20} /> : <Face name="music" />}
        <span className="kl-tile-plays" data-side="body">
          {button("previous", "previous", "Previous", view.controls.previous)}
          {button("playPause", view.playing ? "pause" : "play", view.playing ? "Pause" : "Play", view.controls.toggle)}
          {button("next", "next", "Next", view.controls.next)}
        </span>
      </>
    ),
  });
}

function VolumeTile({ core, frame }: TileProps) {
  const { level, set, mute } = useVolume(core, undefined);
  if (!level) return frame({ label: "Volume, no speakers", children: <Shown icon="volume-off" figure="No speakers" short={["None"]} /> });
  return frame({
    label: `Volume, ${volumeText(level)}. ${level.muted ? "Unmute" : "Mute"}`,
    onPress: () => {
      mute(!level.muted);
    },
    onTurn: (up) => {
      set(turned(level, up));
    },
    children: <Shown icon={volumeIcon(level)} figure={volumeText(level)} />,
  });
}

function OutputTile({ core, frame }: TileProps) {
  const { sounds, switchTo, refused } = useSounds(core, false, undefined);
  const main = mainOutput(sounds);
  const next = sounds ? nextOutput(sounds) : undefined;
  const label = `Sound output, ${main?.name ?? "none"}`;
  return frame({
    label: next ? `${label}. Switch to ${next.name}` : label,
    ...(next && {
      onPress: () => {
        switchTo(next);
      },
    }),
    children: (
      <>
        <Face name={main ? outputIcon(main) : "headphones"} />
        <Fit className="kl-tile-device" figure={refused ? REFUSED : (main?.name ?? "No output")} short={[refused ? "Not now" : main ? "Output" : "None"]} />
      </>
    ),
  });
}

function SleepTile({ core, frame, now: fixedNow }: TileProps) {
  const { sleep, now, minutes, start, stop } = useSleep(core, null, undefined, fixedNow);
  if (!sleep.on) {
    return frame({
      label: `Sleep timer, off. Start, ${lengthText(minutes)}`,
      onPress: () => {
        start(minutes);
      },
      children: <Shown icon="hourglass" figure={lengthText(minutes)} words="Off" />,
    });
  }
  const { count, unit } = leftOf(sleep.on.to, now);
  const left = `${String(count)} ${unit}`;
  return frame({ label: `Sleep timer, ${left} left. Stop`, onPress: stop, children: <Shown icon="hourglass" figure={left} /> });
}

function PlayedTile({ core, frame, now: fixedNow }: TileProps) {
  const { played, now } = usePlayed(core, undefined, fixedNow);
  const unread = useUnread(core, "played", played);
  if (unread) return frame({ label: `Recently played, ${CANT_READ_LABEL}`, children: <Shown icon="rotate-left" figure={CANT_READ} /> });
  const last = played?.tracks[0];
  return frame({
    label: last ? `Recently played, ${last.title}, ${last.artist}, ${agoText(last.at, now)}` : "Recently played, nothing yet",
    children: (
      <>
        <Face name="rotate-left" />
        <Fit className="kl-tile-device" figure={last ? last.title : "Nothing yet"} short={[last ? "Played" : "None"]} />
      </>
    ),
  });
}

const TILE_WAVE: WaveBox = { wide: 36, high: 20, bars: 9, thick: 2.2 };

function WaveTile({ core, frame }: TileProps) {
  const view = usePlaying(core, undefined);
  const music = useOpenApp(core.apps, "music");
  return frame({
    label: view ? `Waveform, ${view.title}, ${view.artist}` : `Waveform, ${music.missing ?? `nothing playing${music.open ? ". Open a music app" : ""}`}`,
    ...(!view && music.open && { onPress: music.open }),
    children: (
      <>
        <Wave core={core} on={view?.playing ?? false} box={TILE_WAVE} />
        <span className="kl-tile-song">{view ? view.title : music.missing ? "No music app" : "Nothing playing"}</span>
      </>
    ),
  });
}

/** Set up on a desktop widget: the dock has no field to type a password in. */
function MicLevelTile({ core, frame }: TileProps) {
  return core.mixer ? <MicTile core={core} obs={core.mixer.obs} frame={frame} /> : null;
}

function MicTile({ core, obs, frame }: Pick<TileProps, "core" | "frame"> & { obs: ObsCore }) {
  const account = useCoreValue(obs.account, obs.onAccount);
  const on = account?.state === "in";
  const { mix, bar } = useMix(core, on, undefined);
  const mic = mix?.mic;
  if (!mic) {
    const [said, label] = !account || (on && mix === undefined)
      ? ["", "Mic level, looking for OBS"]
      : !on
        ? ["OBS not set up", "Mic level. Set up OBS on a desktop widget"]
        : mix
          ? ["No mic", "Mic level, no mic in OBS"]
          : ["OBS closed", "Mic level, OBS is not open"];
    return frame({
      label,
      children: (
        <>
          <Face name="microphone" />
          <span className="dock-w-label">{said}</span>
          {said === "" ? null : <Small forms={[said, "Off"]} />}
        </>
      ),
    });
  }
  return frame({
    label: `Mic level, ${levelText(mic)}`,
    children: (
      <>
        <Face name={mic.muted ? "microphone-off" : "microphone"} />
        <span className="kl-tile-gauge" data-clips={mic.clips ? "" : undefined}>
          <span ref={bar("mic")} data-parts={8} />
        </span>
        <span className="dock-w-label kl-tile-level">{levelText(mic)}</span>
        <Small forms={[levelText(mic)]} />
      </>
    ),
  });
}

function QuietTile({ calendar, core, frame, now: fixedNow }: TileProps) {
  const state = useQuiet(core, undefined, fixedNow);
  const figure = quietText(calendar, state);
  const { quiet, set } = state;
  return frame({
    label: `Do not disturb, ${quiet?.pending ? "waiting for Windows" : figure}. ${quiet?.on ? "Turn off" : "Turn on"}`,
    onPress: () => {
      if (quiet) set(!quiet.on);
    },
    children: <Shown icon={quiet?.on ? "bell-off" : "bell"} figure={figure} short={!quiet || quiet.pending ? ["Wait"] : state.until ? [timeText(calendar, state.until.to)] : []} />,
  });
}

function SessionTile({ core, frame, now: fixedNow }: TileProps) {
  const { games, now } = useGames(core, undefined, fixedNow);
  const session = lastSession(games, now);
  if (!session?.on) return frame({ label: "Session timer, no game is open", children: <Shown icon="gamepad" figure="No game open" short={["None"]} /> });
  const played = session.to - session.from;
  return frame({ label: `Session timer, ${session.name}, ${spanText(played)}`, children: <Shown icon="gamepad" figure={playedClock(played)} short={[spanText(played)]} words="playing" /> });
}

function GamesTile({ calendar, core, frame, now: fixedNow }: TileProps) {
  const { games, now } = useGames(core, undefined, fixedNow);
  const [starting, start] = useStart(core, games?.playing ?? null);
  const unread = useUnread(core, "games", games);
  const game = games?.games.find(({ id }) => id === games.playing) ?? games?.games[0];
  // A wide picture says nothing this small: Steam's own icon stands in.
  const art = useArt(core, game?.store === "steam" ? "steam" : game?.id);
  if (!games) return frame({ label: "Game library", children: <Shown icon="gamepad" figure="–" /> });
  if (!game) return frame({ label: "Game library, no games yet", children: <Shown icon="gamepad" figure="No games yet" short={["None"]} /> });
  const words = gameWords(calendar.locale, games, game, now, starting === game.id, unread);
  return frame({
    label: `${games.playing === game.id ? "Go to" : "Play"} ${game.name}. ${words}`,
    ...(!game.installing && {
      onPress: () => {
        start(game.id);
      },
    }),
    children: (
      <>
        {art?.icon ? <img className="kl-tile-app" src={art.url} alt="" width={20} height={20} /> : <Face name="gamepad" />}
        <span className="kl-tile-song">{starting === game.id ? "Starting" : game.name}</span>
        <Small forms={starting === game.id ? ["Starting", "Wait"] : [game.name, "Play"]} />
      </>
    ),
  });
}

function DownloadsTile({ calendar, core, frame }: TileProps) {
  const [first] = useDownloads(core, undefined) ?? [];
  if (!first) return frame({ label: "Download queue, no games are downloading", children: <Shown icon="download" figure="No downloads" short={["None"]} /> });
  const percent = percentOf(first);
  const left = leftText(first);
  const figure = percent === null ? (first.paused ? "Paused" : "Queued") : `${String(percent)}%`;
  return frame({
    label: `Download queue, ${first.name}, ${figure}, ${left ? `${left} left` : downloadWords(calendar.locale, first)}. Open the downloads`,
    onPress: () => {
      core.openStore?.(first.store, true);
    },
    children: (
      <>
        <Shown icon="download" figure={figure} short={["Wait"]} />
        <span className="kl-tile-game kd-w-label">{first.name}</span>
      </>
    ),
  });
}

function FilesTile({ core, frame }: TileProps) {
  const files = useFiles(core, "downloads", undefined);
  const coming = files?.coming.length ?? 0;
  const figure = coming > 0 ? "Downloading" : files ? countToday(files) : "Downloads";
  return frame({
    label: `Downloads, ${figure}. Open the folder`,
    onPress: () => {
      core.files?.openFolder("downloads");
    },
    children: <Shown icon="download" figure={figure} short={[coming > 0 ? `${String(coming)} now` : "Files"]} />,
  });
}

/** Screenshots opens the folder; Screenshot copies the last one. */
function ShotsTile({ calendar, core, frame, now: fixedNow, copies }: TileProps & { copies: boolean }) {
  const files = useFiles(core, "screenshots", undefined);
  const now = useTick("minute", fixedNow);
  const [copied, copy] = useFileCopied(core);
  const [last] = files?.files ?? [];
  const figure = copied === null ? (files ? countToday(files) : "Screenshots") : "Copied";
  const press = !copies
    ? () => {
        core.files?.openFolder("screenshots");
      }
    : last
      ? () => {
          copy(last.id);
        }
      : undefined;
  return frame({
    label: `Screenshots, ${figure}${copies ? (last ? `. Copy ${shotName(calendar, last, now)}` : "") : ". Open the folder"}`,
    ...(press && { onPress: press }),
    children: <Shown icon="scan" figure={figure} short={[copied === null ? "Shots" : "Done"]} />,
  });
}

function PinnedTile({ core, frame }: TileProps) {
  const files = useFiles(core, "pinned", undefined);
  const unread = useUnread(core, "pins", files);
  if (unread) return frame({ label: `Pinned files, ${CANT_READ_LABEL}`, children: <Shown icon="pin" figure={CANT_READ} /> });
  const count = files?.files.length ?? 0;
  const figure = count === 1 ? "1 file" : `${String(count)} files`;
  if (files && count === 0) {
    return frame({
      label: "Pinned files. Pin a file",
      onPress: () => {
        core.files?.pick();
      },
      children: <Shown icon="pin" figure="Pin a file" short={["Pin"]} />,
    });
  }
  return frame({ label: `Pinned files, ${figure}`, children: <Shown icon="pin" figure={figure} /> });
}

function RecentTile({ calendar, core, frame, now: fixedNow }: TileProps) {
  const now = useTick("minute", fixedNow);
  const [last] = useFiles(core, "recent", undefined)?.files ?? [];
  if (!last) return frame({ label: "Recent files, no files yet", children: <Shown icon="history" figure="No files yet" short={["None"]} /> });
  return frame({
    label: `Recent files. Open ${last.name}, ${dayOrTime(calendar, last.at, now)}`,
    onPress: () => {
      core.files?.open(last.id);
    },
    children: (
      <>
        <Face name="history" />
        <Fit className="kl-tile-device" figure={bareName(last)} short={["Open"]} />
      </>
    ),
  });
}

/** How many buttons a tile with several has room for. */
const BUTTONS = 3;

function LauncherTile({ id, core, frame, now: fixedNow }: TileProps) {
  const { list, usage, now } = useApps(core, undefined, fixedNow);
  const [launch] = useStore(launchStore, id, undefined);
  const shown = shownApps(launch, list ?? [], usage, now).slice(0, BUTTONS);
  return frame({
    label: "Quick launcher",
    children: (
      <>
        <Face name="apps" />
        {shown.map((app) => (
          <button
            key={app.id}
            type="button"
            className="dock-w-play kl-tile-play kl-tile-launch"
            aria-label={`Open ${app.name}`}
            title={app.name}
            onClick={(event) => {
              event.stopPropagation();
              core.apps?.open(app.id);
            }}
          >
            <AppIcon core={core} app={app} px={20} />
          </button>
        ))}
      </>
    ),
  });
}

function SearchTile({ core, frame }: TileProps) {
  const [inside, setInside] = useState<HTMLSpanElement | null>(null);
  return frame({
    label: "Search",
    onPress: () => {
      const tile = inside?.closest("button") ?? inside?.parentElement;
      if (tile) core.openSearch?.(tile);
    },
    children: (
      <>
        <Face name="search" />
        <span ref={setInside} className="dock-w-figure">
          Search
        </span>
      </>
    ),
  });
}

function CommandsTile({ id, core, frame }: TileProps) {
  const [picked] = useStore(commandStore, id, undefined);
  const { state, press } = useCommands(core, picked.slice(0, BUTTONS), undefined);
  return frame({
    label: "Commands",
    children: (
      <>
        <Face name="apps" />
        {picked
          .slice(0, BUTTONS)
          .map(commandOf)
          .map(({ key, name, icon }) => {
            const { on, asks, said, missing } = state(key);
            return (
              <button
                key={key}
                type="button"
                className="dock-w-play kl-tile-play kl-tile-launch"
                aria-label={missing ? NO_MIC.words : asks ? "Empty the Recycle Bin for good? Press again" : name}
                disabled={missing}
                aria-pressed={on || undefined}
                title={missing ? NO_MIC.words : asks ? "Press again to empty the Recycle Bin for good" : name}
                onClick={(event) => {
                  event.stopPropagation();
                  void press(key);
                }}
              >
                {asks ? <span className="dock-w-label">Sure?</span> : <Glyph name={said === "Done" ? "check" : said ? "close" : icon} size={20} />}
              </button>
            );
          })}
      </>
    ),
  });
}

function ScreenTimeTile({ calendar, core, frame, now: fixedNow }: TileProps) {
  const { usage, now } = useUsage(core, undefined, fixedNow);
  const unread = useUnread(core, "usage", usage);
  if (unread) return frame({ label: `Screen time, ${CANT_READ_LABEL}`, children: <Shown icon="monitor" figure={CANT_READ} /> });
  const total = usage ? todayTimes(usage, now, calendar.locale, (ms) => timeText(calendar, ms), "short").total : 0;
  const figure = hoursText(total);
  return frame({ label: `Screen time today, ${figure}`, children: <Shown icon="monitor" figure={figure} /> });
}

function GitTile({ id, core, frame }: TileProps) {
  const [{ folder }, follow] = useStore(repoStore, id, undefined);
  const repo = useRepo(core, folder, undefined);
  const [copied, copy] = useCopied(core.copyText);
  if (folder === null) {
    return frame({
      label: "Git branch. Choose a project’s folder",
      onPress: () => {
        void core.git?.pick().then((picked) => {
          if (picked !== null) follow(() => ({ folder: picked }));
        });
      },
      children: <Shown icon="branch" figure="Choose folder" short={["Pick"]} />,
    });
  }
  if (!repo) return frame({ label: "Git branch, no Git project in that folder", children: <Shown icon="branch" figure="No project" short={["None"]} /> });
  const { ahead = 0, behind = 0 } = repo.apart ?? {};
  const words = ahead > 0 ? `+${String(ahead)}` : behind > 0 ? `−${String(behind)}` : null;
  return frame({
    label: `Git branch, ${repo.branch}, ${apartText(repo) ?? repo.name}. Copy its name`,
    onPress: () => {
      copy(repo.branch);
    },
    children: (
      <>
        <Face name={copied ? "check" : "branch"} />
        <span className="dock-w-label kl-tile-name kl-tile-device">{copied ? "Copied" : repo.branch}</span>
        {words === null || copied ? null : <span className="dock-w-label kl-tile-apart" data-ahead={ahead > 0 ? "" : undefined}>{words}</span>}
        <Small forms={copied ? ["Copied", "Done"] : [repo.branch, words ?? "Git"]} />
      </>
    ),
  });
}

function DevServersTile({ core, frame }: TileProps) {
  const running = devServers(usePorts(core, undefined) ?? []);
  const first = running.find(({ kind }) => kind === "web") ?? running[0];
  if (!first) return frame({ label: "Dev servers, none running", children: <Shown icon="server" figure="None running" short={["None"]} /> });
  const port = String(first.port);
  const words = `Dev servers, ${String(running.length)} running, ${nameOf(first)} on port ${port}`;
  return frame({
    label: first.kind === "web" ? `${words}. Open it` : words,
    ...(first.kind === "web" && {
      onPress: () => {
        core.ports?.open(first.port);
      },
    }),
    children: (
      <>
        <Small icon="server" />
        <span className="kl-server-dot" />
        <Fit className="kl-tile-port" figure={`:${port}`} short={[port]} />
        {running.length > 1 ? <span className="dock-w-label">{`+${String(running.length - 1)}`}</span> : null}
      </>
    ),
  });
}

function PortsTile({ core, frame }: TileProps) {
  const ports = usePorts(core, undefined)?.filter(({ windows }) => !windows) ?? [];
  const few = ports.slice(0, 3).map((port) => `${fullName(port)} on ${String(port.port)}`);
  return frame({
    label: [`Port monitor, ${String(ports.length)} open`, ...few].join(", "),
    children: <Shown icon="plug-connect" figure={String(ports.length)} words={ports.length === 1 ? "port" : "ports"} />,
  });
}

function ClaudeTile({ calendar, core, frame, now: fixedNow }: TileProps) {
  const use = useClaude(core, undefined);
  const now = useTick(use?.block ? "minute" : null, fixedNow);
  if (use && !use.found) return frame({ label: "Claude Code, not used on this PC yet", children: <Shown icon="claude-code" figure="Not used yet" short={["None"]} /> });
  const tokens = tokenText(calendar.locale, use?.block?.tokens ?? 0);
  return frame({
    label: use?.block ? `Claude Code, ${tokens} tokens in this 5-hour block, resets about ${timeText(calendar, use.block.to)}` : "Claude Code, no 5-hour block going on",
    children: (
      <>
        <Shown icon="claude-code" figure={use && !use.block ? "No recent use" : tokens} short={[tokens]} />
        {/* How much of the five hours is over, as on the widget: the logs don't say how much of a plan is left. */}
        {use?.block ? (
          <span className="kl-tile-bar" aria-hidden="true">
            <span style={{ width: `${String(Math.min(1, Math.max(0, (now - use.block.from) / (use.block.to - use.block.from))) * 100)}%` }} />
          </span>
        ) : null}
      </>
    ),
  });
}

/** The last thing copied; a press pauses it, or starts it again. */
function ClipsTile({ core, frame }: TileProps) {
  const clips = useClips(core, "", undefined);
  const last = clips?.clips[0];
  const what = last && clipOf(last.text);
  const paused = clips?.paused === true;
  const words = paused ? "Paused" : (what?.words ?? "No clips yet");
  return frame({
    label: paused ? "Clipboard history is paused. Press to resume" : `Clipboard history, ${last ? `last copied: ${words}` : "no clips yet"}. Press to pause`,
    onPress: () => {
      if (clips) core.clips?.pause(!paused);
    },
    children: (
      <>
        {what && "colour" in what && !paused ? <span className="kl-swatch kl-clip-colour" style={{ background: what.colour }} data-side="glyph" /> : <Face name={paused ? "pause" : "clipboard-list"} />}
        <span className="dock-w-label kl-tile-name kl-tile-device" dir={what && !paused ? "auto" : undefined}>{words}</span>
        <Small forms={paused ? ["Paused", "Off"] : what ? [words, "Clip"] : ["None"]} />
      </>
    ),
  });
}

function DockerTile({ core, frame }: TileProps) {
  const containers = useDocker(core, undefined)?.containers;
  const app = useOpenApp(core.apps, "docker");
  const running = containers?.filter((one) => one.running).length ?? 0;
  if (!containers) {
    if (containers === undefined) return frame({ label: "Docker containers", children: <Shown icon="package" figure="–" /> });
    return frame({
      label: app.missing ?? `Docker isn’t running${app.open ? ". Start it" : ""}`,
      ...(app.open && { onPress: app.open }),
      children: <Shown icon="package" figure={app.missing ? "No Docker" : "Not running"} short={[app.missing ? "None" : "Off"]} />,
    });
  }
  return frame({
    label: `Docker, ${String(running)} of ${String(containers.length)} containers running`,
    children: (
      <>
        <Shown icon="package" figure={`${String(running)}/${String(containers.length)}`} />
        <span className="kl-tile-dot" data-on={running > 0 ? "" : undefined} />
      </>
    ),
  });
}

function RulerTile({ core, frame }: TileProps) {
  const last = useHeard(core.ruler, undefined);
  return frame({
    label: last ? `Ruler, ${sizeWords(last)} pixels. Measure again` : "Ruler. Measure something on the screen",
    onPress: () => {
      core.ruler?.measure();
    },
    children: <Shown icon="arrow-left-right" figure={last ? `${String(last.width)} px` : "Measure"} short={[last ? String(last.width) : "Ruler"]} />,
  });
}

function ReferenceTile({ core, frame }: TileProps) {
  const reference = useHeard(core.reference, undefined);
  const unread = useUnread(core, "reference", reference);
  if (unread) return frame({ label: `Reference image, ${CANT_READ_LABEL}`, children: <Shown icon="image" figure={CANT_READ} /> });
  const name = reference?.name;
  if (!reference || !name) {
    return frame({
      label: "Reference image. Pick one",
      onPress: () => {
        void core.reference?.pick();
      },
      children: <Shown icon="image" figure="Pick image" short={["Pick"]} />,
    });
  }
  return frame({
    label: `Reference image, ${name}. ${reference.shown ? "Hide" : "Show"} it`,
    onPress: () => {
      core.reference?.set({ shown: !reference.shown });
    },
    children: (
      <>
        <Face name={reference.shown ? "image" : "eye-off"} />
        <span className="dock-w-label kl-tile-name kl-tile-device">{name}</span>
        <Small forms={[name, reference.shown ? "Shown" : "Hidden"]} />
      </>
    ),
  });
}

/** Figma's Size=Dock: a live dot while it is written, else an icon. */
function ExportTile({ calendar, core, frame, now: fixedNow }: TileProps) {
  const read = useExports(core, undefined);
  const unread = useUnread(core, "exports", read);
  const all = read ?? [];
  const now = useTick(all.some(({ state }) => state === "done") ? "minute" : null, fixedNow);
  const { now: one, more, today } = standing(all, now);
  const folders = useFolders(core, read, undefined);
  if (unread) return frame({ label: `Export progress, ${CANT_READ_LABEL}`, children: <Shown icon="upload" figure={CANT_READ} /> });
  if (!one && folders?.length === 0) {
    return frame({
      label: "Export progress. Choose a folder to watch",
      onPress: () => {
        void core.exports?.addFolder();
      },
      children: <Shown icon="upload" figure="Choose folder" short={["Pick"]} />,
    });
  }
  if (!one) return frame({ label: `Export progress, ${exportCount(today.length)}`, children: <Shown icon="upload" figure={today.length > 0 ? `${String(today.length)} today` : "No exports yet"} short={["None"]} /> });
  const size = sizeText(calendar.locale, one.bytes);
  if (one.state === "done") {
    return frame({
      label: `${one.name}, ${size}, done. Open its folder`,
      onPress: () => {
        core.exports?.show(one.id);
      },
      children: <Shown icon="check-circle" figure={size} words="done" />,
    });
  }
  const live = one.state === "writing";
  const words = live ? exportSpeed(calendar.locale, one) : "paused";
  return frame({
    label: `${one.name}, ${size} written${words === null ? "" : `, ${words}`}${more > 0 ? `, ${String(more)} more` : ""}`,
    children: (
      <>
        {live ? <Small icon="upload" /> : null}
        {live ? <span className="kl-tile-dot" data-on="" /> : null}
        {live ? <Shown figure={size} words={words ?? undefined} /> : <Shown icon="upload" figure={size} words={words ?? undefined} />}
      </>
    ),
  });
}

/** Each local widget's tile, by its kind (kaleo-core widgets.rs `WidgetKind`). */
/** The File shelf's tile (src/shelf): a press opens its flyout, and files dropped on it are parked. */
function ShelfTileEntry({ id, core, frame }: TileProps) {
  return <ShelfDockTile core={core.shelf ?? NO_SHELF} frame={frame} tileId={id} />;
}

const TILES = {
  timer: TimerTile,
  worldClock: WorldTile,
  calculator: CalculatorTile,
  unitConverter: ConverterTile,
  clock: ClockTile,
  alarm: AlarmTile,
  sun: SunTile,
  timeUntil: UntilTile,
  timeZones: ZonesTile,
  trip: TripTile,
  todos: TodosTile,
  quickNote: NoteTile,
  stickyNote: StickyTile,
  holidays: HolidaysTile,
  breakReminder: BreakTile,
  water: WaterTile,
  standUp: StandTile,
  breathing: BreathTile,
  eyeRest: EyeTile,
  jsonFormatter: JsonTile,
  base64: Base64Tile,
  uuid: UuidTile,
  colourPicker: (props) => <ColourTile {...props} picks />,
  colourCodes: (props) => <ColourTile {...props} picks={false} />,
  palette: PaletteTile,
  contrastChecker: ContrastTile,
  brightness: BrightnessTile,
  warmScreen: WarmTile,
  uptime: UptimeTile,
  networkSpeed: NetworkTile,
  wifi: WifiTile,
  bluetooth: BluetoothTile,
  headphoneBattery: HeadphonesTile,
  controllerBattery: ControllerTile,
  gpu: GpuTile,
  gpuTemperature: GpuHeatTile,
  diskSpace: DiskTile,
  batteryHealth: BatteryHealthTile,
  month: MonthTile,
  quoteOfTheDay: QuoteTile,
  wordOfTheDay: WordTile,
  miniPlayer: PlayerTile,
  volume: VolumeTile,
  audioOutput: OutputTile,
  sleepTimer: SleepTile,
  recentlyPlayed: PlayedTile,
  waveform: WaveTile,
  doNotDisturb: QuietTile,
  sessionTimer: SessionTile,
  gameLibrary: GamesTile,
  downloadQueue: DownloadsTile,
  downloads: FilesTile,
  screenshots: (props) => <ShotsTile {...props} copies={false} />,
  screenshot: (props) => <ShotsTile {...props} copies />,
  pinnedFiles: PinnedTile,
  recentFiles: RecentTile,
  quickLauncher: LauncherTile,
  search: SearchTile,
  commands: CommandsTile,
  screenTime: ScreenTimeTile,
  gitBranch: GitTile,
  devServers: DevServersTile,
  portMonitor: PortsTile,
  claudeCode: ClaudeTile,
  clipboardHistory: ClipsTile,
  dockerContainers: DockerTile,
  ruler: RulerTile,
  referenceImage: ReferenceTile,
  exportProgress: ExportTile,
  micLevel: MicLevelTile,
  notifications: ({ core, frame }) => <NotificationsTile core={core.notifications ?? UNREAD} frame={frame} />,
  fileShelf: ShelfTileEntry,
} satisfies Record<string, (props: TileProps) => ReactNode>;

export type LocalKind = keyof typeof TILES;

/** A local widget's tile in the dock (DockWidgets.tsx). */
export function LocalTile({ kind, ...tile }: TileProps & { kind: LocalKind }) {
  const Tile: (props: TileProps) => ReactNode = TILES[kind];
  return <Tile {...tile} />;
}
