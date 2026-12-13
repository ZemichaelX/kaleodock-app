import { useEffect, useMemo, useRef, useState } from "react";
import type { KeyboardEvent, MouseEvent, PointerEvent, WheelEvent } from "react";
import type { PxRect, TrayCore, TrayTile, TrayView } from "../ipc/core";
import { useCoreValue } from "../ipc/useCoreValue";
import { TOOLTIP_DWELL_MS } from "../dock/usePreviewTrigger";
import { clockFormatter, untilNextTick } from "./clock";
import { useTileOrder } from "./useTileOrder";
import type { SlotProps } from "./useTileOrder";
import "./Tray.css";

type Battery = NonNullable<TrayView["battery"]>;
type Wifi = NonNullable<TrayView["wifi"]>;
type Sound = NonNullable<TrayView["sound"]>;

/** Wheel steps on the sound tile, as on Windows' own volume. */
const WHEEL_STEP = 2;

/** The tray from the core, and the latest one only. */
export function useTray(core: TrayCore): TrayView | null {
  const [tray, setTray] = useState<TrayView | null>(null);
  useEffect(() => {
    let active = true;
    const seen = { event: false };
    let stop: (() => void) | undefined;
    void core
      .onTray((next) => {
        seen.event = true;
        if (active) setTray(next);
      })
      .then((unlisten) => {
        if (active) stop = unlisten;
        else unlisten();
      });
    void core.getTray().then((current) => {
      if (active && !seen.event) setTray(current);
    });
    return () => {
      active = false;
      stop?.();
    };
  }, [core]);
  return tray;
}

/** The battery's colour: Figma's thresholds, 22% and 8%. */
export function batteryLevel(percent: number): "charge" | "low" | "critical" {
  if (percent <= 8) return "critical";
  if (percent <= 22) return "low";
  return "charge";
}

export function batteryLabel(battery: Battery): string {
  const state = battery.charging ? ", charging" : battery.plugged ? ", plugged in" : "";
  return `Battery ${String(battery.percent)}%${state}`;
}

/** What a wired connection reaches, in words. */
function wiredText(link: "internet" | "local" | "none"): string {
  switch (link) {
    case "internet":
      return "Ethernet";
    case "local":
      return "No internet";
    case "none":
      return "Not connected";
  }
}

export function wifiLabel(wifi: Wifi): string {
  switch (wifi.state) {
    case "wired":
      return wifi.link === "internet" ? "Ethernet, connected" : `Ethernet, ${wiredText(wifi.link).toLowerCase()}`;
    case "off":
      return "Wi-Fi off";
    case "disconnected":
      return "Wi-Fi, not connected";
    case "connecting":
      return "Wi-Fi, connecting";
    case "connected":
      return wifi.name ? `Wi-Fi, connected to ${wifi.name}` : "Wi-Fi, connected";
  }
}

/** The tile's words (Figma 425:22690): the network's name, or the state. */
function wifiText(wifi: Wifi): string {
  switch (wifi.state) {
    case "wired":
      return wiredText(wifi.link);
    case "off":
      return "Off";
    case "disconnected":
      return "Not connected";
    case "connecting":
      return "Connecting";
    case "connected":
      return wifi.name || "Connected";
  }
}

function wifiGlyph(wifi: Wifi): string {
  switch (wifi.state) {
    case "wired":
      return "wired";
    case "off":
    case "disconnected":
      return "wifi-off";
    case "connecting":
      return "wifi-connecting";
    case "connected":
      return wifi.strong ? "wifi-strong" : "wifi-weak";
  }
}

/** A tile's rectangle in the dock window, in physical pixels. */
function anchorOf(element: Element): PxRect {
  const rect = element.getBoundingClientRect();
  const scale = window.devicePixelRatio;
  return {
    x: Math.round(rect.left * scale),
    y: Math.round(rect.top * scale),
    width: Math.round(rect.width * scale),
    height: Math.round(rect.height * scale),
  };
}

/**
 * Opens (or, open, closes) the Control Center above the tile. A click the
 * keyboard made (Enter or Space: no pointer, so `detail` is 0) gives the
 * panel the keyboard focus.
 */
function openPanel(core: TrayCore, tile: TrayTile, event: MouseEvent<HTMLElement>) {
  void core.openTile(tile, anchorOf(event.currentTarget), event.detail === 0);
}

/** `data-panel="open"` on the tile whose panel is on screen (Figma Panel = Open). */
function panelState(open: boolean) {
  return open ? "open" : undefined;
}

/**
 * Resting on the battery or sound tile shows its two lines above it (Figma
 * 431:24357), as long as on an app; leaving it, pressing or the wheel
 * hides them.
 */
