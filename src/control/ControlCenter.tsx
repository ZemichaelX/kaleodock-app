import { Suspense, lazy, useCallback, useEffect, useRef, useState } from "react";
import type { CSSProperties, KeyboardEvent, PointerEvent, ReactNode, RefObject } from "react";
import { ClockFlyout } from "../clock/ClockFlyout";
import { HiddenIcons } from "../tray/HiddenIcons";
import { lookAttributes } from "../design/look";
import { Icon } from "../design/Icon";
import type { IconName } from "../design/icons";
import { batteryIcon, networkIcon, soundIcon } from "../design/iconState";
import type { ControlCore, ControlView, PanelCore, PanelView, SettingsTile, TrayView } from "../ipc/core";
import { useCoreValue } from "../ipc/useCoreValue";
import { batteryLine, networkTile, outputLabels } from "./text";
import "./ControlCenter.css";

// The notifications list, loaded when the bell first opens it: most
// sessions never do, and the popups' window is lighter without it.
const BellPanel = lazy(() => import("../notifications/BellPanel"));
// And the File shelf's flyout, when its tile first opens it.
const ShelfPanel = lazy(() => import("../shelf/ShelfWidget"));
// And the keyboard layouts, when the language tile first opens them.
const LanguagePanel = lazy(() => import("../language/LanguagePanel"));

/** Slider steps for the arrow keys and Page Up and Down, as Windows' own. */
const STEP = 2;
const PAGE = 10;

const onOff = (on: boolean) => (on ? "On" : "Off");

/** A 52 px tile with a glyph, its name and its state (Figma 882:43034). */
function Tile({
  glyph,
  name,
  detail,
  on,
  pending,
  opens,
  label,
  onClick,
  children,
}: {
  glyph: IconName;
  name: string;
  detail: string | null;
  on?: boolean;
  /**
   * Waiting for Windows to confirm: neither on nor off, and no clicks,
   * until it answers.
   */
  pending?: boolean;
  /** Opens a page of Windows Settings: the Open glyph at its end. */
  opens?: boolean;
  label?: string;
  onClick: () => void;
  children?: ReactNode;
}) {
  const waiting = pending ?? false;
  const body = (
    <>
      <Icon name={glyph} />
      <span className="cc-tile-text">
        <span className="cc-tile-name">{name}</span>
        {(waiting || detail !== null) && (
          <span className="cc-tile-detail">{waiting ? "Waiting for Windows" : detail}</span>
        )}
      </span>
      {opens && <Icon name="external-link" size={16} />}
    </>
  );
  if (children) {
    // A tile with a second button (Wi-Fi's networks): the tile is a group.
    return (
      <div className="cc-tile cc-tile-split" data-on={on ? "" : undefined}>
        <button type="button" className="cc-tile-main" aria-pressed={on} aria-label={label} onClick={onClick}>
          {body}
        </button>
        {children}
      </div>
    );
  }
  return (
    <button
      type="button"
      className="cc-tile"
      data-on={on && !waiting ? "" : undefined}
      data-pending={waiting ? "" : undefined}
      aria-pressed={opens || waiting ? undefined : on}
      aria-busy={waiting || undefined}
      aria-disabled={waiting || undefined}
      aria-label={label}
      onClick={waiting ? undefined : onClick}
    >
      {body}
    </button>
  );
}

/**
 * A 244 px slider (Figma 882:43088): a 4 px track, the filled part in
 * accent/tile (ink while muted) and an 18 px knob. Drag, click, the wheel
 * or the arrow keys. While it is held it shows where the pointer is, not
 * the last value Windows reported, so the knob never jumps back.
 */
