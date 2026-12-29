import type { WidgetSize } from "../../ipc/bindings";
import type { LocalCore, Measure } from "./core";
import type { DisplayStyle } from "./figure";
import { fitted } from "./figure";
import { ChipButton, Head, TextButton, Trio } from "./parts";
import { boxIn, ratioWords, sizeWords } from "./ruler";
import { Shortcut } from "./shortcut";
import { useHeard } from "./useHeard";

interface RulerWidgetProps {
  size: WidgetSize;
  core: Pick<LocalCore, "ruler">;
  /** For tests and the design shots; null is a ruler not used yet. */
  measure?: Measure | null;
}

/** The room for the box at L (Figma 261:26893). */
const ROOM = { width: 310, height: 96 };

/** A figure in pixels. */
const Pixels = ({ look, children }: { look: DisplayStyle; children: string }) => (
  <span className="kl-pixels">
    <span className={`kd-w-display-${look} kl-digits`}>{children}</span>
    <span className="kd-w-title kl-quiet">px</span>
  </span>
);

const Strip = () => <span className="kl-strip kl-foot" aria-hidden="true" />;

/** Ruler (Figma 261:27629): the user drags over something, and it is that large. */
export function RulerWidget({ size, core, measure: fixed }: RulerWidgetProps) {
  const last = useHeard(core.ruler, fixed);
  const measure = () => {
    core.ruler?.measure();
  };
  const cap = <Shortcut kind="ruler" arm={core.ruler?.arm} />;

  if (!last) {
    return (
      <div className="kl" data-size={size}>
        <Head icon="arrow-left-right" title="Ruler">
          {size === "S" ? null : cap}
        </Head>
        <span className="kd-w-label kl-say">{size === "S" ? "Drag over anything to measure it." : "Drag over anything on the screen to see how large it is, in pixels. Esc stops."}</span>
        <span className="kl-foot">
          <TextButton onClick={measure}>Measure</TextButton>
        </span>
      </div>
    );
  }

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        <Head icon="arrow-left-right" title="Ruler">
          <ChipButton icon="target" label="Measure again" onClick={measure} />
        </Head>
        <Pixels look="l">{String(last.width)}</Pixels>
        <Strip />
      </div>
    );
  }

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        <Head icon="arrow-left-right" title="Ruler">
          {cap}
        </Head>
        <span className="kl-between">
          <Pixels look={fitted(sizeWords(last), 209, "l") ?? "s"}>{sizeWords(last)}</Pixels>
          <TextButton onClick={measure}>Measure</TextButton>
        </span>
        <Strip />
      </div>
    );
  }

  return (
    <div className="kl" data-size="L">
      <Head icon="arrow-left-right" title="Ruler">
        {cap}
      </Head>
      <Pixels look={fitted(sizeWords(last), 306, "xl") ?? "s"}>{sizeWords(last)}</Pixels>
      <span className="kl-measured" aria-hidden="true">
        <span style={boxIn(last, ROOM)} />
      </span>
      <Trio
        look="display-s"
        above
        items={[
          { word: "Width", figure: String(last.width) },
          { word: "Height", figure: String(last.height) },
          { word: "Ratio", figure: ratioWords(last) },
        ]}
      />
      <span className="kl-foot">
        <TextButton onClick={measure}>Measure</TextButton>
      </span>
    </div>
  );
}
