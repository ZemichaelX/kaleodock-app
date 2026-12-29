import { breakable, useFirstThatFits } from "../dock/side";
import { useEffect, useMemo, useRef, useState } from "react";
import type { KeyboardEvent, MouseEvent, PointerEvent, WheelEvent } from "react";
import type { PxRect, TrayCore, TrayTile, TrayView } from "../ipc/core";
import { followLatest } from "../ipc/latest";
import { useCoreValue } from "../ipc/useCoreValue";
import { Icon } from "../design/Icon";
import { Guard, Later } from "../fault/Guard";
import { batteryIcon, networkIcon, soundIcon } from "../design/iconState";
import { useEditing } from "../dock/editing";
import { TOOLTIP_DWELL_MS } from "../dock/usePreviewTrigger";
import { BellIcon, bellLabel } from "../notifications/BellIcon";
import { useBell, type BellCore } from "../notifications/bellCore";
import { PrivacyTile } from "../privacy/PrivacyTile";
import { LanguageTile } from "../language/LanguageTile";
import { clockFormatter, shortTimeFormatter } from "./clock";
import { MirroredIcons } from "./MirroredIcons";
import { WindowsTaskbarTile } from "./WindowsTaskbarTile";
import { useNow } from "./useNow";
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
  useEffect(() => followLatest(core.onTray, core.getTray, setTray, { early: true }), [core]);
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
    case "online":
      return wifi.cellular ? "Cellular, connected" : "Internet, connected";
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
    case "online":
      return "Connected";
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
 * The bell (Figma "Tray notifications" 463:27308), after the clock: a
 * badge with how many Kaleo posted since the list was last open, or the
 * struck bell while Do Not Disturb is on. A click opens the notifications
 * list above it; open, a click closes it. It is not one of the four tiles
 * the user orders: it keeps its place at the tray's end.
 */