function Slider({
  value,
  label,
  valueText,
  muted,
  onSet,
}: {
  value: number;
  label: string;
  valueText: string;
  muted?: boolean;
  onSet: (percent: number) => void;
}) {
  const [held, setHeld] = useState<number | null>(null);
  const shown = held ?? value;
  const track = useRef<HTMLSpanElement>(null);
  const set = (percent: number) => {
    const next = Math.min(100, Math.max(0, Math.round(percent)));
    onSet(next);
    return next;
  };
  const fromPointer = (event: PointerEvent) => {
    const rect = track.current?.getBoundingClientRect();
    if (!rect || rect.width <= 0) return shown;
    return Math.round(Math.min(1, Math.max(0, (event.clientX - rect.left) / rect.width)) * 100);
  };
  const onKeyDown = (event: KeyboardEvent) => {
    const steps: Record<string, number> = {
      ArrowRight: STEP,
      ArrowUp: STEP,
      ArrowLeft: -STEP,
      ArrowDown: -STEP,
      PageUp: PAGE,
      PageDown: -PAGE,
    };
    if (event.key === "Home") set(0);
    else if (event.key === "End") set(100);
    else if (event.key in steps) set(shown + (steps[event.key] ?? 0));
    else return;
    event.preventDefault();
  };
  return (
    <span
      ref={track}
      className="cc-slider"
      role="slider"
      tabIndex={0}
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={shown}
      aria-valuetext={valueText}
      data-muted={muted ? "" : undefined}
      style={{ "--level": String(shown / 100) } as CSSProperties}
      onKeyDown={onKeyDown}
      onWheel={(event) => {
        if (event.deltaY !== 0) set(shown + (event.deltaY < 0 ? STEP : -STEP));
      }}
      onPointerDown={(event) => {
        if (event.button !== 0) return;
        event.currentTarget.setPointerCapture(event.pointerId);
        setHeld(set(fromPointer(event)));
      }}
      onPointerMove={(event) => {
        if (held === null) return;
        const next = fromPointer(event);
        if (next !== held) setHeld(set(next));
      }}
      onPointerUp={() => {
        setHeld(null);
      }}
      onLostPointerCapture={() => {
        setHeld(null);
      }}
    >
      <span className="cc-slider-fill" />
      <span className="cc-slider-rail">
        <span className="cc-slider-knob" />
      </span>
    </span>
  );
}

interface ControlCenterProps {
  core: ControlCore;
  tray: TrayView;
  control: ControlView | null;
}

/**
 * The Control Center (Figma 882:43423, State = Wi-Fi on, Mixed, Ethernet):
 * six tiles, then volume, the playback devices and the microphone, the
 * brightness, and the battery with the gear for Windows Settings. A part
 * the PC has nothing for (no Bluetooth, no microphone, no built-in screen,
 * no battery) is left out.
 */
