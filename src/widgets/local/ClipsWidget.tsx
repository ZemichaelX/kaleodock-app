import { useState } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { clipOf, countText, useClips } from "./clips";
import type { Clip, Clips, LocalCore } from "./core";
import { agoText } from "./files";
import { Glyph } from "./Glyph";
import { Chip, GlyphButton, Head, Tabs } from "./parts";
import { useTick } from "./ticker";
import { useAsk } from "./useAsk";
import { useCopiedText } from "./useCopied";

interface ClipsWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "clips" | "takeKeyboard">;
  /** For tests and the design shots. */
  clips?: Clips;
  now?: number;
  pinned?: boolean;
}

/** Pause and Clear, at every size. Clear asks first: there is no way back. */
function Controls({ core, clips }: { core: ClipsWidgetProps["core"]; clips: Clips }) {
  const [asks, ask] = useAsk<true>();
  return (
    <span className="kl-clip-controls">
      {asks ? null : (
        <button
          type="button"
          className="kl-plain kl-clip-do"
          aria-label={clips.paused ? "Resume" : "Pause"}
          title={clips.paused ? "Keep what you copy again" : "Keep nothing you copy until you resume"}
          onClick={() => {
            core.clips?.pause(!clips.paused);
          }}
        >
          <Glyph name={clips.paused ? "play" : "pause"} />
        </button>
      )}
      {asks ? (
        <button
          type="button"
          className="kl-plain kl-clip-do"
          data-asks=""
          aria-label="Clear all clips, the pinned ones too? Press again"
          onClick={() => {
            core.clips?.clear();
            ask(null);
          }}
        >
          <span className="kd-w-label">Clear?</span>
        </button>
      ) : (
        <button
          type="button"
          className="kl-plain kl-clip-do"
          aria-label="Clear"
          title="Forget all clips, the pinned ones too"
          disabled={clips.kept === 0}
          onClick={() => {
            ask(true);
          }}
        >
          <Glyph name="trash" />
        </button>
      )}
    </span>
  );
}

/**
 * Clipboard history (Figma 66:2329): the last texts copied while the widget
 * is out. They stay in the core's memory and are gone with the last widget,
 * or when Kaleo Dock quits.
 */
export function ClipsWidget({ size, calendar, core, clips: fixed, now: fixedNow, pinned }: ClipsWidgetProps) {
  const [search, setSearch] = useState("");
  const [tab, setTab] = useState<"all" | "pinned">(pinned ? "pinned" : "all");
  const clips = useClips(core, search, fixed);
  const now = useTick("minute", fixedNow);
  const [copied, copy] = useCopiedText(async (id) => {
    if (!(await core.clips?.copy(Number(id)))) throw new Error("not copied");
  });
  if (!clips) {
    return (
      <div className="kl" data-size={size}>
        <Head icon="clipboard-list" title="Clipboard" />
      </div>
    );
  }

  const controls = <Controls core={core} clips={clips} />;
  const chip = clips.paused ? <Chip state="warn">Paused</Chip> : clips.kept === 0 ? <Chip>No clips</Chip> : <Chip>{countText(clips.kept, calendar.locale)}</Chip>;
  const none = clips.paused ? "Paused. Nothing you copy is kept." : size === "S" ? "Copy some text and it shows up here." : "Copy some text and it shows up here. It is never saved, and forgotten when Kaleo Dock quits.";

  if (size === "S") {
    const [last] = clips.clips;
    return (
      <div className="kl" data-size="S">
        <Head icon="clipboard-list" title="Clipboard">
          {controls}
        </Head>
        {last ? <span className="kd-w-body kl-ink kl-clip-text" dir="auto">{clipOf(last.text).words}</span> : <span className="kd-w-label kl-say">{none}</span>}
        <span className="kl-foot kl-between">
          {chip}
          {last ? (
            <GlyphButton
              icon={copied === String(last.id) ? "check" : "copy"}
              label={copied === String(last.id) ? "Copied" : "Copy it again"}
              onClick={() => {
                copy(String(last.id));
              }}
            />
          ) : null}
        </span>
      </div>
    );
  }

  const row = (clip: Clip) => {
    const what = clipOf(clip.text);
    const done = copied === String(clip.id);
    const ago = done ? "Copied" : agoText(calendar, clip.at, now);
    return (
      <li key={clip.id} className="kl-file kl-clip" data-tile="" aria-label={`${what.words}, ${ago}`}>
        <button
          type="button"
          className="kl-plain"
          aria-label={`Copy ${what.words}, ${ago}`}
          onClick={() => {
            copy(String(clip.id));
          }}
        >
          <span className="kl-file-tile">{done ? <Glyph name="check" /> : "colour" in what ? <span className="kl-swatch kl-clip-colour" style={{ background: what.colour }} /> : <Glyph name={what.icon} />}</span>
          <span className="kl-stack kl-gap-0">
            <span className={`${"colour" in what ? "kd-w-body" : "kd-w-title"} kl-ink kl-cut`} dir="auto">{what.words}</span>
            <span className="kd-w-caption">{ago}</span>
          </span>
        </button>
        <button
          type="button"
          className="kl-plain kl-unpin"
          aria-label={`Pin ${what.words}`}
          aria-pressed={clip.pinned}
          title={clip.pinned ? "Unpin" : clips.full ? "Ten are pinned already" : "Pin: it stays when newer clips push the others out"}
          disabled={!clip.pinned && clips.full}
          onClick={() => {
            core.clips?.pin(clip.id, !clip.pinned);
          }}
        >
          <Glyph name="pin" />
        </button>
      </li>
    );
  };

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        <Head icon="clipboard-list" title={clips.paused ? "Clipboard, paused" : "Clipboard"}>
          {controls}
        </Head>
        {clips.clips.length === 0 ? <span className="kd-w-label kl-say">{none}</span> : <ul className="kl-files kl-clips">{clips.clips.slice(0, 3).map(row)}</ul>}
      </div>
    );
  }

  const shown = tab === "pinned" ? clips.clips.filter((clip) => clip.pinned) : clips.clips;
  const nothing = clips.kept === 0 ? none : search.trim() !== "" ? "No clip has those words." : "Pin a clip and it stays when newer ones push the others out.";
  return (
    <div className="kl kl-gap-12" data-size="L">
      <div className="kl-clip-top">
        <label className="kl-search">
          <Glyph name="search" />
          <input
            className="kd-w-label"
            type="text"
            value={search}
            placeholder="Search clips"
            aria-label="Search clips"
            maxLength={80}
            spellCheck={false}
            autoComplete="off"
            onFocus={() => {
              core.takeKeyboard();
            }}
            onChange={(event) => {
              setSearch(event.target.value);
            }}
            onKeyDown={(event) => {
              if (event.key === "Escape") setSearch("");
            }}
          />
        </label>
        <Tabs
          label="Which clips"
          tabs={[
            { key: "all", name: "All" },
            { key: "pinned", name: "Pinned" },
          ]}
          picked={tab}
          onPick={setTab}
        />
      </div>
      {shown.length === 0 ? <span className="kd-w-label kl-say">{nothing}</span> : <ul className="kl-files kl-scroll">{shown.map(row)}</ul>}
      <span className="kl-foot kl-between">
        {chip}
        <span className="kl-note">
          <span className="kd-w-caption">Kept until you quit</span>
          {controls}
        </span>
      </span>
    </div>
  );
}