function BellTile({
  bell: core,
  open,
  onOpen,
}: {
  bell: BellCore;
  open: boolean;
  onOpen: (anchor: PxRect, keyboard: boolean) => Promise<void>;
}) {
  const bell = useBell(core);
  return (
    <button
      type="button"
      className="tile tile-bell"
      data-panel={panelState(open)}
      data-opener="bell"
      aria-expanded={open}
      aria-label={bellLabel(bell)}
      onClick={(event) => {
        void onOpen(anchorOf(event.currentTarget), event.detail === 0);
      }}
    >
      <BellIcon bell={bell} />
    </button>
  );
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
      data-opener="battery"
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
        {battery.charging && <Icon name="lightning" size={12} className="lens-glyph" />}
        <span>{battery.percent}%</span>
      </span>
      <Icon {...batteryIcon(battery)} className="tile-glyph glyph-battery" />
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
      data-opener="wifi"
      aria-expanded={open}
      aria-label={wifiLabel(wifi)}
      onClick={(event) => {
        openPanel(core, "wifi", event);
      }}
    >
      <Icon name={networkIcon(wifi)} className="tile-glyph" />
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

  const name = sound.headphones ? "Headphones" : "Speakers";
  return (
    <div
      {...slot}
      className="tile tile-sound"
      data-muted={sound.muted ? "" : undefined}
      data-panel={panelState(open)}
      data-opener="sound"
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
        <Icon name={soundIcon(sound)} className="tile-glyph" />
      </button>
      {/* Down to its sign, without the slider, this stands in the mute's
          place (Tray.css): a click opens the panel, as on the tiles beside
          it, and the middle button mutes. */}
      <button
        type="button"
        className="sound-open"
        aria-expanded={open}
        aria-label={`${name}, ${String(volume)}%${sound.muted ? ", muted" : ""}`}
        onClick={(event) => {
          openPanel(core, "sound", event);
        }}
        onAuxClick={(event) => {
          if (event.button !== 1) return;
          event.preventDefault();
          void core.setMuted(!sound.muted);
        }}
        onMouseDown={(event) => {
          // A middle click must not start autoscroll.
          if (event.button === 1) event.preventDefault();
        }}
      >
        <Icon name={soundIcon(sound)} className="tile-glyph" />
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

/**
 * What the clock tile adds beside the date (Figma 425:22900, Status): the
 * next event when one starts within 15 minutes, else the Do Not Disturb
 * moon, else a dot for notifications waiting. One at a time, in that order.
 */
export type ClockStatus =
  | { kind: "none" }
  | { kind: "quiet" }
  | { kind: "notifications" }
  | { kind: "nextEvent"; at: Date };

/** The Do Not Disturb moon (Figma 977:59624), in ink/secondary. */
function Moon() {
  return (
    <svg className="clock-moon" width="7.34" height="8.01" viewBox="0 0 7.34473 8.01465" aria-hidden="true">
      <path d="M3.72949 0C3.29961 0.63908 3.0498 1.40919 3.0498 2.2373C3.04991 4.45316 4.84568 6.24984 7.06152 6.25C7.15669 6.25 7.25121 6.24382 7.34473 6.2373C6.62442 7.30926 5.40124 8.01458 4.0127 8.01465C1.79676 8.01465 0.00017162 6.21883 0 4.00293C0 1.88203 1.64551 0.145211 3.72949 0Z" />
    </svg>
  );
}

/** How Narrator reads the status after the time and day. */
function statusLabel(status: ClockStatus, eventTime: string | null): string {
  switch (status.kind) {
    case "none":
      return "";
    case "quiet":
      return ", Do not disturb is on";
    case "notifications":
      return ", new notifications";
    case "nextEvent":
      return `, next event at ${eventTime ?? ""}`;
  }
}

/** The date on a side dock's clock, as long as its language has room for. */
function ShortDate({ forms }: { forms: readonly string[] }) {
  const ref = useFirstThatFits(forms);
  return (
    <span className="clock-short" ref={ref}>
      {forms[0]}
    </span>
  );
}

/**
 * The clock tile (Figma "Dock tile/Clock" A3b, 425:22900): the time in
 * Display/S, a hairline, then the day over the date in Text/Caps. Bare at
 * rest, the well on hover, raised with the accent ring while its flyout is
 * open. Its status sits by the date (ClockStatus). On a side edge (475:28721)
 * it is a glass tile, 44 by 52: the time over "Sat 5", the status under them.
 */
export function ClockTile({
  clock,
  status,
  core,
  slot,
  open,
  side = false,
}: {
  clock: TrayView["clock"];
  status: ClockStatus;
  core: TrayCore;
  slot: SlotProps;
  open: boolean;
  /** The dock stands on the left or right edge. */
  side?: boolean;
}) {
  const format = useMemo(() => clockFormatter(clock), [clock]);
  const eventFormat = useMemo(() => shortTimeFormatter(clock), [clock]);
  const now = useNow(clock.seconds);
  const text = format(now);
  const eventTime = status.kind === "nextEvent" ? eventFormat(status.at) : null;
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
      data-status={status.kind}
      data-panel={panelState(open)}
      data-opener="clock"
      aria-expanded={open}
      aria-label={`${text.time}, ${text.day}${statusLabel(status, eventTime)}`}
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
        {side ? breakable(text.head) : text.head}
        {text.seconds && (
          <span className="clock-seconds">
            {text.seconds}
            {side && text.tail}
          </span>
        )}
        {!side && text.tail}
      </time>
      {side ? (
        <span className="clock-side" aria-hidden="true">
          <ShortDate forms={text.short} />
          {status.kind === "quiet" && <Moon />}
          {status.kind === "notifications" && <span className="clock-dot" />}
          {eventTime !== null && (
            <span className="clock-event">
              <span className="clock-dot" />
              {breakable(eventTime)}
            </span>
          )}
        </span>
      ) : (
        <>
          <span className="clock-divider" aria-hidden="true" />
          <span className="clock-date" aria-hidden="true">
            {eventTime === null ? (
              <>
                <span className="clock-day">
                  {text.weekday}
                  {status.kind === "notifications" && <span className="clock-dot" />}
                </span>
                <span className="clock-line">
                  {text.date}
                  {status.kind === "quiet" && <Moon />}
                </span>
              </>
            ) : (
              <>
                <span className="clock-day">{`${text.weekday} ${text.date}`}</span>
                <span className="clock-line clock-event">
                  <span className="clock-dot" />
                  {eventTime}
                </span>
              </>
            )}
          </span>
        </>
      )}
    </button>
  );
}

interface TrayProps {
  core: TrayCore;
  /** The dock stands on the left or right edge. */
  side?: boolean;
}

const NO_ORDER: readonly TrayTile[] = ["battery", "wifi", "sound", "clock"];
const NO_STATUS: ClockStatus = { kind: "none" };
const QUIET: ClockStatus = { kind: "quiet" };

/**
 * What the clock shows beside the date. Only Do Not Disturb has a source in
 * this build; the next event (iCal) and new notifications come with their
 * widgets and the bell.
 */
export function clockStatus(tray: TrayView): ClockStatus {
  return tray.quiet.on ? QUIET : NO_STATUS;
}

/**
 * The tray tiles at the dock's end (Figma "Dock system tiles" 425:22901):
 * battery, Wi-Fi and sound, each only when the PC has one, and the clock,
 * which never drops, in the order the user dragged them (Windows' order
 * to start). In the same Clear glass as the dock. When the apps need the
 * room, the dock sets `data-layout="icon"` on this group and battery,
 * Wi-Fi and sound collapse to their glyphs (Figma 392:21287); the sound's
 * then opens its panel, as the others do.
 */
/**
 * Whether the "Windows taskbar" tile stands in for other apps' icons: the
 * core found no tray it can mirror on this Windows. It gives up only
 * after half a minute of tries, and finds one again when Explorer
 * restarts, so the question is asked again whenever the icons are told.
 */
function useWindowsTray(core: TrayCore): boolean {
  const [needed, setNeeded] = useState(false);
  useEffect(() => {
    let live = true;
    const ask = () =>
      void core.windowsTray?.needed().then((answer) => {
        if (live) setNeeded(answer);
      });
    ask();
    const heard = core.windowsTray ? core.onTrayIcons(ask) : null;
    return () => {
      live = false;
      void heard?.then((stop) => {
        stop();
      });
    };
  }, [core]);
  return needed;
}

export function Tray({ core, side = false }: TrayProps) {
  const editing = useEditing() !== null;
  const tray = useTray(core);
  const panel = useCoreValue(core.getPanel, core.onPanel);
  const windowsTray = useWindowsTray(core);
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
  // Open from the click until its panel starts to fade out.
  const open = (key: TrayTile) => panel?.tile === key && panel.stage !== "leave";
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
        return (
          <ClockTile key={key} clock={tray.clock} status={clockStatus(tray)} core={core} slot={slot} open={open(key)} side={side} />
        );
    }
  };
  return (
    <div
      ref={group}
      className="tray"
      inert={editing}
      role="group"
      aria-label="System"
      data-dragging={order.dragging ? "" : undefined}
      {...order.handlers}
    >
      {/* Figma "Dock - taskbar parts" 461:27193: the dots for a sensor in
          use come first, the input language after other apps' icons. Like
          the bell, neither is one of the tiles the user orders. */}
      {core.privacy ? <PrivacyTile core={core.privacy} hideTooltip={core.hideTooltip} /> : null}
      {windowsTray && core.windowsTray ? (
        <WindowsTaskbarTile core={core.windowsTray} />
      ) : (
        <MirroredIcons core={core} hiddenOpen={panel?.kind === "hidden" && panel.stage !== "leave"} />
      )}
      {core.language && core.openLanguage ? (
        <LanguageTile
          core={core.language}
          open={panel?.kind === "language" && panel.stage !== "leave"}
          onOpen={core.openLanguage}
        />
      ) : null}
      {order.shown.map((key) => (
        <Guard key={key} what={`tray ${key}`} again={tray} instead={(retry, times) => <Later retry={retry} times={times} />}>
          {tile(key)}
        </Guard>
      ))}
      {core.bell && core.openBell ? (
        <BellTile
          bell={core.bell}
          open={panel?.kind === "notifications" && panel.stage !== "leave"}
          onOpen={core.openBell}
        />
      ) : null}
      <span className="tray-status" role="status" aria-live="polite">
        {order.announcement}
      </span>
    </div>
  );
}
