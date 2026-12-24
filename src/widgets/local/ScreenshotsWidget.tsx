import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import type { Files, LocalCore } from "./core";
import { FolderFoot } from "./DownloadedWidget";
import { FileRow } from "./FileRows";
import { agoText, allToday, countToday, fileWords, shotName, sizeText, useFileCopied, useFiles } from "./files";
import { Glyph } from "./Glyph";
import { OpenApp } from "./OpenAppButton";
import { Chip, GlyphButton, Head, Well } from "./parts";
import { useTick } from "./ticker";

interface ScreenshotsWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "files" | "apps">;
  /** For tests and the design shots. */
  files?: Files;
  now?: number;
}

/** Screenshots (Figma 471:46263): the ones taken last, to open or copy again. */
export function ScreenshotsWidget({ size, calendar, core, files: fixed, now: fixedNow }: ScreenshotsWidgetProps) {
  const files = useFiles(core, "screenshots", fixed, size === "L");
  const now = useTick("minute", fixedNow);
  const [copied, copy] = useFileCopied(core);
  const [last, ...earlier] = files?.files ?? [];

  if (!files || !last) {
    return (
      <div className="kl" data-size={size}>
        <Head icon="scan" title="Screenshots" />
        {files ? (
          <>
            <span className="kd-w-label kl-say">{size === "S" ? "No screenshots yet. Win + PrtScn takes one." : "No screenshots yet. Win + PrtScn takes one and saves it in your Screenshots folder."}</span>
            <span className="kl-foot">
              <OpenApp core={core.apps} wanted="snip" />
            </span>
          </>
        ) : null}
      </div>
    );
  }

  const name = shotName(calendar, last, now);
  const done = copied === last.id;

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        <Head icon="scan" title="Screenshots" />
        <button
          type="button"
          className="kl-plain kl-file-face"
          aria-label={`Copy ${name}`}
          title="Copy"
          onClick={() => {
            copy(last.id);
          }}
        >
          <span className="kd-w-title kl-two">{name}</span>
          <span className="kd-w-caption kl-cut" role="status">
            {done ? "Copied" : agoText(calendar, last.at, now)}
          </span>
        </button>
      </div>
    );
  }

  const open = (id: string) => () => {
    core.files?.open(id);
  };
  const head = (
    <Head icon="scan" title="Screenshots">
      {files.today > 0 ? <Chip state="ok">{countToday(files)}</Chip> : null}
    </Head>
  );
  const top = (
    <Well className="kl-file-top">
      <button type="button" className="kl-plain" aria-label={`Open ${name}`} title={last.name} onClick={open(last.id)}>
        <Glyph name="scan" />
        <span className="kl-stack">
          <span className="kd-w-label kl-ink kl-cut">{name}</span>
          <span className="kd-w-caption kl-cut" role="status">
            {done ? "Copied" : last.place === null ? agoText(calendar, last.at, now) : `Saved in ${last.place}`}
          </span>
        </span>
      </button>
      <GlyphButton
        icon={done ? "check" : "copy"}
        label={`Copy ${name}`}
        onClick={() => {
          copy(last.id);
        }}
      />
    </Well>
  );

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        {head}
        {top}
        <span className="kl-note kd-w-caption kl-foot">
          {files.today > 0 ? <Glyph name="check" /> : null}
          <span className="kl-cut">{files.today > 0 ? `${sizeText(calendar.locale, files.todayBytes)} today` : "None today"}</span>
        </span>
      </div>
    );
  }

  const rows = earlier.slice(0, 3);
  return (
    <div className="kl" data-size="L">
      {head}
      {top}
      {rows.length > 0 ? (
        <span className="kl-stack kl-gap-8 kl-fill">
          <span className="kd-w-caption">{allToday(rows, now) ? "Earlier today" : "Earlier"}</span>
          <ul className="kl-files">
            {rows.map((file) => (
              <FileRow key={file.id} file={file} name={shotName(calendar, file, now)} words={fileWords(calendar, file, now)} onPress={open(file.id)} />
            ))}
          </ul>
        </span>
      ) : null}
      <FolderFoot calendar={calendar} files={files} name="Screenshots folder" onOpen={() => core.files?.openFolder("screenshots")} />
    </div>
  );
}
