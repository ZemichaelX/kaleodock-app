import { useState } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import type { FileEntry, Files, LocalCore } from "./core";
import { countToday, shotName, sizeText, useFileCopied, useFiles, useShot } from "./files";
import { Glyph } from "./Glyph";
import { OpenApp } from "./OpenAppButton";
import { GlyphButton, Head } from "./parts";
import { useTick } from "./ticker";

interface ScreenshotWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  core: Core;
  /** For tests and the design shots. */
  files?: Files;
  now?: number;
}

type Core = Pick<LocalCore, "files" | "apps">;

/** Windows' own keys for a picture of the screen, saved in Screenshots. */
const Keys = ({ said }: { said?: string | undefined }) => (
  <span className="kl-keycap kd-w-caption" role="status">
    {said ?? "Win + PrtScn"}
  </span>
);

/** The picture itself, on a button. */
function Picture({ core, file, side, label, picked, done, onPress }: { core: Core; file: FileEntry; side: number; label: string; picked?: boolean; done?: boolean; onPress: () => void }) {
  const shot = useShot(core, file, side);
  return (
    <button type="button" className="kl-plain kl-shot" data-side={side} aria-label={label} aria-pressed={picked} title={file.name} onClick={onPress}>
      {shot ? <img src={shot.url} alt="" /> : <Glyph name="image" size={16} />}
      {done ? (
        <span className="kl-shot-done">
          <Glyph name="check" size={16} />
        </span>
      ) : null}
    </button>
  );
}

/** Screenshot (Figma 248:21343): the latest one as a picture, and a press copies it. */
export function ScreenshotWidget({ size, calendar, core, files: fixed, now: fixedNow }: ScreenshotWidgetProps) {
  const files = useFiles(core, "screenshots", fixed);
  const now = useTick("minute", fixedNow);
  const [copied, copy] = useFileCopied(core);
  const [picked, setPicked] = useState<string | null>(null);
  const shown = files?.files.slice(0, 4) ?? [];
  const [last] = shown;
  const title = size === "S" ? "Screenshot" : "Screenshots";

  if (!files || !last) {
    return (
      <div className="kl" data-size={size}>
        <Head icon="scan" title={title} />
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

  const copies = (file: FileEntry) => ({
    label: `Copy ${shotName(calendar, file, now)}`,
    done: copied === file.id,
    onPress: () => {
      copy(file.id);
    },
  });

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        <Head icon="scan" title={title} />
        <Picture core={core} file={last} side={130} {...copies(last)} />
        <span className="kl-foot">
          <Keys said={copied === last.id ? "Copied" : undefined} />
        </span>
      </div>
    );
  }

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        <Head icon="scan" title={title}>
          <span className="kd-w-label">{countToday(files)}</span>
        </Head>
        <span className="kl-shots">
          {shown.slice(0, 3).map((file) => (
            <Picture key={file.id} core={core} file={file} side={98} {...copies(file)} />
          ))}
        </span>
        <span className="kl-between kl-foot">
          <span className="kd-w-caption kl-cut" role="status">
            {copied === null ? "Press one to copy it" : "Copied"}
          </span>
          <Keys />
        </span>
      </div>
    );
  }

  const main = shown.find((file) => file.id === picked) ?? last;
  return (
    <div className="kl kl-gallery" data-size="L">
      <Head icon="scan" title={title}>
        <Keys />
      </Head>
      <MainShot core={core} calendar={calendar} file={main} now={now} copied={copied === main.id} copy={copy} />
      <span className="kl-shots kl-foot">
        {shown.map((file) => (
          <Picture
            key={file.id}
            core={core}
            file={file}
            side={72}
            label={`Show ${shotName(calendar, file, now)}`}
            picked={file.id === main.id}
            onPress={() => {
              setPicked(file.id === last.id ? null : file.id);
            }}
          />
        ))}
      </span>
    </div>
  );
}

function MainShot({ core, calendar, file, now, copied, copy }: { core: Core; calendar: CalendarView; file: FileEntry; now: number; copied: boolean; copy: (id: string) => void }) {
  const shot = useShot(core, file, 310);
  const name = shotName(calendar, file, now);
  const size = sizeText(calendar.locale, file.bytes);
  return (
    <>
      <Picture
        core={core}
        file={file}
        side={310}
        label={`Open ${name}`}
        onPress={() => {
          core.files?.open(file.id);
        }}
      />
      <span className="kl-between">
        <span className="kl-stack kl-gap-0">
          <span className="kd-w-title kl-cut">{name}</span>
          <span className="kd-w-caption kl-cut" role="status">
            {copied ? "Copied" : shot ? `${String(shot.wide)} x ${String(shot.high)}, ${size}` : size}
          </span>
        </span>
        <span className="kl-note">
          <GlyphButton
            icon={copied ? "check" : "copy"}
            label={`Copy ${name}`}
            onClick={() => {
              copy(file.id);
            }}
          />
          <GlyphButton
            icon="folder-open"
            label={`Show ${name} in its folder`}
            onClick={() => {
              core.files?.show(file.id);
            }}
          />
        </span>
      </span>
    </>
  );
}
