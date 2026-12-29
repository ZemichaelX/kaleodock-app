import { useMemo, useState } from "react";
import { Icon } from "../design/Icon";
import type { IconName } from "../design/icons";
import type {
  BinFileView,
  BinKind,
  RecycleBinView,
  WidgetSize,
} from "../ipc/bindings";
import { localesOf } from "../tray/clock";
import { useReading } from "./useReading";

/** A reading that takes no argument: nothing to put together. */
const same = (arg: null): null => arg;
/** The bin is read on every other beat of the shared reading. */
const BEATS = 2;
import { useToday } from "./useToday";
import type { Day } from "./calendar";
import { dates } from "../zone/dates";

/** What the Recycle Bin widget asks of the core. */
export interface RecycleBinCore {
  read: () => Promise<RecycleBinView | null>;
  /** The bin in Explorer. */
  open: () => void;
  /** Empties it on every drive: only once the person has said yes. */
  empty: () => void;
}

interface RecycleBinWidgetProps {
  size: WidgetSize;
  locale: string;
  core: RecycleBinCore;
  /** For tests and the design shots: a fixed reading and a fixed today. */
  reading?: RecycleBinView;
  today?: Day;
}

const KIND_ICONS: Record<BinKind, IconName> = {
  file: "file",
  folder: "folder",
  image: "image",
  video: "video",
};

const DAY = 86_400_000;

/** Whole calendar days from `then` (ms) to `today`, in local time. */
export function daysBetween(then: number, today: Day): number {
  const date = new Date(then);
  const start = Date.UTC(date.getFullYear(), date.getMonth(), date.getDate());
  return Math.max(
    0,
    Math.round((Date.UTC(today.year, today.month, today.date) - start) / DAY),
  );
}

/** "Oldest 21 days ago": the start of the phrase is the caller's. */
export function agoText(days: number): string {
  if (days === 0) return "today";
  if (days === 1) return "1 day ago";
  return `${String(days)} days ago`;
}

/** "1 item", "38 items", "25,000 items" (in the region's figures). */
export function itemsText(count: number, locale = "en-GB"): string {
  return count === 1
    ? "1 item"
    : `${count.toLocaleString(localesOf(locale))} items`;
}

/**
 * A size as Explorer counts it (1 KB is 1024 bytes): one decimal from a
 * gigabyte up, whole numbers below.
 */
export function useSizes(locale: string) {
  return useMemo(() => {
    const one = new Intl.NumberFormat(localesOf(locale), {
      minimumFractionDigits: 1,
      maximumFractionDigits: 1,
    });
    const whole = new Intl.NumberFormat(localesOf(locale), {
      maximumFractionDigits: 0,
    });
    const parts = (bytes: number): { value: string; unit: string } => {
      if (bytes >= 1024 ** 4)
        return { value: one.format(bytes / 1024 ** 4), unit: "TB" };
      if (bytes >= 1024 ** 3)
        return { value: one.format(bytes / 1024 ** 3), unit: "GB" };
      if (bytes >= 1024 ** 2)
        return { value: whole.format(bytes / 1024 ** 2), unit: "MB" };
      if (bytes >= 1024)
        return { value: whole.format(bytes / 1024), unit: "KB" };
      return {
        value: whole.format(bytes),
        unit: bytes === 1 ? "byte" : "bytes",
      };
    };
    return {
      parts,
      text: (bytes: number) => Object.values(parts(bytes)).join(" "),
    };
  }, [locale]);
}

/** When an item was deleted: "Today", "Yesterday", "3 Dec", "3 Dec 2025". */
function useDeletedText(locale: string, today: Day) {
  return useMemo(() => {
    const day = dates(localesOf(locale), {
      day: "numeric",
      month: "short",
    });
    const dayYear = dates(localesOf(locale), {
      day: "numeric",
      month: "short",
      year: "numeric",
    });
    return (ms: number) => {
      if (ms <= 0) return "";
      const days = daysBetween(ms, today);
      if (days === 0) return "Today";
      if (days === 1) return "Yesterday";
      return (new Date(ms).getFullYear() === today.year ? day : dayYear).format(
        ms,
      );
    };
  }, [locale, today]);
}

/** What the bin holds, on every other beat of the shared reading. */
export function useBin(read: RecycleBinCore["read"], fixed: RecycleBinView | undefined): RecycleBinView | null {
  return useReading(read, null, same, fixed, BEATS);
}

function Heading() {
  return (
    <span className="kd-mem-title kd-w-label">
      <Icon name="trash" size={16} />
      <span>Recycle Bin</span>
    </span>
  );
}

/**
 * Open and Empty bin; Empty bin asks first, in place, and Escape or
 * Cancel take the question back.
 */