function useTileTooltip(core: TrayCore, tile: "battery" | "sound") {
  const timer = useRef(0);
  const shown = useRef(false);
  const hide = () => {
    window.clearTimeout(timer.current);
    if (shown.current) {
      shown.current = false;
      void core.hideTooltip();
    }
  };
  useEffect(
    () => () => {
      window.clearTimeout(timer.current);
      if (shown.current) void core.hideTooltip();
    },
    [core],
  );
  const rest = (event: PointerEvent<HTMLElement>) => {
    const element = event.currentTarget;
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => {
      shown.current = true;
      void core.showTooltip(tile, anchorOf(element));
    }, TOOLTIP_DWELL_MS);
  };
  return { hide, hover: { onPointerEnter: rest, onPointerLeave: hide, onPointerDownCapture: hide } };
}

function BatteryTile({
  battery,
  core,
  slot,
  open,
}: {
  battery: Battery;
  core: TrayCore;
  slot: SlotProps;
  open: boolean;
}) {
  const moving = battery.charging && battery.percent < 100;
  const { hover } = useTileTooltip(core, "battery");
  return (
    <button
      type="button"
      {...hover}
      {...slot}
      className="tile tile-battery"
      data-level={batteryLevel(battery.percent)}
      data-panel={panelState(open)}
      aria-expanded={open}
      data-moving={moving ? "" : undefined}
      aria-label={batteryLabel(battery)}
      style={{ ...slot.style, "--battery-level": String(battery.percent / 100) } as React.CSSProperties}
      onClick={(event) => {
        openPanel(core, "battery", event);
      }}
    >
      <span className="battery-liquid" aria-hidden="true">
        <span className="battery-wave" />
      </span>
      <span className="battery-lens" aria-hidden="true">
        {battery.charging && <span className="tile-glyph glyph-bolt" />}
        <span>{battery.percent}%</span>
      </span>
      <span className="tile-glyph glyph-battery" aria-hidden="true" data-charging={battery.charging ? "" : undefined} />
    </button>
  );
}

function WifiTile({ wifi, core, slot, open }: { wifi: Wifi; core: TrayCore; slot: SlotProps; open: boolean }) {
  return (
    <button
      type="button"
      {...slot}
      className="tile tile-wifi"
      data-state={wifi.state}
      data-panel={panelState(open)}
      aria-expanded={open}
      aria-label={wifiLabel(wifi)}
      onClick={(event) => {
        openPanel(core, "wifi", event);
      }}
    >
      <span className={`tile-glyph glyph-${wifiGlyph(wifi)}`} aria-hidden="true" />
      <span className="tile-text">{wifiText(wifi)}</span>
    </button>
  );
}

function SoundTile({ sound, core, slot, open }: { sound: Sound; core: TrayCore; slot: SlotProps; open: boolean }) {
  // While the knob is held, the tile shows where it is, not the last value
  // Windows reported, so the knob never jumps back under the pointer.
  const [held, setHeld] = useState<number | null>(null);
  const volume = held ?? sound.volume;
  const track = useRef<HTMLSpanElement>(null);

  const fromPointer = (event: PointerEvent) => {
    const element = track.current;
    if (!element) return volume;
    const rect = element.getBoundingClientRect();
    const at = rect.width > 0 ? (event.clientX - rect.left) / rect.width : 0;
    return Math.round(Math.min(1, Math.max(0, at)) * 100);
  };

  const set = (percent: number) => {
    const next = Math.min(100, Math.max(0, Math.round(percent)));
    void core.setVolume(next);
    return next;
  };

  const onKeyDown = (event: KeyboardEvent) => {
    const steps: Record<string, number> = {
      ArrowRight: WHEEL_STEP,
      ArrowUp: WHEEL_STEP,
      ArrowLeft: -WHEEL_STEP,
      ArrowDown: -WHEEL_STEP,
      PageUp: 10,
      PageDown: -10,
    };
    if (event.key === "Home") set(0);
    else if (event.key === "End") set(100);
    else if (event.key in steps) set(volume + (steps[event.key] ?? 0));
    else if (event.key === "Enter") {
      // Enter on the volume opens the Control Center, with the keyboard.
      void core.openTile("sound", anchorOf(event.currentTarget.parentElement ?? event.currentTarget), true);
    } else return;
    event.preventDefault();
  };

  const tooltip = useTileTooltip(core, "sound");
  const onWheel = (event: WheelEvent) => {
    if (event.deltaY === 0) return;
    tooltip.hide();
    set(volume + (event.deltaY < 0 ? WHEEL_STEP : -WHEEL_STEP));
  };

  const output = sound.headphones ? "headphones" : "speaker";
  const name = sound.headphones ? "Headphones" : "Speakers";
  return (
    <div
      {...slot}
      className="tile tile-sound"
      data-muted={sound.muted ? "" : undefined}
      data-panel={panelState(open)}
      onWheel={onWheel}
      onClick={(event) => {
        // The tile's own padding, not the mute or the slider: the panel.
        if (event.target === event.currentTarget) openPanel(core, "sound", event);
      }}
      {...tooltip.hover}
    >
      <button
        type="button"
        className="sound-mute"
        aria-label={sound.muted ? `Unmute ${name.toLowerCase()}` : `Mute ${name.toLowerCase()}`}
        aria-pressed={sound.muted}
        onClick={() => void core.setMuted(!sound.muted)}
      >
        <span className={`tile-glyph glyph-${sound.muted ? "muted" : output}`} aria-hidden="true" />
      </button>
      <span
        ref={track}
        className="sound-slider"
        role="slider"
        tabIndex={0}
        aria-label={`${name} volume`}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={volume}
        aria-valuetext={sound.muted ? `${String(volume)}%, muted` : `${String(volume)}%`}
        style={{ "--volume": String(volume / 100) } as React.CSSProperties}
        onKeyDown={onKeyDown}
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
        <span className="sound-fill" />
        <span className="sound-knob" />
      </span>
    </div>
  );
}

