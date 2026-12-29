import { useCallback, useEffect, useState } from "react";
import type { WidgetSize } from "../../ipc/bindings";
import { Switch } from "../../design/Switch";
import type { LocalCore, Reference } from "./core";
import { Glyph } from "./Glyph";
import { ChipButton, GlyphButton, Head, Slider, TextButton } from "./parts";
import { Shortcut } from "./shortcut";
import { useUnread } from "./unread";
import { Unread } from "./UnreadFace";
import { useDropped } from "./useDropped";
import { useHeard } from "./useHeard";

type Core = Pick<LocalCore, "reference" | "files" | "unread">;

interface ReferenceWidgetProps {
  size: WidgetSize;
  core: Core;
  /** For tests and the design shots. */
  unread?: boolean;
  reference?: Reference;
}

/** Sides the small copy is asked in: sharp on a screen at 200%. */
const SIDE = { S: 260, M: 240, L: 620 };
/** How long it says that a file is no picture, ms. */
const REFUSED = 4000;

/** The small copy: undefined until it is there, null when the picture is gone. */
function useSmall(from: Core["reference"], reference: Reference | null, side: number): string | null | undefined {
  const key = reference?.name ? `${reference.key}|${String(side)}` : undefined;
  const [read, setRead] = useState<{ key: string; url: string | null } | null>(null);
  useEffect(() => {
    if (key === undefined || !from) return undefined;
    let gone = false;
    void from.picture(side).then((url) => {
      if (!gone) setRead({ key, url });
    });
    return () => {
      gone = true;
    };
  }, [from, key, side]);
  return read !== null && read.key === key ? read.url : undefined;
}

/** Reference image (Figma 261:26729): a picture above the user's work, as clear as they like. */
export function ReferenceWidget({ size, core, reference: fixed, unread: fixedUnread }: ReferenceWidgetProps) {
  const from = core.reference;
  const reference = useHeard(from, fixed);
  const unread = useUnread(core, "reference", reference, fixedUnread);
  const small = useSmall(from, reference, SIDE[size]);
  const [refused, setRefused] = useState(0);
  useEffect(() => {
    if (refused === 0) return undefined;
    const timer = window.setTimeout(() => {
      setRefused(0);
    }, REFUSED);
    return () => {
      window.clearTimeout(timer);
    };
  }, [refused]);
  const answer = useCallback((taken: boolean) => {
    setRefused((was) => (taken ? 0 : was + 1));
  }, []);
  const drop = useCallback(() => {
    void from?.drop().then(answer);
  }, [from, answer]);
  const face = useDropped(core.files, drop);
  const pick = () => {
    void from?.pick().then(answer);
  };
  if (unread) return <Unread list="reference" size={size} icon="image" title={size === "S" ? "Reference" : "Reference image"} />;
  const cap = <Shortcut kind="reference" arm={from?.arm} />;

  if (!reference?.name || small === null) {
    const words = refused
      ? "That isn't a picture Windows can open."
      : small === null
        ? size === "S"
          ? "The picture is gone."
          : "The picture was moved or deleted. Pick it again, or another one."
        : size === "S"
          ? "Drop a picture here."
          : "Drop a picture here, or pick one. It stays above your work, as clear as you like.";
    return (
      <div ref={face} className="kl" data-size={size}>
        <Head icon="image" title={size === "S" ? "Reference" : "Reference image"} />
        {reference ? (
          <>
            <span className="kd-w-label kl-say" role="status">
              {words}
            </span>
            <span className="kl-foot">
              <TextButton icon="add" onClick={pick}>
                Pick one
              </TextButton>
            </span>
          </>
        ) : null}
      </div>
    );
  }

  const { name, opacity, through, top, shown } = reference;
  const eye = shown ? "eye" : "eye-off";
  const flip = () => {
    from?.set({ shown: !shown });
  };
  const flipWords = shown ? "Hide it on the screen" : "Show it on the screen";
  const slider = (
    <Slider
      label="Opacity"
      value={opacity}
      onSet={(percent) => {
        from?.set({ opacity: percent });
      }}
    />
  );
  const picture = (
    <button type="button" className="kl-plain kl-reference" data-off={shown ? undefined : ""} aria-label={`${name}. Pick another picture`} title="Pick another picture" onClick={pick}>
      {small === undefined ? <Glyph name="image" size={16} /> : <img src={small} alt="" />}
    </button>
  );
  const state = refused ? "Not a picture" : !shown ? "Hidden" : top ? `Pinned on top, ${String(opacity)}%` : `Shown, ${String(opacity)}%`;

  if (size === "S") {
    return (
      <div ref={face} className="kl" data-size="S">
        <Head icon="image" title={refused ? "Not a picture" : "Reference"}>
          <ChipButton icon={eye} label={flipWords} onClick={flip} />
        </Head>
        {picture}
      </div>
    );
  }

  if (size === "M") {
    return (
      <div ref={face} className="kl" data-size="M">
        <Head icon="image" title="Reference">
          <ChipButton icon={eye} label={flipWords} onClick={flip} />
        </Head>
        <span className="kl-reference-row">
          {picture}
          <span className="kl-reference-side">
            <span className="kd-w-title kl-cut" title={name}>
              {name}
            </span>
            <span className="kd-w-label kl-cut" role="status">
              {state}
            </span>
            <span className="kl-reference-slider">{slider}</span>
            {cap}
          </span>
        </span>
      </div>
    );
  }

  return (
    <div ref={face} className="kl" data-size="L">
      <Head icon="image" title={refused ? "That isn't a picture" : !shown ? "Reference, hidden" : top ? "Reference, on top" : "Reference"}>
        <span className="kl-reference-tools">
          <GlyphButton
            icon="pin"
            label={top ? "Let other windows cover it" : "Keep it on top"}
            accent={top}
            onClick={() => {
              from?.set({ top: !top });
            }}
          />
          <GlyphButton icon={eye} label={flipWords} accent={shown} onClick={flip} />
        </span>
      </Head>
      {picture}
      <span className="kl-between">
        <span className="kd-w-label kl-digits kl-reference-word">Opacity {opacity}%</span>
        {slider}
      </span>
      <span className="kl-between">
        {cap}
        <span className="kl-reference-through">
          <span className="kd-w-label">Click-through {through ? "on" : "off"}</span>
          <Switch
            on={through}
            label="Click-through"
            onChange={(on) => {
              from?.set({ through: on });
            }}
          />
        </span>
      </span>
    </div>
  );
}