export function ControlCenter({ core, tray, control }: ControlCenterProps) {
  const network = networkTile(tray.wifi, control?.wifi ?? null);
  const settings = (tile: SettingsTile) => () => void core.openSettings(tile);
  const sound = tray.sound;
  const outputs = control?.outputs ?? [];
  const labels = outputLabels(outputs);
  const battery = tray.battery;
  // As the Island and the bell: a bell while off, crossed out while on (KD-278).
  const quietGlyph: IconName = tray.quiet.on ? "bell-off" : "bell";
  const wifi = tray.wifi;
  const warm = control?.warmScreen ?? false;
  // Wi-Fi's own bars while it is in use; the full drawing while it is on
  // with nothing to measure.
  const wifiGlyph: IconName = !(network.kind === "wifi" && network.on)
    ? "wifi-off"
    : wifi && wifi.state !== "wired" && wifi.state !== "off" && wifi.state !== "online"
      ? networkIcon(wifi)
      : "wifi";
  return (
    <div className="cc-main">
      <div className="cc-tiles">
        {network.kind === "ethernet" ? (
          <Tile glyph="router" name="Ethernet" detail={network.detail} opens onClick={settings("ethernet")} />
        ) : network.kind === "online" ? (
          <Tile glyph="globe" name={network.name} detail={network.detail} opens onClick={settings("network")} />
        ) : (
          <Tile
            glyph={wifiGlyph}
            name="Wi-Fi"
            detail={network.detail}
            on={network.on}
            onClick={() => void core.setRadio("wifi", !network.on)}
          >
            <span className="cc-tile-divider" aria-hidden="true" />
            <button
              type="button"
              className="cc-tile-more"
              aria-label="Wi-Fi networks"
              onClick={settings("wifi")}
            >
              <Icon name="chevron-right" />
            </button>
          </Tile>
        )}
        {control?.bluetooth && (
          <Tile
            glyph={control.bluetooth === "on" ? "bluetooth" : "bluetooth-off"}
            name="Bluetooth"
            detail={onOff(control.bluetooth === "on")}
            on={control.bluetooth === "on"}
            onClick={() => void core.setRadio("bluetooth", control.bluetooth !== "on")}
          />
        )}
        {battery && (
          <Tile
            glyph="battery-saver"
            name="Battery saver"
            detail={onOff(control?.batterySaver ?? false)}
            on={control?.batterySaver ?? false}
            onClick={settings("batterySaver")}
          />
        )}
        <Tile glyph="plane" name="Airplane mode" detail={null} opens onClick={settings("airplaneMode")} />
        {tray.quiet.windows || tray.quiet.pending ? (
          <Tile
            glyph={quietGlyph}
            name="Do not disturb"
            detail={onOff(tray.quiet.on)}
            on={tray.quiet.on}
            pending={tray.quiet.pending}
            onClick={() => void core.setQuiet(!tray.quiet.on)}
          />
        ) : (
          // Windows' own switch can't be reached on this PC: Kaleo keeps
          // its own alerts quiet, and Windows' setting is one click away.
          // "Kaleo quiet": the long name was cut beside the link (KD-231).
          <Tile
            glyph={quietGlyph}
            name="Kaleo quiet"
            detail={onOff(tray.quiet.on)}
            on={tray.quiet.on}
            onClick={() => void core.setQuiet(!tray.quiet.on)}
          >
            <span className="cc-tile-divider" aria-hidden="true" />
            <button
              type="button"
              className="cc-tile-more"
              aria-label="Windows Do not disturb settings"
              onClick={settings("doNotDisturb")}
            >
              <Icon name="external-link" size={16} />
            </button>
          </Tile>
        )}
        <Tile
          glyph="sunset"
          name="Warm screen"
          detail={onOff(warm)}
          on={warm}
          onClick={() => void core.setWarmScreen(!warm)}
        />
      </div>
      <div className="cc-rows">
        {sound && (
          <div className="cc-row">
            <button
              type="button"
              className="cc-button"
              aria-label={sound.muted ? "Unmute" : "Mute"}
              aria-pressed={sound.muted}
              onClick={() => void core.setMuted(!sound.muted)}
            >
              <Icon name={soundIcon(sound)} />
            </button>
            <Slider
              value={sound.volume}
              label="Volume"
              valueText={sound.muted ? `${String(sound.volume)}%, muted` : `${String(sound.volume)}%`}
              muted={sound.muted}
              onSet={(percent) => void core.setVolume(percent)}
            />
            <span className="cc-value">{sound.muted ? "Muted" : `${String(sound.volume)}%`}</span>
          </div>
        )}
        {(outputs.length > 0 || control?.micMuted != null) && (
          <div className="cc-row">
            {outputs.length > 0 && (
              <div className="cc-outputs" role="radiogroup" aria-label="Play sound on">
                {outputs.map((output, at) => (
                  <button
                    key={output.id}
                    type="button"
                    role="radio"
                    className="cc-output"
                    aria-checked={output.default}
                    title={output.name}
                    data-on={output.default ? "" : undefined}
                    onClick={() => {
                      if (!output.default) void core.setOutput(output.id);
                    }}
                  >
                    <Icon name={output.headphones ? "headphones" : "volume-high"} size={16} />
                    <span className="cc-output-name">{labels[at]}</span>
                  </button>
                ))}
              </div>
            )}
            {control?.micMuted != null && (
              <button
                type="button"
                className="cc-button cc-mic"
                aria-label={control.micMuted ? "Unmute the microphone" : "Mute the microphone"}
                aria-pressed={control.micMuted}
                onClick={() => void core.setMicMuted(!control.micMuted)}
              >
                <Icon name={control.micMuted ? "microphone-off" : "microphone"} size={16} />
              </button>
            )}
          </div>
        )}
        {control?.brightness != null && (
          <div className="cc-row">
            <span className="cc-button cc-button-bare" aria-hidden="true">
              <Icon name="sun" size={16} />
            </span>
            <Slider
              value={control.brightness}
              label="Brightness"
              valueText={`${String(control.brightness)}%`}
              onSet={(percent) => void core.setBrightness(percent)}
            />
            <span className="cc-value">{`${String(control.brightness)}%`}</span>
          </div>
        )}
      </div>
      <div className="cc-divider" />
      <div className="cc-row cc-footer">
        {battery && (
          <>
            <Icon {...batteryIcon(battery, control?.batterySaver ?? false)} />
            <span className="cc-charge">{`${String(battery.percent)}%`}</span>
            <span className="cc-battery-line">{batteryLine(battery, control)}</span>
          </>
        )}
        <button type="button" className="cc-button cc-settings" aria-label="Settings" onClick={settings("settings")}>
          <Icon name="settings" />
        </button>
      </div>
    </div>
  );
}

