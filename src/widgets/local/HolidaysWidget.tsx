import { useCallback, useState } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { Picker } from "./Picker";
import type { Holiday, HolidayTable } from "./holidays";
import { comingHolidays, regionChoices, regionName, regionOf, regionStore, useHolidays } from "./holidays";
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

/** "today", "tomorrow", "in 20 days". */
export function inDays(days: number): string {
  return days === 0 ? "today" : days === 1 ? "tomorrow" : `in ${String(days)} days`;
}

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

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        {title("Next holiday")}
        <span className="kl-stack kl-gap-8 kl-fill">
          <span className={next.name.length > 14 ? "kd-w-title kl-two" : "kd-w-display-s"} title={next.name}>
            {next.name}
          </span>
          <span className="kd-w-label">{`${shortDay(locale, next.at)}, ${away}`}</span>
        </span>
        {then ? (
          <span className="kl-foot kl-pair kd-w-caption">
            <span className="kl-cut" title={then.name}>{`Then ${then.name}`}</span>
            <span className="kl-keep">{`, ${dayMonth(locale, then.at)}`}</span>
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
            <span className="kl-stack kl-gap-8 kl-most">
              <span className={next.name.length > 21 ? "kd-w-title kl-two" : "kd-w-display-s"} title={next.name}>
                {next.name}
              </span>
              <span className="kd-w-label">{capital(away)}</span>
            </span>
            {then ? (
              <span className="kl-pair kl-most kd-w-label kl-ink">
                <span className="kl-cut" title={then.name}>{`Next: ${then.name}`}</span>
                <span className="kl-keep">{`, ${dayMonth(locale, then.at)}`}</span>
              </span>
            ) : null}
          </span>
        </span>
      </div>
    );
  }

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
                <span className="kd-w-title kl-cut kl-most" title={holiday.name}>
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
