import { useEffect, useState } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import type { Export, ExportFolder, LocalCore } from "./core";
import { exportCount, exportSpeed, standing, useExports } from "./exports";
import { iconOf, sizeText } from "./files";
import { Glyph } from "./Glyph";
import { Chip, ChipButton, Head, Hero, TextButton } from "./parts";
import { useTick } from "./ticker";
import { useUnread } from "./unread";
import { Unread } from "./UnreadFace";
import { timeText } from "./when";

type Core = Pick<LocalCore, "exports" | "unread">;

interface ExportsWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  core: Core;
  /** For tests and the design shots. */
  unread?: boolean;
  exports?: readonly Export[];
  folders?: readonly ExportFolder[];
  picking?: boolean;
  now?: number;
}

/** Read again whenever the core has news: `news` changes then. */
function useFolders(core: Core, news: unknown, fixed: readonly ExportFolder[] | undefined): readonly ExportFolder[] | null {
  const from = core.exports;
  const [folders, setFolders] = useState<readonly ExportFolder[] | null>(null);
  useEffect(() => {
    if (fixed !== undefined || !from) return undefined;
    let gone = false;
    void from.folders().then((next) => {
      if (!gone) setFolders(next);
    });
    return () => {
      gone = true;
    };
  }, [from, news, fixed]);
  return fixed ?? folders;
}

/** "Videos", "Videos and Desktop", "Videos, Desktop or 2 more". */
function namesOf(folders: readonly ExportFolder[]): string {
  const names = folders.map(({ name }) => name);
  if (names.length <= 2) return names.join(" or ");
  return `${names.slice(0, 2).join(", ")} or ${String(names.length - 2)} more`;
}

/** The folders that are watched, in place of the widget. */
function Folders({ size, core, news, folders: fixed, onDone }: { size: WidgetSize; core: Core; news: unknown; folders: readonly ExportFolder[] | undefined; onDone: () => void }) {
  const from = core.exports;
  const folders = useFolders(core, news, fixed);
  return (
    <div
      className="kl"
      data-size={size}
      onKeyDown={(event) => {
        if (event.key === "Escape") onDone();
      }}
    >
      <Head icon="folder" title={size === "S" ? "Folders" : "Folders to watch"}>
        <ChipButton icon="check" label="Done" onClick={onDone} />
      </Head>
      <ul className="kl-scroll kl-export-folders">
        {(folders ?? []).map(({ id, name, gone }) => (
          <li key={id} className="kl-between" title={id} data-gone={gone ? "" : undefined}>
            <span className="kd-w-label kl-ink kl-cut">{gone ? `${name}, not there` : name}</span>
            <ChipButton
              icon="minus"
              label={`Stop watching ${name}`}
              onClick={() => {
                void from?.removeFolder(id);
              }}
            />
          </li>
        ))}
        {folders?.length === 0 ? <li className="kd-w-label">No folder is watched.</li> : null}
      </ul>
      <span className="kl-foot">
        <TextButton
          wide={size !== "M"}
          icon="add"
          onClick={() => {
            void from?.addFolder();
          }}
        >
          Add a folder
        </TextButton>
      </span>
    </div>
  );
}

/** Nothing is being written. */
function Quiet({ size, calendar, core, news, folders: fixed, today, onFolders }: { size: WidgetSize; calendar: CalendarView; core: Core; news: unknown; folders: readonly ExportFolder[] | undefined; today: readonly Export[]; onFolders: () => void }) {
  const folders = useFolders(core, news, fixed);
  const there = folders?.filter(({ gone }) => !gone) ?? [];
  const [last] = today;
  const words =
    there.length === 0
      ? size === "S"
        ? "No folder to watch."
        : "No folder to watch. Pick the one your apps export to."
      : size === "S"
        ? "Nothing is being exported."
        : `A file shows up here while an app writes it to ${namesOf(there)}.`;
  return (
    <div className="kl" data-size={size}>
      <Head icon="upload" title={size === "S" ? "Exports" : "Export progress"} />
      {folders === null ? null : last && there.length > 0 ? (
        <span className="kl-stack">
          <Hero figure={String(today.length)} words={today.length === 1 ? "export today" : "exports today"} />
          {size === "S" ? null : <span className="kd-w-label kl-cut kl-most">{`Last: ${last.name}, ${timeText(calendar, last.ended)}`}</span>}
        </span>
      ) : (
        <span className="kd-w-label kl-say">{words}</span>
      )}
      <span className="kl-foot">
        <TextButton icon="folder" onClick={onFolders}>
          Folders
        </TextButton>
      </span>
    </div>
  );
}

function State({ one }: { one: Export }) {
  // A paused one is calm and has no dot: nothing happens there now.
  return one.state === "writing" ? <Chip state="ok">Writing</Chip> : <span className="kd-chip kd-w-label">Paused</span>;
}

function Row({ one, calendar, onPress }: { one: Export; calendar: CalendarView; onPress: () => void }) {
  const { locale } = calendar;
  const done = one.state === "done";
  const size = sizeText(locale, one.bytes);
  const speed = exportSpeed(locale, one);
  const words = done ? `Done ${timeText(calendar, one.ended)}, ${size}` : `${size} written${speed === null ? "" : `, ${speed}`}`;
  return (
    <li>
      <button type="button" className="kl-plain kl-well kl-export" title={one.name} aria-label={`${one.name}. ${words}. Show it in its folder`} onClick={onPress}>
        <Glyph name={iconOf({ name: one.name, folder: false })} size={20} />
        <span className="kl-stack">
          <span className="kl-between kl-export-line">
            <span className="kd-w-title kl-cut">{one.name}</span>
            {done ? <span className="kd-w-caption kl-export-done">Done</span> : <State one={one} />}
          </span>
          <span className="kd-w-caption kl-digits kl-cut kl-most">{words}</span>
        </span>
      </button>
    </li>
  );
}

