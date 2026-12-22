// What Colour picker and Colour codes share: the picks, a row for each way
// to write a colour, earlier picks, and the form to type one.
import { useState } from "react";
import type { WidgetSize } from "../../ipc/bindings";
import type { Code, Hex } from "./colour";
import { contrast, gradeOf, ratioText, readColour } from "./colour";
import type { LocalCore } from "./core";
import type { GlyphName } from "./Glyph";
import { Glyph } from "./Glyph";
import { Field, Form, Head } from "./parts";
import type { Picks } from "./picks";
import { canPick, pickColour, pickStore, picked } from "./picks";
import { useStore } from "./store";
import { useCopiedText } from "./useCopied";

/** The picks, and `pick`: the next click anywhere on the screen is the new one, copied at once. */
export function usePicks(copyText: LocalCore["copyText"], takeKeyboard: (() => void) | undefined, fixed: Picks | undefined) {
  const [all, set] = useStore(pickStore, 0, fixed);
  const [copied, copy] = useCopiedText(copyText);
  const [typing, setTyping] = useState(false);
  const pick = () => {
    if (!canPick()) {
      setTyping(true);
      return;
    }
    // Escape leaves the eyedropper.
    takeKeyboard?.();
    void pickColour().then((hex) => {
      if (hex === null) return;
      set((was, at) => picked(was, hex, at));
      copy(hex);
    });
  };
  return { all, set, copied, copy, pick, typing, setTyping };
}

export function Swatch({ hex, className, label, onClick }: { hex: Hex; className: string; label?: string; onClick?: () => void }) {
  if (!onClick) return <span className={`kl-swatch ${className}`} style={{ background: hex }} aria-hidden="true" />;
  return <button type="button" className={`kl-swatch ${className}`} style={{ background: hex }} aria-label={label} title={label} onClick={onClick} />;
}

/** One way to write a colour; pressing the row copies it. */
export function CodeRow({ code, copied, big, onCopy }: { code: Code; copied: string | null; big?: boolean; onCopy: (text: string) => void }) {
  return (
    <button
      type="button"
      className="kl-plain kl-colour-row kl-fill"
      data-big={big ? "" : undefined}
      aria-label={`${code.name} ${code.shown}. Copy`}
      onClick={() => {
        onCopy(code.copied);
      }}
    >
      <span>{code.name}</span>
      <span>{code.shown}</span>
      <Glyph name={copied === code.copied ? "check" : "copy"} size={16} />
    </button>
  );
}

/** "On #F4EFE6: 3.9:1, large text only". */
export function onPage(hex: Hex, page: Hex): string {
  const ratio = contrast(hex, page);
  return `On ${page}: ${ratioText(ratio)}:1, ${gradeOf(ratio).words}`;
}

/** A colour typed or pasted, written any of the ways, and the page it is measured on. */
export function ColourForm({
  size,
  icon,
  title,
  picks,
  takeKeyboard,
  onSave,
  onCancel,
}: {
  size: WidgetSize;
  icon: GlyphName;
  title: string;
  picks: Picks;
  takeKeyboard: () => void;
  onSave: (hex: Hex | null, page: Hex) => void;
  onCancel: () => void;
}) {
  const [text, setText] = useState("");
  const [page, setPage] = useState(picks.page);
  const hex = readColour(text)?.hex ?? null;
  const on = readColour(page)?.hex ?? null;
  return (
    <div className="kl" data-size={size}>
      {size === "L" ? <Head icon={icon} title={title} /> : null}
      <Form
        ready={on !== null && (text.trim() === "" || hex !== null)}
        takeKeyboard={takeKeyboard}
        onSave={() => {
          if (on !== null) onSave(hex, on);
        }}
        onCancel={onCancel}
      >
        <Field label="Hex, RGB or HSL" value={text} autoFocus onChange={setText} />
        <label className="kl-stack">
          <span className="kd-w-caption">Contrast is measured on</span>
          <Field label="Page colour" value={page} onChange={setPage} />
        </label>
      </Form>
    </div>
  );
}
