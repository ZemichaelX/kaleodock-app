import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import type { FileEntry, Files, LocalCore } from "./core";
import { FileRow } from "./FileRows";
import { bareName, dayOrTime, iconOf, useFiles } from "./files";
import { Glyph } from "./Glyph";
import { Chip, ChipButton, Head, TextButton } from "./parts";
import { useTick } from "./ticker";
import { useAsked } from "./useAsked";
import { useUnread } from "./unread";
import { Unread } from "./UnreadFace";
import { useDropped } from "./useDropped";

interface PinnedWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "files" | "unread">;
  /** For tests and the design shots. */
  unread?: boolean;
  files?: Files;
  now?: number;
}

/** "edited 18:30", "42 items". */
function pinState(calendar: CalendarView, file: FileEntry, now: number): string {
  return file.gone ? "not found" : file.items === null ? `edited ${dayOrTime(calendar, file.at, now).replace(/^Yesterday$/, "yesterday")}` : file.items === 1 ? "1 item" : `${String(file.items)} items`;
}

/** Pinned files (Figma 212:1043): the files and folders the user put here, a press away. */
export function PinnedWidget({ size, calendar, core, files: fixed, unread: fixedUnread, now: fixedNow }: PinnedWidgetProps) {
  const [files, ask] = useAsked(useFiles(core, "pinned", fixed));
  const now = useTick("minute", fixedNow);
  const unread = useUnread(core, "pins", files, fixedUnread);
  const from = core.files;
  const face = useDropped(from, from?.pinDropped);

  const title = size === "S" ? "Pinned" : "Pinned files";
  if (unread) return <Unread list="pins" size={size} icon="pin" title={title} />;

  const pins = files?.files ?? [];
  const pick = () => {
    from?.pick();
  };
  const open = (file: FileEntry) => () => {
    from?.open(file.id);
  };
  const count = `${String(pins.length)} pinned`;

  if (!files || pins.length === 0) {
    return (
      <div ref={face} className="kl" data-size={size}>
        <Head icon="pin" title={title} />
        {files ? (
          <>
            <span className="kd-w-label kl-say">{size === "S" ? "Drag a file here to pin it." : "Drag a file or folder here to pin it, or pick one."}</span>
            <span className="kl-foot">
              <TextButton icon="add" onClick={pick}>
                Pin a file
              </TextButton>
            </span>
          </>
        ) : null}
      </div>
    );
  }

  if (size !== "L") {
    const shown = pins.slice(0, size === "S" ? 2 : 4);
    return (
      <div ref={face} className="kl" data-size={size}>
        <Head icon="pin" title={title}>
          <span className="kl-note">
            {size === "M" ? <span className="kd-w-label">{count}</span> : null}
            <ChipButton icon="add" label="Pin a file" onClick={pick} />
          </span>
        </Head>
        <ul className="kl-pins">
          {shown.map((file) => (
            <li key={file.id}>
              <button
                type="button"
                className="kl-plain kl-well kl-pin"
                aria-label={`Open ${file.name}, ${pinState(calendar, file, now)}`}
                title={file.gone ? `${file.name}, not found` : file.name}
                disabled={file.gone}
                onClick={open(file)}
              >
                <Glyph name={iconOf(file)} />
                <span className="kd-w-label kl-ink kl-cut">{size === "S" ? bareName(file) : file.name}</span>
              </button>
            </li>
          ))}
        </ul>
      </div>
    );
  }

  return (
    <div ref={face} className="kl" data-size="L">
      <Head icon="pin" title={title}>
        <Chip icon="pin">{count}</Chip>
      </Head>
      <ul className="kl-files kl-scroll">
        {pins.map((file) => (
          <FileRow key={file.id} file={file} name={file.name} words={file.place ?? "This PC"} rest={pinState(calendar, file, now)} tile onPress={open(file)}>
            <button
              type="button"
              className="kl-plain kl-unpin"
              aria-label={`Unpin ${file.name}`}
              title="Unpin"
              onClick={() => {
                ask({ ...files, files: pins.filter((one) => one.id !== file.id) });
                from?.unpin(file.id);
              }}
            >
              <Glyph name="pin" />
            </button>
          </FileRow>
        ))}
      </ul>
      <span className="kl-between kl-foot">
        <span className="kd-w-caption kl-cut">Drag a file here to pin it</span>
        <TextButton icon="add" onClick={pick}>
          Pin a file
        </TextButton>
      </span>
    </div>
  );
}