function ClockTile({ clock, core, slot }: { clock: TrayView["clock"]; core: TrayCore; slot: SlotProps }) {
  const format = useMemo(() => clockFormatter(clock), [clock]);
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    let timer = 0;
    const tick = () => {
      const date = new Date();
      setNow(date);
      timer = window.setTimeout(tick, untilNextTick(date, clock.seconds));
    };
    tick();
    return () => {
      window.clearTimeout(timer);
    };
  }, [clock.seconds]);
  const text = format(now);
  const openMenu = (event: MouseEvent | KeyboardEvent, keyboard: boolean) => {
    event.preventDefault();
    event.stopPropagation();
    void core.openClockMenu(anchorOf(event.currentTarget), keyboard);
  };
  return (
    <button
      type="button"
      {...slot}
      className="tile tile-clock"
      data-seconds={clock.seconds ? "" : undefined}
      aria-label={`${text.time}, ${text.day}`}
      onClick={(event) => {
        openPanel(core, "clock", event);
      }}
      onContextMenu={(event) => {
        openMenu(event, false);
      }}
      onKeyDown={(event) => {
        if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) openMenu(event, true);
      }}
    >
      <time className="clock-time" dateTime={now.toISOString()}>
        {text.head}
        {text.seconds && <span className="clock-seconds">{text.seconds}</span>}
        {text.tail}
      </time>
      <span className="clock-day">{text.day}</span>
    </button>
  );
}

interface TrayProps {
  core: TrayCore;
}

const NO_ORDER: readonly TrayTile[] = ["battery", "wifi", "sound", "clock"];

/**
 * The tray tiles at the dock's end (Figma "Dock system tiles" 425:22901):
 * battery, Wi-Fi and sound, each only when the PC has one, and the clock,
 * which never drops, in the order the user dragged them (Windows' order
 * to start). In the same Clear glass as the dock. When the apps need the
 * room, the dock sets `data-layout="icon"` on this group and battery,
 * Wi-Fi and sound collapse to their glyphs (Figma 392:21287).
 */
export function Tray({ core }: TrayProps) {
  const tray = useTray(core);
  const panel = useCoreValue(core.getPanel, core.onPanel);
  const group = useRef<HTMLDivElement>(null);
  const has = (tile: TrayTile) => tile === "clock" || (tray !== null && tray[tile] !== null);
  const order = useTileOrder(
    group,
    tray?.order ?? NO_ORDER,
    has,
    (next) => void core.setTrayOrder(next),
    () => void core.hideTooltip(),
  );
  if (!tray) return null;
  const open = (key: TrayTile) => panel?.tile === key;
  const tile = (key: TrayTile) => {
    const slot = order.slot(key);
    switch (key) {
      case "battery":
        return tray.battery && <BatteryTile key={key} battery={tray.battery} core={core} slot={slot} open={open(key)} />;
      case "wifi":
        return tray.wifi && <WifiTile key={key} wifi={tray.wifi} core={core} slot={slot} open={open(key)} />;
      case "sound":
        return tray.sound && <SoundTile key={key} sound={tray.sound} core={core} slot={slot} open={open(key)} />;
      case "clock":
        return <ClockTile key={key} clock={tray.clock} core={core} slot={slot} />;
    }
  };
  return (
    <div
      ref={group}
      className="tray"
      role="group"
      aria-label="System"
      data-dragging={order.dragging ? "" : undefined}
      {...order.handlers}
    >
      {order.shown.map(tile)}
      <span className="tray-status" role="status" aria-live="polite">
        {order.announcement}
      </span>
    </div>
  );
}