function Actions({
  items,
  locale,
  core,
}: {
  items: number;
  locale: string;
  core: RecycleBinCore;
}) {
  const [asking, setAsking] = useState(false);
  if (asking && items > 0) {
    return (
      <div
        className="kd-bin-actions"
        role="group"
        aria-label={`Delete ${itemsText(items, locale)} for good?`}
        onKeyDown={(event) => {
          if (event.key === "Escape") setAsking(false);
        }}
      >
        <button
          type="button"
          className="kd-wbtn kd-w-title"
          autoFocus
          onClick={() => {
            setAsking(false);
          }}
        >
          Cancel
        </button>
        <button
          type="button"
          className="kd-wbtn kd-w-title"
          data-danger=""
          onClick={() => {
            setAsking(false);
            core.empty();
          }}
        >
          <Icon name="trash" size={16} />
          Delete for good
        </button>
      </div>
    );
  }
  return (
    <div className="kd-bin-actions">
      <button type="button" className="kd-wbtn kd-w-title" onClick={core.open}>
        Open
      </button>
      <button
        type="button"
        className="kd-wbtn kd-w-title"
        disabled={items === 0}
        onClick={() => {
          setAsking(true);
        }}
      >
        <Icon name="trash" size={16} />
        Empty bin
      </button>
    </div>
  );
}

function FileRow({
  file,
  size,
  when,
}: {
  file: BinFileView;
  size: string;
  when: string;
}) {
  return (
    <div className="kd-bin-file" role="listitem" aria-label={`${file.name}, ${size}, ${when}`}>
      <Icon name={KIND_ICONS[file.kind]} size={16} />
      <span className="kd-bin-file-text">
        <span className="kd-w-title">{file.name}</span>
        <span className="kd-w-caption">{size}</span>
      </span>
      <span className="kd-w-label">{when}</span>
    </div>
  );
}

/**
 * Recycle Bin (Figma 211:2412): how much the bin holds. S is the size, M
 * adds Open and Empty bin, L lists the latest items. Read from Windows on
 * the PC every four seconds while it can be seen; nothing goes online.
 */
export function RecycleBinWidget({
  size,
  locale,
  core,
  reading: fixed,
  today: fixedToday,
}: RecycleBinWidgetProps) {
  const view = useBin(core.read, fixed);
  const sizes = useSizes(locale);
  const today = useToday(fixedToday);
  const deletedText = useDeletedText(locale, today);
  const waiting = view ? undefined : "";
  const bytes = view?.bytes ?? 0;
  const items = view?.items ?? 0;
  const empty = view !== null && items === 0;
  const figure = sizes.parts(bytes);
  const oldest = view?.oldestMs
    ? agoText(daysBetween(view.oldestMs, today))
    : null;

  if (size === "S") {
    return (
      <div className="kd-bin kd-bin-s" data-waiting={waiting}>
        <Heading />
        <span className="kd-mem-figure kd-bin-figure">
          {empty ? (
            <span className="kd-w-display-l">Empty</span>
          ) : (
            <>
              <span className="kd-w-display-l">{view ? figure.value : ""}</span>
              <span className="kd-w-title">{view ? figure.unit : ""}</span>
            </>
          )}
        </span>
        <span className="kd-w-label">
          {view ? (empty ? "No items" : itemsText(items, locale)) : ""}
        </span>
      </div>
    );
  }

  const total = empty ? "Empty" : view ? sizes.text(bytes) : "";

  if (size === "M") {
    return (
      <div className="kd-bin kd-bin-m" data-waiting={waiting}>
        <span className="kd-mem-head">
          <Heading />
          {oldest && !empty ? (
            <span className="kd-w-label">{`Oldest ${oldest}`}</span>
          ) : null}
        </span>
        <span className="kd-mem-figure kd-bin-figure kd-bin-grow">
          <span className="kd-w-display-l">{total}</span>
          <span className="kd-w-title kd-bin-count">
            {view && !empty ? itemsText(items, locale) : ""}
          </span>
        </span>
        <Actions items={items} locale={locale} core={core} />
      </div>
    );
  }

  const latest = view?.latest ?? [];
  return (
    <div className="kd-bin kd-bin-l" data-waiting={waiting}>
      <span className="kd-mem-head">
        <Heading />
        {view ? (
          <span className="kd-chip kd-w-label">
            <span className="kd-chip-dot" />
            {empty ? "No items" : itemsText(items, locale)}
          </span>
        ) : null}
      </span>
      <div className="kd-bin-body">
        <span className="kd-mem-figure kd-bin-figure">
          <span className="kd-w-display-xl">{total}</span>
          {oldest && !empty ? (
            <span className="kd-w-label kd-bin-count">{`oldest ${oldest}`}</span>
          ) : null}
        </span>
        {empty ? (
          <span className="kd-w-label kd-bin-note">Nothing in the bin.</span>
        ) : latest.length === 0 && view ? (
          <span className="kd-w-label kd-bin-note">
            Too many items to list here. Open the bin to see them.
          </span>
        ) : (
          <div className="kd-bin-files" role="list" aria-label="Latest deleted">
            {latest.map((file, at) => (
              <FileRow
                key={`${String(at)}-${file.name}`}
                file={file}
                size={sizes.text(file.bytes ?? 0)}
                when={deletedText(file.deletedMs ?? 0)}
              />
            ))}
          </div>
        )}
      </div>
      <Actions items={items} locale={locale} core={core} />
    </div>
  );
}
