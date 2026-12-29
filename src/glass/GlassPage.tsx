import { ChoiceRow, PageHead, Rows } from "../settings/controls";
import type { GlassChoice, ToneChoice } from "../settings/core";
import type { PageProps } from "../settings/pages";

const STYLES: readonly { value: GlassChoice; label: string }[] = [
  { value: "clear", label: "Clear" },
  { value: "prism", label: "Prism" },
  { value: "frost", label: "Frost" },
  { value: "solid", label: "Solid" },
];

const STYLE_TEXT: Record<GlassChoice, string> = {
  clear: "The wallpaper shows through as it is.",
  prism: "Clear glass with a rim tinted by the Scene’s accent colour.",
  frost: "Soft, blurred glass that keeps a busy wallpaper calm.",
  solid: "No glass. Nothing shows through.",
};

const TONES: readonly { value: ToneChoice; label: string }[] = [
  { value: "auto", label: "Auto" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
  { value: "windows", label: "Match Windows" },
];

const TONE_TEXT: Record<ToneChoice, string> = {
  auto: "Light on a bright wallpaper, dark on a dark one.",
  light: "Light on every wallpaper. The glass gets thicker where text would be hard to read.",
  dark: "Dark on every wallpaper. The glass gets thicker where text would be hard to read.",
  windows: "Light or dark as your Windows app mode is.",
};

/** Settings, Glass: the style, and light or dark. Both change at once. */
export function GlassPage({ core, view }: PageProps) {
  return (
    <>
      <PageHead title="Glass" text="What the dock, the Island and the widgets are made of." />
      <Rows>
        <ChoiceRow
          title="Style"
          text={
            !view.transparency
              ? "Windows’ transparency effects are off, so everything is solid until you turn them on."
              : view.energySaver
                ? "Energy saver is on, so everything is solid until it’s off."
                : STYLE_TEXT[view.glass]
          }
          options={STYLES}
          value={view.glass}
          onChange={(glass) => {
            core.change({ glass });
          }}
        />
        <ChoiceRow
          title="Light or dark"
          text={TONE_TEXT[view.tone]}
          options={TONES}
          value={view.tone}
          onChange={(tone) => {
            core.change({ tone });
          }}
        />
      </Rows>
    </>
  );
}
