import { useCallback, useId, useRef, useState } from "react";
import { useCoreValue } from "../ipc/useCoreValue";
import { Button, PageHead, Rows, ToggleRow } from "../settings/controls";
import type { SceneName, ScenesCore, ScenesView } from "./core";
import { DESKTOP, SCENES, numberOf, startsText } from "./core";
import type { WallpapersCore } from "../wallpapers/core";
import { WallpaperQuestion } from "../wallpapers/WallpapersPage";
import { type Region, WhenRows, whenText } from "./WhenRows";
import "./scenes.css";

/** Its key, or why it has none. */
function keyText({ keys, taken }: ScenesView, number: number): string | null {
  if (!keys) return null;
  const key = `Alt+${String(number)}`;
  return taken.includes(number) ? `${key} is another app’s` : key;
}

/**
 * For the two that take each other's place in a row, the button and the chip:
 * the focus of the one that goes moves to the one that comes, not to the page.
 */
function useKeptFocus() {
  const had = useRef(false);
  return useCallback((element: HTMLElement | null) => {
    if (!element) return;
    if (had.current) element.focus({ preventScroll: true });
    had.current = false;
    // Runs before the element is taken off the page.
    return () => {
      had.current = document.activeElement === element;
    };
  }, []);
}

function SceneRow({
  core,
  view,
  scene,
  dark,
  region,
}: {
  core: ScenesCore;
  view: ScenesView;
  scene: SceneName | null;
  dark: boolean;
  region: Region;
}) {
  const id = useId();
  const [open, setOpen] = useState(false);
  const keepFocus = useKeptFocus();
  const on = view.on === scene;
  const name = scene === null ? DESKTOP : SCENES[scene].name;
  const info = view.scenes.find((one) => one.id === scene);
  const quiet = info?.quiet ?? false;
  const auto = info && whenText(info, view.games, region);
  const text =
    scene === null
      ? "Your own apps and widgets, with no Scene on."
      : on && view.byItself
        ? "Turned on by itself, and goes off by itself."
        : [info && `Starts with ${startsText(info)}.`, auto, quiet && "Turns Do not disturb on."].filter(Boolean).join(" ");
  const key = keyText(view, numberOf(view, scene));
  return (
    <div className="kd-scene">
      <div className="kd-scene-row" role="group" aria-labelledby={`${id}-name`} aria-current={on || undefined}>
        <span
          className="kd-scene-dot"
          data-scene={scene ?? "desktop"}
          data-tone={dark ? "dark" : "light"}
          aria-hidden="true"
        />
        <div className="kd-set-row-text">
          <p className="kd-set-row-title">
            <span id={`${id}-name`}>{name}</span>
            {key !== null && <span className="kd-scene-key">{key}</span>}
          </p>
          <p className="kd-set-caption" id={`${id}-text`}>
            {text}
          </p>
        </div>
        {scene !== null && (
          <button
            type="button"
            className="kd-set-button"
            aria-label={`${name} options`}
            aria-expanded={open}
            aria-controls={open ? `${id}-options` : undefined}
            onClick={() => {
              setOpen(!open);
            }}
          >
            Options
          </button>
        )}
        {on ? (
          <span ref={keepFocus} tabIndex={-1} className="kd-set-chip kd-scene-on" data-accent="true">
            <span className="kd-set-dot" aria-hidden="true" />
            On
          </span>
        ) : (
          <Button
            ref={keepFocus}
            label={scene === null ? "Back to Desktop" : `Turn on ${name}`}
            describedby={`${id}-text`}
            onClick={() => {
              core.turnOn(scene);
            }}
          >
            {scene === null ? "Go back" : "Turn on"}
          </Button>
        )}
      </div>
      {info && open && (
        <div className="kd-scene-options" id={`${id}-options`}>
          <ToggleRow
            title="Do not disturb"
            text={
              quiet
                ? `Comes on with ${name} and goes off when you leave it or quit. If you switch it off yourself, it stays off until you leave ${name}.`
                : `${name} leaves Do not disturb as you set it.`
            }
            on={quiet}
            onChange={(next) => {
              core.setQuiet(info.id, next);
            }}
          />
          <WhenRows core={core} view={view} scene={info} region={region} />
        </div>
      )}
    </div>
  );
}

/**
 * Settings > Scenes. Figma has the sidebar's item (653:47347) but no page,
 * so this one is made of the window's own rows and buttons.
 */
export function ScenesPage({
  core,
  wallpapers,
  dark,
  region,
}: {
  core: ScenesCore;
  wallpapers: Pick<WallpapersCore, "read" | "listen" | "change">;
  dark: boolean;
  region: Region;
}) {
  const view = useCoreValue(core.read, core.listen);
  const asks = useCoreValue(wallpapers.read, wallpapers.listen)?.asks ?? null;
  if (!view) return null;
  return (
    <>
      <PageHead
        title="Scenes"
        text="Each Scene has its own pinned apps, widgets and accent colour. What you change while one is on stays with it."
      />
      <p className="kd-set-caption kd-scene-unsaved" role="alert">
        {view.unsaved &&
          `${view.on === null ? DESKTOP : SCENES[view.on].name} stayed on. ${view.unsaved}`}
      </p>
      <WallpaperQuestion asks={asks} core={wallpapers} />
      <Rows>
        <SceneRow core={core} view={view} scene={null} dark={dark} region={region} />
        {view.scenes.map(({ id }) => (
          <SceneRow key={id} core={core} view={view} scene={id} dark={dark} region={region} />
        ))}
        <ToggleRow
          title="Scene shortcuts"
          text={
            view.keys
              ? "Alt+1 to Alt+7 turn a Scene on and Alt+0 goes back to Desktop. A full-screen app keeps these keys for itself."
              : "Alt with a number does nothing in Kaleo Dock."
          }
          on={view.keys}
          onChange={core.setKeys}
        />
      </Rows>
    </>
  );
}
