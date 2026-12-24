import type { WidgetSize } from "../../ipc/bindings";
import { codesOf, contrast, gradeOf, ratioText } from "./colour";
import { CodeRow, ColourForm } from "./colourParts";
import { Swatch } from "./Swatch";
import { usePicks } from "./usePicks";
import type { LocalCore } from "./core";
import { Chip, GlyphButton, Head, TextButton } from "./parts";
import type { Picks } from "./picks";
import { picked, shown } from "./picks";

interface ColourWidgetProps {
  size: WidgetSize;
  core: Pick<LocalCore, "copyText" | "takeKeyboard">;
  /** For tests and the design shots. */
  picks?: Picks;
}

/**
 * Colour picker (Figma 103:3517): the next click anywhere on the screen
 * gives its colour, already copied. M and L write it the other ways and keep
 * the last few.
 */
export function ColourWidget({ size, core, picks: fixed }: ColourWidgetProps) {
  const { all, set, copied, copy, pick, typing, setTyping } = usePicks(core.copyText, core.takeKeyboard, fixed);
  const [last, ...before] = all.picks;
  const type = () => {
    setTyping(true);
  };

  if (typing) {
    return (
      <ColourForm
        size={size}
        icon="eyedropper"
        title="Colour picker"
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
        <Head icon="eyedropper" title="Colour picker" />
        <span className="kd-w-title kl-say">Press Pick, then click any colour on screen</span>
        <span className="kl-foot">
          <TextButton primary icon="eyedropper" onClick={pick}>
            Pick
          </TextButton>
        </span>
      </div>
    );
  }

  const { hex } = last;
  const [asHex, rgb, hsl, oklch] = codesOf(hex);

  if (size === "S") {
    return (
      <button type="button" className="kl kl-plain kl-colour-s" data-size="S" aria-label={`Last colour ${hex}, RGB ${rgb.shown}. Pick another`} onClick={pick}>
        <Head icon={copied === hex ? "check" : "eyedropper"} title={copied === hex ? "Copied" : "Picked"} />
        <Swatch hex={hex} className="kl-swatch-s" />
        <span className="kl-stack kl-gap-0">
          <span className="kl-code-xl">{hex}</span>
          <span className="kd-w-label">{`RGB ${rgb.shown}`}</span>
        </span>
      </button>
    );
  }

  const pickButton = <GlyphButton accent icon="eyedropper" label="Pick a colour" onClick={pick} />;
  const title = (
    <button type="button" className="kl-plain" aria-label="Colour picker. Type a colour" onClick={type}>
      <Head icon="eyedropper" title="Colour picker" />
    </button>
  );
  const earlier = (most: number, className: string) =>
    before.slice(0, most).map((one) => (
      <Swatch
        key={one.hex}
        hex={one.hex}
        className={className}
        label={`Show ${one.hex}`}
        onClick={() => {
          set((was) => shown(was, one.hex));
        }}
      />
    ));

  if (size === "M") {
    return (
      <div className="kl kl-colour-m" data-size="M">
        {title}
        <span className="kl-colour-beside">
          <Swatch hex={hex} className="kl-swatch-m" />
          <span className="kl-stack kl-fill">
            <span className="kl-between kl-fill">
              <button
                type="button"
                className="kl-plain kl-code-xl"
                aria-label={`${hex}. Copy`}
                onClick={() => {
                  copy(hex);
                }}
              >
                {copied === hex ? "Copied" : hex}
              </button>
              {pickButton}
            </span>
            <CodeRow code={rgb} copied={copied} onCopy={copy} />
            <CodeRow code={hsl} copied={copied} onCopy={copy} />
            <span className="kl-colour-dots">{earlier(6, "kl-dot-20")}</span>
          </span>
        </span>
      </div>
    );
  }

  const ratio = contrast(hex, all.page);
  return (
    <div className="kl kl-colour-l" data-size="L">
      <span className="kl-between kl-head">
        {title}
        {pickButton}
      </span>
      <span className="kl-colour-beside">
        <Swatch hex={hex} className="kl-swatch-l" />
        <span className="kl-stack kl-gap-8">
          <span className="kl-code-xl">{hex}</span>
          <Chip state={gradeOf(ratio).state}>{`${ratioText(ratio)}:1 on ${all.page}`}</Chip>
        </span>
      </span>
      <span className="kl-well kl-colour-codes">
        {[asHex, rgb, hsl, oklch].map((code) => (
          <CodeRow key={code.name} code={code} copied={copied} onCopy={copy} />
        ))}
      </span>
      {before.length === 0 ? null : (
        <span className="kl-stack">
          <span className="kd-w-label">Recent</span>
          <span className="kl-colour-dots">{earlier(8, "kl-dot-28")}</span>
        </span>
      )}
    </div>
  );
}
