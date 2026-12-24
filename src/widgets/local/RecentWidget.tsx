import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import type { FileEntry, Files, LocalCore } from "./core";
import { FileRow } from "./FileRows";
import { allToday, bareName, dayOrTime, iconOf, useFiles } from "./files";
import { Glyph } from "./Glyph";
import { Chip, Head, TextButton } from "./parts";
import { useTick } from "./ticker";

interface RecentWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "files" | "oneShot">;
  /** For tests and the design shots. */
  files?: Files;
  now?: number;
}

/** Recent files (Figma 212:1666): what was opened last, from the list Windows keeps for the Start menu. */
export function RecentWidget({ size, calendar, core, files: fixed, now: fixedNow }: RecentWidgetProps) {
  const files = useFiles(core, "recent", fixed);
  const now = useTick("minute", fixedNow);
  const title = size === "S" ? "Recent" : "Recent files";
  const [last] = files?.files ?? [];

  if (!files || !last) {
    const words = files?.off
      ? size === "S"
        ? "Recent files are off in Windows."
        : "Recent files are off in Windows. They are in Settings, Personalisation, Start."
      : size === "S"
        ? "No files yet."
        : "No files yet. Those you open from your own folders show up here.";
    return (
      <div className="kl" data-size={size}>
        <Head icon="history" title={title} />
        {files ? <span className="kd-w-label kl-say">{words}</span> : null}
        {files && !files.off && core.oneShot ? (
          <span className="kl-foot">
            <TextButton
              onClick={() => {
                void core.oneShot?.("explorer");
              }}
            >
              Open Explorer
            </TextButton>
          </span>
        ) : null}
      </div>
    );
  }

  const words = (file: FileEntry) => (file.app === null ? "" : `${file.app}, `) + dayOrTime(calendar, file.at, now);
  const open = (file: FileEntry) => () => {
    core.files?.open(file.id);
  };

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        <Head icon="history" title={title} />
        <button type="button" className="kl-plain kl-recent-file" aria-label={`Open ${last.name}. ${words(last)}`} title={last.name} onClick={open(last)}>
          <span className="kl-file-tile">
            <Glyph name={iconOf(last)} />
          </span>
          <span className="kl-stack kl-gap-0">
            <span className="kd-w-title kl-two">{bareName(last)}</span>
            <span className="kd-w-label kl-cut">{words(last)}</span>
          </span>
        </button>
      </div>
    );
  }

  if (size === "M") {
    const rows = files.files.slice(0, 3);
    return (
      <div className="kl" data-size="M">
        <Head icon="history" title={title}>
          {allToday(rows, now) ? <span className="kd-w-label">Today</span> : null}
        </Head>
        <span className="kl-recents">
          {rows.map((file) => (
            <button key={file.id} type="button" className="kl-plain" aria-label={`Open ${file.name}. ${words(file)}`} title={file.name} onClick={open(file)}>
              <Glyph name={iconOf(file)} />
              <span className="kd-w-label kl-ink kl-cut">{file.name}</span>
              <span className="kd-w-caption kl-digits">{dayOrTime(calendar, file.at, now)}</span>
            </button>
          ))}
        </span>
      </div>
    );
  }

  return (
    <div className="kl" data-size="L">
      <Head icon="history" title={title}>
        {allToday(files.files, now) ? <Chip icon="calendar">Today</Chip> : null}
      </Head>
      <ul className="kl-files">
        {files.files.map((file) => (
          <FileRow key={file.id} file={file} name={file.name} words={file.app ?? "File"} rest={dayOrTime(calendar, file.at, now)} tile onPress={open(file)} />
        ))}
      </ul>
      <span className="kd-w-label kl-foot">Only files from your user folders</span>
    </div>
  );
}