interface PanelProps {
  core: ControlCore;
}

/**
 * The panel's size, in CSS px, reported once this panel's own content is
 * drawn (`ready`) and again whenever it changes. Reported a frame after
 * layout, when what was measured is what is painted.
 */
/** The scale an element is drawn at by its own transform (1 with none). */
function drawnScale(element: HTMLElement): { x: number; y: number } {
  const transform = getComputedStyle(element).transform;
  if (!transform || transform === "none" || typeof DOMMatrixReadOnly !== "function") return { x: 1, y: 1 };
  const matrix = new DOMMatrixReadOnly(transform);
  return { x: Math.hypot(matrix.a, matrix.b) || 1, y: Math.hypot(matrix.c, matrix.d) || 1 };
}

export function useReportSize(core: Pick<PanelCore, "panelDrawn">, seq: number | undefined, ready: boolean) {
  const root = useRef<HTMLElement>(null);
  useEffect(() => {
    const element = root.current;
    if (seq === undefined || !ready || !element) return;
    let reported = "";
    let frame = 0;
    const report = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => {
        frame = requestAnimationFrame(() => {
          // Its laid-out size: the box on screen, without the short rise
          // and scale it opens with.
          const box = element.getBoundingClientRect();
          const scale = drawnScale(element);
          const width = Math.ceil(box.width / scale.x);
          const height = Math.ceil(box.height / scale.y);
          const size = `${String(width)}x${String(height)}`;
          if (size === reported || height === 0) return;
          reported = size;
          void core.panelDrawn(seq, width, height);
        });
      });
    };
    const observer = new ResizeObserver(report);
    observer.observe(element);
    // Measured in the font it is drawn in, never a fallback.
    void document.fonts.ready.then(report);
    return () => {
      observer.disconnect();
      cancelAnimationFrame(frame);
    };
  }, [core, seq, ready]);
  return root;
}

/**
 * The longest the Control Center waits for its first reading (radios,
 * brightness, time to full) before it is drawn without it. The core waits
 * a little longer for the page (panel.rs `DRAWN_WITHIN`).
 */
export const CONTROL_WITHIN_MS = 300;
/** Past a closing panel's fade: in case its transition never ends. */
const LEAVE_MARGIN_MS = 200;

/**
 * Whether panel `seq` can be drawn: the Control Center once its reading is
 * in (or `CONTROL_WITHIN_MS` passed without it), the others at once.
 */
function useContentReady(panel: PanelView | null, control: ControlView | null): boolean {
  const [waited, setWaited] = useState<number | null>(null);
  const seq = panel?.seq;
  const needs = panel?.kind === "control" && control === null;
  useEffect(() => {
    if (seq === undefined || !needs) return;
    const timer = setTimeout(() => {
      setWaited(seq);
    }, CONTROL_WITHIN_MS);
    return () => {
      clearTimeout(timer);
    };
  }, [seq, needs]);
  return panel !== null && (!needs || waited === panel.seq);
}

/**
 * The Control Center's reading for panel `seq`: if there was none when it
 * was drawn, none for as long as it is open. The rows a reading adds stay
 * out until the next open, so a panel never grows once it is seen; values
 * in rows already there change in place.
 */
function useSettledControl(seq: number | undefined, ready: boolean, control: ControlView | null) {
  const [drawnWithout, setDrawnWithout] = useState<number | null>(null);
  if (seq !== undefined && ready && control === null && drawnWithout !== seq) {
    // Noted while rendering, before anything of it is painted.
    setDrawnWithout(seq);
  }
  return seq !== undefined && drawnWithout === seq ? null : control;
}

/** Tells the core when a closing panel has faded out. */
export function useLeave(
  core: Pick<PanelCore, "panelLeft">,
  panel: PanelView | null,
  root: RefObject<HTMLElement | null>,
) {
  const seq = panel?.seq;
  const leaving = panel?.stage === "leave";
  useEffect(() => {
    const element = root.current;
    if (seq === undefined || !leaving) return;
    let done = false;
    const left = () => {
      if (done) return;
      done = true;
      void core.panelLeft(seq);
    };
    const onEnd = (event: TransitionEvent) => {
      if (event.target === element && event.propertyName === "opacity") left();
    };
    element?.addEventListener("transitionend", onEnd);
    const out = element ? parseFloat(getComputedStyle(element).getPropertyValue("--panel-out")) : NaN;
    const timer = setTimeout(left, (Number.isFinite(out) ? out : 0) + LEAVE_MARGIN_MS);
    return () => {
      element?.removeEventListener("transitionend", onEnd);
      clearTimeout(timer);
    };
  }, [core, seq, leaving, root]);
}

