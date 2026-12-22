import { useState } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import type { LocalCore } from "./core";
import { Glyph } from "./Glyph";
import { Chip, GlyphButton, Head, TextButton } from "./parts";
import { settle, useStore } from "./store";
import { useTick } from "./ticker";
import { useCopied } from "./useCopied";
import type { Uuids } from "./uuids";
import { another, today, uuidStore } from "./uuids";
import { midnight, timeText } from "./when";

interface UuidWidgetProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "copyText">;
  /** For tests and the design shots. */
  uuids?: Uuids;
  now?: number;
}

/** The widget's UUIDs; `copy` puts the one shown on the clipboard and notes when. */
export function useUuids(id: number, copyText: LocalCore["copyText"], fixed: Uuids | undefined) {
  useState(() => {
    if (fixed === undefined) settle(uuidStore, id);
  });
  const [uuids, set] = useStore(uuidStore, id, fixed);
  const [copied, copyId] = useCopied(async (text) => {
    await copyText(text);
    set((was, at) => ({ ...was, copied: at }));
  });
  const copy = () => {
    copyId(uuids.id);
  };
  return { uuids, set, copy, copied };
}

/**
 * UUID (Figma 272:28628): a random version 4 one to copy, a new one on
 * request, and at L the ones from earlier today.
 */
export function UuidWidget({ id, size, calendar, core, uuids: fixed, now: fixedNow }: UuidWidgetProps) {
  const { uuids, set, copy, copied: just } = useUuids(id, core.copyText, fixed);
  const now = useTick("minute", fixedNow);
  const [again, setAgain] = useState<string | null>(null);
  const renew = () => {
    set(another);
  };
  const copied = uuids.copied !== null && uuids.copied >= midnight(now) ? uuids.copied : null;

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        <Head icon="key" title="UUID" />
        <span className="kl-code-big kl-code-uuid">{uuids.id}</span>
        <span className="kl-foot kl-actions kl-uuid-buttons">
          <GlyphButton icon={just ? "check" : "copy"} label={just ? "Copied" : "Copy"} onClick={copy} />
          <GlyphButton icon="refresh" label="New UUID" onClick={renew} />
        </span>
      </div>
    );
  }

  const head = <Head icon="key" title="UUID v4">{copied === null ? null : <Chip icon="check" state="ok">{`Copied ${timeText(calendar, copied)}`}</Chip>}</Head>;
  const main = (
    <span className="kl-well kl-code">
      <span className="kl-code-big kl-code-one">{uuids.id}</span>
    </span>
  );
  const buttons = (
    <span className="kl-actions">
      <TextButton primary icon="copy" onClick={copy}>
        Copy
      </TextButton>
      <TextButton icon="refresh" onClick={renew}>
        New
      </TextButton>
    </span>
  );

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        {head}
        {main}
        <span className="kl-foot">{buttons}</span>
      </div>
    );
  }

  const earlier = today(uuids, now);
  return (
    <div className="kl" data-size="L">
      {head}
      <span className="kl-body">
        {main}
        {buttons}
        {earlier.length === 0 ? null : (
          <span className="kl-stack kl-most">
            <span className="kd-w-caption">Earlier today</span>
            {earlier.map((one) => (
              <button
                key={one.id}
                type="button"
                className="kl-plain kl-between kl-fill kl-code-row"
                aria-label={`${one.id}. Copy`}
                onClick={() => {
                  void core.copyText(one.id).then(
                    () => {
                      setAgain(one.id);
                    },
                    () => undefined,
                  );
                }}
              >
                <span>{one.id}</span>
                <Glyph name={again === one.id ? "check" : "copy"} size={16} />
              </button>
            ))}
          </span>
        )}
      </span>
      <span className="kd-w-caption">{earlier.length === 0 ? "Version 4, random" : "Version 4, random. Click any to copy it again"}</span>
    </div>
  );
}
