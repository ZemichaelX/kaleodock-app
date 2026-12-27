/**
 * "Corners" in Settings, Dock (KD-464): three choices with a name, and
 * Custom with a slider from almost square to half circles. The dock changes
 * while the slider moves; it is saved once it is let go.
 */
import { type CSSProperties, type KeyboardEvent, useState } from "react";
import { Row, Segments } from "./controls";
import type { CornerSlider, NamedCorners, SettingsCore, SettingsView } from "./core";

type Choice = NamedCorners | "custom";

const OPTIONS: readonly { value: Choice; label: string }[] = [
  { value: "slight", label: "Slight" },
  { value: "rounded", label: "Rounded" },
  { value: "pill", label: "Pill" },
  { value: "custom", label: "Custom" },
];

const NAMES: readonly { at: NamedCorners; label: string }[] = [
  { at: "slight", label: "Slight" },
  { at: "rounded", label: "Rounded" },
  { at: "pill", label: "Pill" },
];

const TEXT: Record<NamedCorners, string> = {
  slight: "Nearly square. The tiles in the dock go with it.",
  rounded: "The default.",
  pill: "The dock’s ends are half circles.",
};

/** How near the pointer has to come for a named choice to catch, in DIP. */
const CATCH = 0.8;

/** The radius at `share`, in whole DIP. */
export function dipOf(share: number, { depth }: CornerSlider): number {
  return Math.round((share * depth) / 1000);
}

/** The share a drag to `share` gives: a named choice's when it is close to it. */
export function caught(share: number, slider: CornerSlider): number {
  const near = NAMES.find(({ at }) => (Math.abs(slider[at] - share) * slider.depth) / 1000 <= CATCH);
  return near ? slider[near.at] : share;
}

/** Where a key takes the slider, or null for a key that isn't its own. */
export function keyed(key: string, share: number, slider: CornerSlider): number | null {
  const by = (step: number) => {
    const dip = dipOf(share, slider) + step;
    if (dip <= dipOf(slider.least, slider)) return slider.least;
    if (dip >= dipOf(slider.pill, slider)) return slider.pill;
    // Rounded down, as the core does for the named ones.
    return Math.floor((dip * 1000) / slider.depth);
  };
  switch (key) {
    case "ArrowRight":
    case "ArrowUp":
      return by(1);
    case "ArrowLeft":
    case "ArrowDown":
      return by(-1);
    case "PageUp":
      return by(5);
    case "PageDown":
      return by(-5);
    case "Home":
      return slider.least;
    case "End":
      return slider.pill;
    default:
      return null;
  }
}

function words(share: number, slider: CornerSlider): string {
  const named = NAMES.find(({ at }) => slider[at] === share);
  const size = `${String(dipOf(share, slider))} px`;
  return named ? `${named.label}, ${size}` : size;
}

export function CornersRow({ core, view }: { core: SettingsCore; view: SettingsView }) {
  const { corners, cornerSlider: slider } = view;
  // Where the slider was put: it stands there until the core has answered
  // that this is saved (`done`: it was let go).
  const [held, setHeld] = useState<{ share: number; done: boolean } | null>(null);
  if (held?.done && held.share === slider.now) setHeld(null);
  const share = held?.share ?? slider.now;
  const choice = typeof corners === "string" ? corners : "custom";

  const move = (next: number) => {
    if (next === share) return;
    setHeld({ share: next, done: false });
    core.change({ tryCorners: next });
  };
  const save = (next: number) => {
    setHeld({ share: next, done: true });
    core.change({ corners: { custom: next } });
  };
  // Let go by the pointer, by the key, or by the focus going elsewhere.
  const letGo = () => {
    if (held && !held.done) save(held.share);
  };

  return (
    <Row
      title="Corners"
      text={
        choice === "custom"
          ? `${words(share, slider)}. Double-click the slider for Rounded.`
          : TEXT[choice]
      }
      control={({ labelledby, describedby }) => (
        <div className="kd-set-corners">
          <Segments
            options={OPTIONS}
            value={choice}
            labelledby={labelledby}
            describedby={describedby}
            onChange={(next) => {
              setHeld(null);
              // Custom begins where the bar is, so choosing it moves nothing.
              core.change({ corners: next === "custom" ? { custom: slider.now } : next });
            }}
          />
          {choice === "custom" && (
            <div
              className="kd-set-slider"
              style={
                {
                  "--at": (share - slider.least) / (slider.pill - slider.least),
                } as CSSProperties
              }
            >
              {NAMES.map(({ at }) => (
                <span
                  key={at}
                  className="kd-set-slider-mark"
                  aria-hidden="true"
                  style={
                    {
                      "--mark": (slider[at] - slider.least) / (slider.pill - slider.least),
                    } as CSSProperties
                  }
                />
              ))}
              <input
                type="range"
                aria-label="How round the corners are"
                aria-valuetext={words(share, slider)}
                min={slider.least}
                max={slider.pill}
                value={share}
                onChange={(event) => {
                  move(caught(event.currentTarget.valueAsNumber, slider));
                }}
                onPointerUp={letGo}
                onPointerCancel={letGo}
                onBlur={letGo}
                onKeyDown={(event: KeyboardEvent) => {
                  const next = keyed(event.key, share, slider);
                  if (next === null || event.ctrlKey || event.altKey || event.metaKey) return;
                  event.preventDefault();
                  move(next);
                }}
                onKeyUp={letGo}
                onDoubleClick={() => {
                  save(slider.rounded);
                }}
              />
            </div>
          )}
        </div>
      )}
    />
  );
}
