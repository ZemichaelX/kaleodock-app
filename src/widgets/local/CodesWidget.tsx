import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { codesOf } from "./colour";
import { CodeRow, ColourForm, onPage } from "./colourParts";
import { Swatch } from "./Swatch";
import { usePicks } from "./usePicks";
import type { LocalCore } from "./core";
import { ChipButton, Head, TextButton } from "./parts";
import type { Picks } from "./picks";
import { picked, shown } from "./picks";
import { useTick } from "./ticker";
import { midnight, timeText } from "./when";

interface CodesWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "copyText" | "takeKeyboard">;
  /** For tests and the design shots. */
  picks?: Picks;
  now?: number;
}

/**
 * Colour codes (Figma 272:27729): a colour typed, pasted or picked, written
 * in every format. It shares its list with Colour picker.
 */
export function CodesWidget({ size, calendar, core, picks: fixed, now: fixedNow }: CodesWidgetProps) {
  const { all, set, copied, copy, pick, typing, setTyping } = usePicks(core.copyText, core.takeKeyboard, fixed);
  const now = useTick("minute", fixedNow);
  const [last, ...before] = all.picks;
  const type = () => {
    setTyping(true);
  };

  if (typing) {
    return (
      <ColourForm
        size={size}
        icon="palette"
        title="Colour codes"
        picks={all}
        takeKeyboard={core.takeKeyboard}
        onSave={(hex, page) => {
          set((was, at) => ({ ...(hex === null ? was : picked(was, hex, at)), page }));
          setTyping(false);
        }}
        onCancel={() => {
          setTyping(false);
        }}
      />
    );
  }

  if (!last) {
    return (
      <div className="kl" data-size={size}>
        <Head icon="palette" title="Colour codes" />
        <span className="kd-w-title kl-say">{size === "S" ? "Type a colour in any format" : "Type a colour as hex, RGB or HSL, or pick one"}</span>
        <span className="kl-foot kl-actions">
          <TextButton primary icon="edit" onClick={type}>
            Type
          </TextButton>
          {size === "S" ? null : (
            <TextButton icon="eyedropper" onClick={pick}>
              Pick
            </TextButton>
          )}
        </span>
      </div>
    );
  }

  const { hex } = last;
  const [asHex, rgb, hsl] = codesOf(hex);
  const codes = [asHex, rgb, hsl];
  const title = (
    <button type="button" className="kl-plain" aria-label="Colour codes. Type a colour" onClick={type}>
      <Head icon="palette" title="Colour codes" />
    </button>
  );

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        {title}
        <button
          type="button"
          className="kl-plain kl-codes-s"
          aria-label={`${hex}. Copy`}
          onClick={() => {
            copy(hex);
          }}
        >
          <Swatch hex={hex} className="kl-swatch-codes" />
          <span className="kl-stack kl-gap-0">
            <span className="kl-code-xl">{copied === hex ? "Copied" : hex}</span>
            <span className="kl-code-small">{rgb.copied}</span>
          </span>
        </button>
      </div>
    );
  }

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        <span className="kl-between kl-head">
          {title}
          <ChipButton icon="eyedropper" onClick={pick}>
            {last.at >= midnight(now) ? `Picked ${timeText(calendar, last.at)}` : "Pick another"}
          </ChipButton>
        </span>
        <span className="kl-colour-beside">
          <Swatch hex={hex} className="kl-swatch-codes-m" />
          <span className="kl-stack kl-gap-8 kl-fill kl-colour-middle">
            {codes.map((code) => (
              <CodeRow big key={code.name} code={code} copied={copied} onCopy={copy} />
            ))}
          </span>
        </span>
      </div>
    );
  }

  return (
    <div className="kl" data-size="L">
      <span className="kl-between kl-head">
        {title}
        <TextButton icon="eyedropper" onClick={pick}>
          Pick
        </TextButton>
      </span>
      <span className="kl-body">
        <Swatch hex={hex} className="kl-swatch-wide" />
        <span className="kl-stack kl-gap-8">
          {codes.map((code) => (
            <CodeRow big key={code.name} code={code} copied={copied} onCopy={copy} />
          ))}
        </span>
      </span>
      <span className="kl-between">
        <button type="button" className="kl-plain kl-cut" aria-label={`${onPage(hex, all.page)}. Change the page colour`} onClick={type}>
          <span className="kd-w-label">{onPage(hex, all.page)}</span>
        </button>
        <span className="kl-colour-dots" data-tight="">
          {before.slice(0, 4).map((one) => (
            <Swatch
              key={one.hex}
              hex={one.hex}
              className="kl-dot-16"
              label={`Show ${one.hex}`}
              onClick={() => {
                set((was) => shown(was, one.hex));
              }}
            />
          ))}
        </span>
      </span>
    </div>
  );
}