/**
 * Export progress (Figma 261:26352): the file an app is writing, how large
 * it is by now and how fast it grows. Its title opens the folders that are
 * watched.
 */
export function ExportsWidget({ size, calendar, core, exports: fixed, folders, unread: fixedUnread, picking: atFirst = false, now: fixedNow }: ExportsWidgetProps) {
  const all = useExports(core, fixed);
  const unread = useUnread(core, "exports", all, fixedUnread);
  const [picking, setPicking] = useState(atFirst);
  // A done one leaves after ten minutes, and the list at midnight.
  const now = useTick(all?.some(({ state }) => state === "done") ? "minute" : null, fixedNow);
  const { locale } = calendar;
  const from = core.exports;

  if (unread) return <Unread list="exports" size={size} icon="upload" title={size === "S" ? "Exports" : "Export progress"} />;
  if (picking) {
    return (
      <Folders
        size={size}
        core={core}
        news={all}
        folders={folders}
        onDone={() => {
          setPicking(false);
        }}
      />
    );
  }
  if (!all) {
    return (
      <div className="kl" data-size={size}>
        <Head icon="upload" title={size === "S" ? "Exports" : "Export progress"} />
      </div>
    );
  }

  const { now: one, more, today } = standing(all, now);
  const pick = () => {
    setPicking(true);
  };
  if (size === "L" ? today.length === 0 : !one) {
    return <Quiet size={size} calendar={calendar} core={core} news={all} folders={folders} today={today} onFolders={pick} />;
  }
  const title = (words: string) => (
    <button type="button" className="kl-plain" aria-label="Export progress. Choose the folders to watch" title="Choose the folders to watch" onClick={pick}>
      <Head icon="upload" title={words} />
    </button>
  );
  const open = (id: number | undefined) => (
    <TextButton
      wide={size !== "M"}
      icon="folder-open"
      onClick={() => {
        from?.show(id ?? null);
      }}
    >
      Open folder
    </TextButton>
  );

  if (size === "L") {
    return (
      <div className="kl" data-size="L">
        <span className="kl-head">
          {title("Exports")}
          <Chip>{`${String(today.length)} today`}</Chip>
        </span>
        <ul className="kl-scroll kl-exports">
          {today.map((each) => (
            <Row
              key={each.id}
              one={each}
              calendar={calendar}
              onPress={() => {
                from?.show(each.id);
              }}
            />
          ))}
        </ul>
        {open(today[0]?.id)}
      </div>
    );
  }
  if (!one) return null;

  const done = one.state === "done";
  const written = sizeText(locale, one.bytes);
  const speed = exportSpeed(locale, one);
  const extra = more > 0 ? <span className="kd-w-label">{`+${String(more)} more`}</span> : null;
  const dismiss = (
    <ChipButton
      icon="close"
      label="Dismiss"
      onClick={() => {
        from?.dismiss(one.id);
      }}
    />
  );

  if (size === "S") {
    const [figure = "", unit = ""] = written.split(" ");
    return (
      <div className="kl" data-size="S">
        <span className="kl-head">
          {title(done ? "Exported" : "")}
          {done ? dismiss : <State one={one} />}
        </span>
        <Hero figure={figure} words={unit} />
        {done ? (
          <span className="kl-foot kl-stack kl-gap-8 kl-export-s">
            <span className="kd-w-label kl-ago kl-most" title={one.name}>
              <span className="kl-cut">{`${one.name},`}</span>
              <span>{` ${timeText(calendar, one.ended)}`}</span>
            </span>
            {open(one.id)}
          </span>
        ) : (
          <span className="kl-foot kl-stack">
            <span className="kd-w-label kl-cut kl-most" title={one.name}>
              {one.name}
            </span>
            <span className="kl-between kl-export-line kl-digits">
              <span className="kd-w-label">{speed}</span>
              {extra}
            </span>
          </span>
        )}
      </div>
    );
  }

  return (
    <div className="kl" data-size="M">
      <span className="kl-head">
        {title(done ? "Exported" : "Exporting")}
        <span className="kl-export-side">
          {extra}
          {done ? dismiss : <State one={one} />}
        </span>
      </span>
      <span className="kl-export-m">
        <Glyph name={iconOf({ name: one.name, folder: false })} size={24} />
        <span className="kl-stack">
          <span className="kl-between kl-export-line">
            <span className="kd-w-title kl-cut" title={one.name}>
              {one.name}
            </span>
            {done ? <span className="kd-w-caption kl-export-done">Done</span> : <span className="kd-w-label kl-digits">{speed}</span>}
          </span>
          <span className="kd-w-caption kl-digits">{done ? `${written}, done ${timeText(calendar, one.ended)}` : `${written} written`}</span>
        </span>
      </span>
      {done ? (
        <span className="kl-foot">{open(one.id)}</span>
      ) : (
        <span className="kl-foot kl-note">
          <Glyph name="history" className="kl-quiet" />
          <span className="kd-w-caption">{`Started ${timeText(calendar, one.started)}, ${exportCount(today.length)}`}</span>
        </span>
      )}
    </div>
  );
}
