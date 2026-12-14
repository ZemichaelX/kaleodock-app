import { useCallback, useEffect, useRef, useState } from "react";
import type { CSSProperties, KeyboardEvent, PointerEvent, ReactNode } from "react";
import { ClockFlyout } from "../clock/ClockFlyout";
import { HiddenIcons } from "../tray/HiddenIcons";
import { lookAttributes } from "../design/look";
import { SystemGlyph } from "../design/SystemGlyph";
import type { GlyphName } from "../design/glyphs";
import { batteryGlyph, networkGlyph, soundGlyph } from "../design/glyphState";
import type { ControlCore, ControlView, PanelView, SettingsTile, TrayView } from "../ipc/core";
import { useCoreValue } from "../ipc/useCoreValue";
import { batteryLine, networkTile, outputLabels } from "./text";
import "./ControlCenter.css";

/** Slider steps for the arrow keys and Page Up and Down, as Windows' own. */
const STEP = 2;
const PAGE = 10;

/**
 * A Figma Fluent glyph for the controls the system glyphs do not cover
 * (open, chevron, settings, brightness), in the current ink (a mask over
 * `currentColor`).
 */
function Glyph({ name, size }: { name: "open" | "chevron-right" | "settings" | "brightness"; size: 16 | 20 }) {
  return <span className={`cc-glyph cc-glyph-${String(size)}`} data-glyph={name} aria-hidden="true" />;
}

/** A 52 px tile with a glyph, its name and its state (Figma 882:43034). */
function Tile({
  glyph,
  name,
  detail,
  on,
  opens,
  label,
  onClick,
  children,
}: {
  glyph: GlyphName;
  name: string;
  detail: string | null;
  on?: boolean;
  /** Opens a page of Windows Settings: the Open glyph at its end. */
  opens?: boolean;
  label?: string;
  onClick: () => void;
  children?: ReactNode;
}) {
  const body = (
    <>
      <SystemGlyph name={glyph} className="cc-glyph-20" />
      <span className="cc-tile-text">
        <span className="cc-tile-name">{name}</span>
        {detail && <span className="cc-tile-detail">{detail}</span>}
      </span>
      {opens && <Glyph name="open" size={16} />}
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
      data-on={on ? "" : undefined}
      aria-pressed={opens ? undefined : on}
      aria-label={label}
      onClick={onClick}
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
  const wifi = tray.wifi;
  // Wi-Fi's own bars while it is in use; the full drawing while it is on
  // with nothing to measure.
  const wifiGlyph: GlyphName = !(network.kind === "wifi" && network.on)
    ? "wi-fi-off"
    : wifi && wifi.state !== "wired" && wifi.state !== "off"
      ? networkGlyph(wifi)
      : "wi-fi-4";
  return (
    <div className="cc-main">
      <div className="cc-tiles">
        {network.kind === "ethernet" ? (
          <Tile glyph="ethernet-connected" name="Ethernet" detail={network.detail} opens onClick={settings("ethernet")} />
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
              <Glyph name="chevron-right" size={20} />
            </button>
          </Tile>
        )}
        {control?.bluetooth && (
          <Tile
            glyph={control.bluetooth === "on" ? "bluetooth-on" : "bluetooth-off"}
            name="Bluetooth"
            detail={control.bluetooth === "on" ? "On" : "Off"}
            on={control.bluetooth === "on"}
            onClick={() => void core.setRadio("bluetooth", control.bluetooth !== "on")}
          />
        )}
        {battery && (
          <Tile
            glyph="battery-saver"
            name="Battery saver"
            detail={control?.batterySaver ? "On" : "Off"}
            on={control?.batterySaver ?? false}
            onClick={settings("batterySaver")}
          />
        )}
        <Tile glyph="airplane-mode-default" name="Airplane mode" detail={null} opens onClick={settings("airplaneMode")} />
        <Tile glyph="bell-off" name="Do not disturb" detail={null} opens onClick={settings("doNotDisturb")} />
        <Tile glyph="night-light-default" name="Night light" detail={null} opens onClick={settings("nightLight")} />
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
              <SystemGlyph name={soundGlyph(sound)} className="cc-glyph-20" />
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
                    <SystemGlyph
                      name={output.headphones ? "headphones-default" : "speaker-2"}
                      size={16}
                      className="cc-glyph-16"
                    />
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
                <SystemGlyph name={control.micMuted ? "mic-off" : "mic-on"} size={16} className="cc-glyph-16" />
              </button>
            )}
          </div>
        )}
        {control?.brightness != null && (
          <div className="cc-row">
            <span className="cc-button cc-button-bare" aria-hidden="true">
              <Glyph name="brightness" size={16} />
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
            <SystemGlyph name={batteryGlyph(battery, control?.batterySaver ?? false)} className="cc-glyph-20" />
            <span className="cc-charge">{`${String(battery.percent)}%`}</span>
            <span className="cc-battery-line">{batteryLine(battery, control)}</span>
          </>
        )}
        <button type="button" className="cc-button cc-settings" aria-label="Settings" onClick={settings("settings")}>
          <Glyph name="settings" size={20} />
        </button>
      </div>
    </div>
  );
}

interface PanelProps {
  core: ControlCore;
}

/** The panel's size, in CSS px, reported whenever it changes. */
function useReportSize(core: ControlCore, panel: PanelView | null) {
  const root = useRef<HTMLElement>(null);
  const seq = panel?.seq;
  useEffect(() => {
    const element = root.current;
    if (seq === undefined || !element) return;
    let reported = "";
    let frame = 0;
    const report = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => {
        const box = element.getBoundingClientRect();
        const width = Math.ceil(box.width);
        const height = Math.ceil(box.height);
        const size = `${String(width)}x${String(height)}`;
        if (size === reported || height === 0) return;
        reported = size;
        void core.panelDrawn(seq, width, height);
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
  }, [core, seq]);
  return root;
}

const PANELS = {
  control: { className: "cc kd-glass", label: "Control Center" },
  clock: { className: "cc cc-clock kd-glass", label: "Clock and calendar" },
  hidden: { className: "cc cc-hidden kd-glass", label: "Hidden icons" },
} as const;

/**
 * The tray's panel in the popups' window, the Control Center, the clock's
 * flyout or Hidden icons: Clear glass with surface/cover on top (Figma
 * Clear/Panel), Guard over a mixed patch and Solid with transparency
 * effects off. The core places it the flyout gap above its
 * tile once the page says how big it is, and closes it on Esc or a click
 * elsewhere.
 */
export function Panel({ core }: PanelProps) {
  const panel = useCoreValue(core.getPanel, core.onPanel);
  const tray = useCoreValue(core.getTray, core.onTray);
  const control = useCoreValue(core.getControl, core.onControl);
  const root = useReportSize(core, panel);
  const close = useCallback(() => {
    if (panel) void core.closePanel(panel.seq);
  }, [core, panel]);
  useEffect(() => {
    // Opened from the keyboard: the first tile takes the focus.
    if (panel?.keyboard) root.current?.querySelector<HTMLElement>("button")?.focus();
  }, [panel, root]);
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
  if (!panel || !tray) return null;
  const { className, label } = PANELS[panel.kind];
  return (
    <section ref={root} className={className} role="dialog" aria-label={label} {...lookAttributes(panel.look)}>
      {panel.kind === "clock" && <ClockFlyout clock={tray.clock} />}
      {panel.kind === "control" && <ControlCenter core={core} tray={tray} control={control} />}
      {panel.kind === "hidden" && <HiddenIcons core={core} />}
    </section>
  );
}
