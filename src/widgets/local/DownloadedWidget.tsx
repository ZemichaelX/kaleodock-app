import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import type { Files, LocalCore } from "./core";
import { FileRow } from "./FileRows";
import { allToday, bareName, countToday, fileWords, iconOf, partName, partWords, sizeText, useFiles } from "./files";
import { Glyph } from "./Glyph";
import { Chip, Head, TextButton, Well } from "./parts";
import { useTick } from "./ticker";

interface DownloadedWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "files">;
  /** For tests and the design shots. */
  files?: Files;
  now?: number;
}

/**
 * Downloads (Figma 327:34924): the Downloads folder, with what a browser is
 * still writing there on top. A press opens a file.
 */
export function DownloadedWidget({ size, calendar, core, files: fixed, now: fixedNow }: DownloadedWidgetProps) {
  const files = useFiles(core, "downloads", fixed, size === "L");
  const now = useTick("minute", fixedNow);
  const { locale } = calendar;
  const [part] = files?.coming ?? [];
  const [last] = files?.files ?? [];
  const open = (id: string) => () => {
    core.files?.open(id);
  };

  if (!files || (!part && !last)) {
    return (
      <div className="kl" data-size={size}>
        <Head icon="download" title="Downloads" />
        {files ? (
          <>
            <span className="kd-w-label kl-say">{size === "S" ? "No downloads yet." : "No downloads yet. Files you download show up here."}</span>
            <span className="kl-foot">
              <TextButton
                onClick={() => {
                  core.files?.openFolder("downloads");
                }}
              >
                Open folder
              </TextButton>
            </span>
          </>
        ) : null}
      </div>
    );
  }

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        <Head icon="download" title="Downloads" />
        {part ? (
          <span className="kd-w-title kl-two">{partName(part)}</span>
        ) : last ? (
          <button type="button" className="kl-plain" aria-label={`Open ${last.name}`} title={last.name} onClick={open(last.id)}>
            <span className="kd-w-title kl-two">{bareName(last)}</span>
          </button>
        ) : null}
        <span className="kd-w-caption kl-foot kl-cut">{part ? partWords(locale, { ...part, speed: null }) : last ? fileWords(calendar, last, now) : ""}</span>
      </div>
    );
  }

  const chip = files.coming.length > 0 ? `${String(files.coming.length)} in progress` : files.today > 0 ? countToday(files) : null;
  const top = part ? (
    <Well className="kl-file-top">
      <Glyph name="package" />
      <span className="kl-stack">
        <span className="kd-w-label kl-ink kl-cut">{partName(part)}</span>
        <span className="kd-w-caption kl-cut">{partWords(locale, part)}</span>
      </span>
    </Well>
  ) : last ? (
    <button type="button" className="kl-plain kl-well kl-file-top" aria-label={`Open ${last.name}. ${fileWords(calendar, last, now)}`} title={last.name} onClick={open(last.id)}>
      <Glyph name={iconOf(last)} />
      <span className="kl-stack">
        <span className="kd-w-label kl-ink kl-cut">{last.name}</span>
        <span className="kd-w-caption kl-cut">{fileWords(calendar, last, now)}</span>
      </span>
    </button>
  ) : null;

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        <Head icon="download" title="Downloads">
          {chip ? <Chip plain>{chip}</Chip> : null}
        </Head>
        {top}
        <span className="kl-note kd-w-caption kl-foot">
          {files.today > 0 ? <Glyph name="check" /> : null}
          <span className="kl-cut">{files.today > 0 ? `${String(files.today)} finished today, ${sizeText(locale, files.todayBytes)}` : "Nothing finished today"}</span>
        </span>
      </div>
    );
  }

  const rows = part ? files.files.slice(0, 3) : files.files.slice(1, 4);
  return (
    <div className="kl" data-size="L">
      <Head icon="download" title="Downloads">
        {chip ? <Chip plain>{chip}</Chip> : null}
      </Head>
      {top}
      {rows.length > 0 ? (
        <span className="kl-stack kl-gap-8 kl-fill">
          <span className="kd-w-caption">{allToday(rows, now) ? "Earlier today" : "Earlier"}</span>
          <ul className="kl-files">
            {rows.map((file) => (
              <FileRow key={file.id} file={file} name={file.name} words={fileWords(calendar, file, now)} onPress={open(file.id)} />
            ))}
          </ul>
        </span>
      ) : null}
      <FolderFoot calendar={calendar} files={files} name="Downloads folder" onOpen={() => core.files?.openFolder("downloads")} />
    </div>
  );
}

/** The folder's size and a button that opens it. */
export function FolderFoot({ calendar, files, name, onOpen }: { calendar: CalendarView; files: Files; name: string; onOpen: () => void }) {
  const size = files.folder ? `, ${files.folder.whole ? "" : "over "}${sizeText(calendar.locale, files.folder.bytes)}` : "";
  return (
    <span className="kl-between kl-foot">
      <span className="kd-w-caption kl-cut">{name + size}</span>
      <TextButton icon="folder-open" onClick={onOpen}>
        Open folder
      </TextButton>
    </span>
  );
}