const PANELS = {
  control: { className: "cc kd-glass", label: "Control Center" },
  clock: { className: "cc cc-clock kd-glass", label: "Clock and calendar" },
  hidden: { className: "cc cc-hidden kd-glass", label: "Hidden icons" },
  // The list draws its own glass card (src/notifications): the panel
  // only places it and carries its way on and off the screen.
  notifications: { className: "cc cc-notifications", label: "Notifications" },
  // The File shelf's flyout, from its tile in the dock: its own card too.
  shelf: { className: "cc cc-shelf", label: "File shelf" },
  // The keyboard layouts, from the tray's language tile: its own card too.
  language: { className: "cc cc-language", label: "Keyboard" },
} as const;

/** The tray's panels; Start search draws itself (src/search). */
type TrayPanel = PanelView & { kind: keyof typeof PANELS };

function isTrayPanel(panel: PanelView | null): panel is TrayPanel {
  return panel !== null && panel.kind !== "search";
}

/**
 * The tray's panel in the popups' window, the Control Center, the clock's
 * flyout or Hidden icons: Clear glass with surface/cover on top (Figma
 * Clear/Panel), Guard over a mixed patch and Solid with transparency
 * effects off. The core places it the flyout gap above its
 * tile once the page says how big it is, and closes it on Esc or a click
 * elsewhere.
 */
export function Panel({ core }: PanelProps) {
  const shownPanel = useCoreValue(core.getPanel, core.onPanel);
  const panel = isTrayPanel(shownPanel) ? shownPanel : null;
  const tray = useCoreValue(core.getTray, core.onTray);
  const reading = useCoreValue(core.getControl, core.onControl);
  const ready = useContentReady(panel, reading) && tray !== null;
  const control = useSettledControl(panel?.seq, ready, reading);
  const root = useReportSize(core, panel?.seq, ready);
  useLeave(core, panel, root);
  const close = useCallback(() => {
    if (panel) void core.closePanel(panel.seq);
  }, [core, panel]);
  const shown = panel?.stage === "show";
  const keyboard = panel?.keyboard ?? false;
  useEffect(() => {
    // Opened from the keyboard: the first tile takes the focus once seen.
    if (shown && keyboard) root.current?.querySelector<HTMLElement>("button")?.focus();
  }, [shown, keyboard, root]);
  useEffect(() => {
    // Esc closes it wherever the focus is in the window: opened with the
    // mouse, nothing inside the panel has the focus yet.
    if (!panel) return;
    const onKey = (event: globalThis.KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        close();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, [panel, close]);
  // Nothing of a panel is drawn before its own content can be; the core
  // keeps the window clipped away meanwhile. A new panel is a new element:
  // nothing of the last one carries over.
  if (!panel || !tray || !ready) return null;
  const { className, label } = PANELS[panel.kind];
  return (
    <section
      key={panel.seq}
      ref={root}
      className={className}
      role="dialog"
      aria-label={label}
      data-edge={panel.edge}
      data-stage={panel.stage}
      // The room beside the dock: a list with more to show scrolls inside it.
      {...lookAttributes(panel.look, panel.room ? ({ "--panel-room": `${String(panel.room)}px` } as CSSProperties) : {})}
    >
      {panel.kind === "clock" && <ClockFlyout clock={tray.clock} week={tray.week} />}
      {panel.kind === "control" && <ControlCenter core={core} tray={tray} control={control} />}
      {panel.kind === "hidden" && <HiddenIcons core={core} />}
      {panel.kind === "notifications" && core.notifications ? (
        <Suspense fallback={null}>
          <BellPanel core={core.notifications} inPanel takeFocus={shown && keyboard} />
        </Suspense>
      ) : null}
      {panel.kind === "shelf" && core.shelf ? (
        <Suspense fallback={null}>
          <ShelfPanel core={core.shelf} inPanel takeFocus={shown && keyboard} />
        </Suspense>
      ) : null}
      {panel.kind === "language" && core.language ? (
        <Suspense fallback={null}>
          <LanguagePanel core={core.language} onPicked={close} takeFocus={shown && keyboard} />
        </Suspense>
      ) : null}
    </section>
  );
}
