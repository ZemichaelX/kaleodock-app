import { useCallback, useState } from "react";
import type { CSSProperties } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { letters } from "./figure";
import { Picker } from "./Picker";
import type { Holiday, HolidayTable } from "./holidays";
import { comingHolidays, inDays, regionChoices, regionName, regionOf, regionStore, useHolidays } from "./holidays";
import { linesIn, wordsWidth } from "./figure";
import { ChipButton, Head, TextButton, Well } from "./parts";
import { useStore } from "./store";
import { useTick } from "./ticker";
import { dayMonth, daysBetween, shortDay, weekday, written } from "./when";

interface HolidaysWidgetProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  takeKeyboard: () => void;
  /** For tests and the design shots. */
  region?: string;
  table?: HolidayTable;
  now?: number;
}

/** How wide the next one's name can be at S and M, and how many lines it and the one after can have together. */
const ROOM = { S: 128, M: 196 };
const LINES = 4;
/** A letter of a caption, about, in px. */
const LETTER = 6.2;

const most = (lines: number): CSSProperties => ({ WebkitLineClamp: lines });

const capital = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);

function DayBlock({ holiday, locale, big }: { holiday: Holiday; locale: string; big?: boolean }) {
  return (
    <Well className={big ? "kl-day-block kl-day-big" : "kl-day-block"}>
      <span className="kd-w-caption kl-accent">{written(locale, { month: "short" }, holiday.at)}</span>
      <span className={big ? "kd-w-display-l kl-digits" : "kd-w-title"}>{String(new Date(holiday.at).getDate())}</span>
      {big ? <span className="kd-w-caption">{weekday(locale, holiday.at)}</span> : null}
    </Well>
  );
}

/** The next one's name: large where that leaves it on one line, else in as many lines as it needs. */
function Name({ name, room }: { name: string; room: number }) {
  return (
    <span className={wordsWidth(name, 18) <= room ? "kd-w-display-s" : "kd-w-title kl-two"} style={most(LINES)} title={name}>
      {name}
    </span>
  );
}

/** "Then Christmas, Dec 25"; a long name goes last, so that it is what gets cut and not the date. S in one line has no room for "Then". */
function after(word: string, { name }: Holiday, date: string, lines: number, room: number): string {
  const day = date.replaceAll(" ", "\u00a0");
  return name.length > (lines * room) / LETTER - 14 ? `${lines === 1 && room === ROOM.S ? "" : `${word} `}${day}, ${name}` : `${word} ${name}, ${day}`;
}

/**
 * Holidays (Figma 199:1050): S is the next one, M with its day and the one
 * after, L the next four. The region is the one of the user's Windows
 * format until they pick another.
 */
export function HolidaysWidget({ id, size, calendar, takeKeyboard, region: fixedRegion, table: fixedTable, now: fixedNow }: HolidaysWidgetProps) {
  const [picked, set] = useStore(regionStore, id, fixedRegion);
  const [picking, setPicking] = useState(false);
  const table = useHolidays(fixedTable);
  const now = useTick("minute", fixedNow);
  const search = useCallback((query: string) => Promise.resolve(regionChoices(table, query)), [table]);
  const { locale } = calendar;
  const windows = regionOf(locale);
  const region = picked ?? windows;
  const name = region === null ? "Region" : regionName(region);
  const close = () => {
    setPicking(false);
  };

  if (picking) {
    return (
      <div className="kl" data-size={size}>
        {size === "L" ? <Head icon="calendar" title="Holidays" /> : null}
        <Picker
          placeholder={size === "S" ? "Region" : "Search for a region"}
          room={size === "L" ? 7 : 2}
          search={search}
          takeKeyboard={takeKeyboard}
          onPick={(value) => {
            set(() => (value === windows ? null : value));
            close();
          }}
          onCancel={close}
        />
      </div>
    );
  }

  const pick = () => {
    setPicking(true);
  };
  const title = (text: string) => (
    <button type="button" className="kl-plain" aria-label={`${text}. Change region`} onClick={pick}>
      <Head icon="calendar" title={text} />
    </button>
  );
  const coming = table && region !== null ? comingHolidays(table, region, now, size === "L" ? 4 : 2) : [];
  const [next, then] = coming;

  if (!next) {
    return (
      <div className="kl" data-size={size}>
        {title(size === "S" ? "Next holiday" : "Holidays")}
        {table ? (
          <>
            <span className="kd-w-title kl-say">{region === null ? "Pick a region to see its holidays" : `No list for ${name}`}</span>
            <span className="kl-foot kl-actions">
              <TextButton onClick={pick}>Pick region</TextButton>
            </span>
          </>
        ) : null}
      </div>
    );
  }

  const away = inDays(daysBetween(now, next.at));
  const day = shortDay(locale, next.at);

  // A very long name leaves the one after fewer lines, or none.
  const left = size === "L" ? 0 : LINES - Math.min(LINES, linesIn(next.name, ROOM[size]));

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        {title("Next holiday")}
        <span className="kl-stack kl-fill">
          <Name name={next.name} room={ROOM.S} />
          <span className="kd-w-label">{`${letters(day) + letters(away) > 24 ? dayMonth(locale, next.at) : day}, ${away}`}</span>
        </span>
        {then && left > 0 ? (
          <span className="kl-foot kl-two kd-w-caption" style={most(left)} title={then.name}>
            {after("Then", then, dayMonth(locale, then.at), left, ROOM.S)}
          </span>
        ) : null}
      </div>
    );
  }

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        {title(`Holidays, ${name}`)}
        <span className="kl-beside kl-fill kl-holiday-m">
          <DayBlock holiday={next} locale={locale} big />
          <span className="kl-stack kl-gap-8">
            <span className="kl-stack kl-most">
              <Name name={next.name} room={ROOM.M} />
              <span className="kd-w-label">{capital(away)}</span>
            </span>
            {then && left > 0 ? (
              <span className="kl-two kd-w-label kl-ink" style={most(left)} title={then.name}>
                {after("Next:", then, dayMonth(locale, then.at), left, ROOM.M)}
              </span>
            ) : null}
          </span>
        </span>
      </div>
    );
  }

  const long = coming.filter(({ name: said }) => linesIn(said, ROOM.M) > 2).length;
  return (
    <div className="kl" data-size="L">
      <span className="kl-head kl-head-chip">
        <Head icon="calendar" title="Holidays" />
        <ChipButton icon="globe" label={`Change region, ${name}`} onClick={pick}>
          <span className="kl-cut kl-chip-name">{name}</span>
        </ChipButton>
      </span>
      <span className="kl-body kl-gap-8">
        {coming.map((holiday) => {
          const days = daysBetween(now, holiday.at);
          return (
            <span key={`${holiday.name} ${String(holiday.at)}`} className="kl-holiday">
              <DayBlock holiday={holiday} locale={locale} />
              <span className="kl-stack kl-gap-0">
                <span className="kd-w-title kl-two" style={most(long === 1 ? 3 : 2)} title={holiday.name}>
                  {holiday.name}
                </span>
                <span className="kd-w-caption">{shortDay(locale, holiday.at)}</span>
              </span>
              <span className="kd-w-label kl-keep">{days < 2 ? capital(inDays(days)) : `${String(days)} days`}</span>
            </span>
          );
        })}
      </span>
      <span className="kd-w-label">{picked === null || picked === windows ? "Region from your Windows settings" : "Region picked by you"}</span>
    </div>
  );
}
