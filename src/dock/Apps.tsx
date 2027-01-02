import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { KeyboardEvent, MouseEvent } from "react";
import { flushSync } from "react-dom";
import { Icon } from "../design/Icon";
import type { DockAppInfo, DockCore, DockPlacement } from "../ipc/core";
import { Minus, useEditing } from "./editing";
import { useApps } from "./useApps";
import { INCOMING_SLOT, drawnAt, readSlots, useDrag } from "./useDrag";
import { useIncoming } from "./useIncoming";
import type { Incoming } from "./useIncoming";
import { onSide } from "./glassLayout";
import { fitApps, SMALL_DOCK } from "./fit";
import { keysTo, ringUntilLeft, whenPageLeft } from "./keysTo";
import type { Box } from "./raised";
import { useMagnify } from "./useMagnify";
import { restingSlotPx, slotPx, usePreviewTrigger } from "./usePreviewTrigger";
import type { PreviewTrigger } from "./usePreviewTrigger";
import { useFileHold } from "./useFileHold";
import { useReducedMotion } from "./useReducedMotion";
import "./Apps.css";

/**
 * What a screen reader says for an app: its name, its windows and its
 * state, for example "Telegram, 1 window, wants attention".
 */
export function appLabel(app: DockAppInfo): string {
  const parts = [app.name];
  const open = app.windows.length;
  if (open === 1) parts.push("1 window");
  else if (open > 1) parts.push(`${String(open)} windows`);
  else if (!app.starting) parts.push("not running");
  if (app.active) parts.push("in front");
  if (app.attention) parts.push("wants attention");
  if (app.starting) parts.push("starting");
  return parts.join(", ");
}

/** The longest a new app's icon waits for its slot to be drawn. */
export const ENTER_WAIT_MS = 300;

interface SlotProps {
  app: DockAppInfo;
  icon: string | undefined;
  /** Its slot has just opened; the icon shows once the others have made room. */
  entering: boolean;
  core: DockCore;
  preview: PreviewTrigger;
}

function AppSlot({ app, icon, entering, core, preview }: SlotProps) {
  const editing = useEditing();
  const openMenu = (event: MouseEvent<HTMLButtonElement> | KeyboardEvent<HTMLButtonElement>, keyboard: boolean) => {
    event.preventDefault();
    // The dock's own menu is for the empty glass.
    event.stopPropagation();
    if (editing) return;
    preview.dismiss();
    // Shift+right-click is the window menu; Shift+F10 is only the menu key.
    void core.openAppMenu(app.key, restingSlotPx(event.currentTarget), keyboard, !keyboard && event.shiftKey);
  };
  const click = (event: MouseEvent<HTMLButtonElement>, middle: boolean) => {
    if (editing) return;
    preview.clicked(app, event.currentTarget);
    void core.clickApp(app.key, {
      ctrl: event.ctrlKey,
      shift: event.shiftKey,
      middle,
      seenRunning: app.windows.length > 0,
      anchor: slotPx(event.currentTarget),
    });
  };
  const onKeyDown = (event: KeyboardEvent<HTMLButtonElement>) => {
    if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) openMenu(event, true);
  };
  return (
    <li data-slot={app.key} data-entering={entering || undefined}>
      <button
        type="button"
        className="app"
        aria-label={appLabel(app)}
        data-running={app.windows.length > 0 || undefined}
        data-active={app.active || undefined}
        data-attention={app.attention || undefined}
        data-starting={app.starting || undefined}
        onPointerEnter={(event) => {
          if (!editing) preview.enter(app, event.currentTarget);
        }}
        onPointerLeave={(event) => {
          preview.leave(event.currentTarget);
        }}
        onClick={(event) => {
          click(event, false);
        }}
        onAuxClick={(event) => {
          if (event.button !== 1) return;
          event.preventDefault();
          click(event, true);
        }}
        onMouseDown={(event) => {
          // A middle click must not start autoscroll.
          if (event.button === 1) event.preventDefault();
        }}
        onContextMenu={(event) => {
          openMenu(event, false);
        }}
        onKeyDown={onKeyDown}
      >
        <span className="app-art" data-art>
          <span className="app-tile kd-glass kd-glass-drop" />
          <span className="app-well" />
          {icon ? (
            <img className="app-icon" src={icon} alt="" draggable={false} />
          ) : (
            <span className="app-icon app-icon-blank">{app.name.slice(0, 1)}</span>
          )}
        </span>
        <span className="app-dot" />
      </button>
      {editing && app.pinned && (
        <Minus
          name={app.name}
          onPress={() => {
            editing.takeOut({ type: "app", key: app.key });
            editing.say(`${app.name}, taken out of the dock`);
          }}
        />
      )}
    </li>
  );
}

/** An app dragged in from Edit dock's panel, where it would land. */
function IncomingSlot({ app }: { app: Incoming }) {
  return (
    <li data-slot={INCOMING_SLOT} aria-hidden="true">
      <span className="app">
        <span className="app-art" data-art>
          {app.icon ? (
            <img className="app-icon" src={app.icon} alt="" draggable={false} />
          ) : (
            <span className="app-icon app-icon-blank">{app.name.slice(0, 1)}</span>
          )}
        </span>
      </span>
    </li>
  );
}

/** The four squares of the Windows Start mark (Figma "System icon/Start"). */
const START_SQUARES = [
  [2, 2],
  [12.5, 2],
  [2, 12.5],
  [12.5, 12.5],
] as const;

/** The Start button, first in the dock: opens the Start menu; "Start" after a rest. */
function StartSlot({ core, preview }: { core: DockCore; preview: PreviewTrigger }) {
  return (
    <li data-slot="start" inert={useEditing() !== null}>
      <button
        type="button"
        className="app app-start"
        data-opener="start"
        aria-label="Start"
        onPointerEnter={(event) => {
          preview.enterStart(event.currentTarget);
        }}
        onPointerLeave={(event) => {
          preview.leave(event.currentTarget);
        }}
        onClick={() => {
          preview.dismiss();
          void core.openStart();
        }}
      >
        <span className="app-art" data-art>
          <span className="app-well" />
          <svg className="app-icon start-icon" viewBox="0 0 24 24" aria-hidden="true">
            <defs>
              <linearGradient id="start-mark" x1="0" y1="0" x2="1" y2="1">
                <stop offset="0" stopColor="#4DC2FF" />
                <stop offset="0.71429" stopColor="#0066BF" />
              </linearGradient>
            </defs>
            {START_SQUARES.map(([x, y]) => (
              <rect key={`${String(x)}-${String(y)}`} x={x} y={y} width="9.5" height="9.5" rx="1.5" />
            ))}
          </svg>
        </span>
      </button>
    </li>
  );
}

/**
 * The Search button, after Start (Figma 689:64611): Start search opens
 * above the dock lined up with the Start button, or closes if it is open.
 * Kitset search at 20 px in the 44 px slot.
 */
function SearchSlot({ core, preview }: { core: DockCore; preview: PreviewTrigger }) {
  return (
    <li data-slot="search" inert={useEditing() !== null}>
      <button
        type="button"
        className="app app-search"
        aria-label="Search"
        data-opener="search"
        onPointerEnter={(event) => {
          preview.enterSearch(event.currentTarget);
        }}
        onPointerLeave={(event) => {
          preview.leave(event.currentTarget);
        }}
        onClick={(event) => {
          preview.dismiss();
          const start = event.currentTarget.closest("ul")?.querySelector('[data-slot="start"] button');
          void core.openSearch(restingSlotPx(start ?? event.currentTarget), event.detail === 0);
        }}
      >
        <span className="app-art" data-art>
          <span className="app-well" />
          <Icon name="search" className="app-icon search-icon" />
        </span>
      </button>
    </li>
  );
}

/** What a screen reader says for the apps without room in the dock. */
export function moreLabel(apps: readonly DockAppInfo[]): string {
  const parts = ["More apps", String(apps.length)];
  if (apps.some((app) => app.active)) parts.push("one is in front");
  if (apps.some((app) => app.attention)) parts.push("one wants attention");
  return parts.join(", ");
}

/**
 * "More apps", after the last app there is room for: a menu of the rest,
 * beside the dock. It has the dot, the glow and the well of the apps in it.
 */
function MoreSlot({ apps, core, preview }: { apps: readonly DockAppInfo[]; core: DockCore; preview: PreviewTrigger }) {
  const has = (state: (app: DockAppInfo) => boolean) => apps.some(state) || undefined;
  return (
    <li data-slot="more" inert={useEditing() !== null}>
      <button
        type="button"
        className="app app-more"
        aria-label={moreLabel(apps)}
        aria-haspopup="menu"
        data-opener="moreApps"
        data-running={has((app) => app.windows.length > 0)}
        data-active={has((app) => app.active)}
        data-attention={has((app) => app.attention)}
        onPointerEnter={(event) => {
          preview.enterMore(event.currentTarget);
        }}
        onPointerLeave={(event) => {
          preview.leave(event.currentTarget);
        }}
        onClick={(event) => {
          preview.dismiss();
          const keys = apps.map((app) => app.key);
          void core.openMoreApps(keys, restingSlotPx(event.currentTarget), event.detail === 0);
        }}
      >
        <span className="app-art" data-art>
          <span className="app-well" />
          <Icon name="more-horizontal" className="app-icon search-icon" />
        </span>
        <span className="app-dot" />
      </button>
    </li>
  );
}

/** Steps focus between apps with the arrow keys along the dock. */
function moveFocus(event: KeyboardEvent<HTMLUListElement>, vertical: boolean) {
  const back = vertical ? "ArrowUp" : "ArrowLeft";
  const ahead = vertical ? "ArrowDown" : "ArrowRight";
  if (event.key !== back && event.key !== ahead && event.key !== "Home" && event.key !== "End") return;
  const buttons = [...event.currentTarget.querySelectorAll<HTMLButtonElement>("li:not([inert]) > button.app")];
  const at = buttons.findIndex((button) => button === document.activeElement);
  const next =
    event.key === "Home"
      ? 0
      : event.key === "End"
        ? buttons.length - 1
        : Math.min(buttons.length - 1, Math.max(0, at + (event.key === ahead ? 1 : -1)));
  buttons[next]?.focus();
  event.preventDefault();
  event.stopPropagation();
}

/** The tray's tiles, to know the shortest: the sensors' dots are longer than the rest on a side. */
const tilesOf = (tray: HTMLElement | null) => (tray ? [...tray.querySelectorAll(".tile")] : []);

/** What a tray icon takes along the dock with the gap to the next one, in CSS px. */
function iconPitch(icons: readonly HTMLElement[], vertical: boolean): number {
  const arrow = icons[0]?.parentElement?.querySelector(".overflow");
  if (!icons[0] || !arrow) return 0;
  // The arrow before them is as long as an icon.
  const from = arrow.getBoundingClientRect();
  const to = icons[0].getBoundingClientRect();
  return vertical ? to.top - from.top : to.left - from.left;
}

interface AppsProps {
  core: DockCore;
  edge: DockPlacement["edge"];
  /** Told which pinned widgets have no room, whenever that changes. */
  onWidgetsBehind?: (ids: readonly number[]) => void;
  /** Told where the magnified icons are, every frame they move. */
  onRaised?: (boxes: readonly Box[]) => void;
}

/**
 * How long a slot is, whatever moves or magnifies it, with its part of a
 * pixel: at S that is 0.06 px each, so a whole one for 16 apps.
 */
function slotLength(slot: HTMLElement, vertical: boolean): number {
  const { width, height } = getComputedStyle(slot);
  return parseFloat(vertical ? height : width) || (vertical ? slot.offsetHeight : slot.offsetWidth);
}

/**
 * The Start button, then the apps in the order the user left them (pinned
 * and running, as on the taskbar): icons, open-app dots, the app in front.
 * Any app can be dragged to a new place.
 */
export function Apps({ core, edge, onRaised, onWidgetsBehind }: AppsProps) {
  const { apps, icons, move } = useApps(core);
  const list = useRef<HTMLUListElement>(null);
  /** How many apps there is room for; the rest are behind "More apps". */
  const [room, setRoom] = useState(Infinity);
  /** Other programs' tray icons behind the Hidden icons arrow, by id. */
  const [iconsBehind, setIconsBehind] = useState<readonly number[]>([]);
  const vertical = onSide(edge);
  const reduced = useReducedMotion();
  useEffect(() => {
    void core.reportMotion(reduced);
  }, [core, reduced]);
  const raise = useMemo(() => (onRaised ? { edge, report: onRaised } : null), [edge, onRaised]);
  const preview = usePreviewTrigger(core);
  const editing = useEditing();
  // An icon slid under a pointer that stands still: it is on that one now.
  const slidUnder = (x: number, y: number) => {
    if (editing || !preview.slides()) return;
    const found = typeof document.elementFromPoint === "function" ? document.elementFromPoint(x, y) : null;
    const button = found?.closest("button.app");
    const key = button?.closest<HTMLElement>("[data-slot]")?.dataset.slot;
    if (!button || !key) return;
    if (key === "start") preview.enterStart(button);
    else if (key === "search") preview.enterSearch(button);
    else if (key === "more") preview.enterMore(button);
    else {
      const app = apps.find((one) => one.key === key);
      if (app) preview.enter(app, button);
    }
  };
  const magnify = useMagnify(list, vertical, !reduced, raise, slidUnder);
  const { refresh, setDrag, carry, onPointerLeave: settle } = magnify;
  useFileHold(core);
  const drag = useDrag({ core, list, vertical, apps, move, setDrag, carry, onStart: preview.dismiss });

  // While the dock is edited nothing magnifies and nothing opens.
  const { dismiss } = preview;
  useEffect(() => {
    if (!editing) return;
    settle();
    dismiss();
  }, [editing, settle, dismiss]);
  /** Where the slots were drawn before the app that comes in took its place, or another. */
  const moved = useRef<Map<string, number> | null>(null);
  const slots = useCallback(() => {
    const element = list.current;
    if (!element) return [];
    const box = element.getBoundingClientRect();
    const from = vertical ? box.top : box.left;
    return readSlots(element, vertical).map((slot) => ({ ...slot, start: slot.start + from }));
  }, [vertical]);
  const onPlace = useCallback(() => {
    moved.current = list.current && drawnAt(list.current, vertical);
  }, [vertical]);
  const incoming = useIncoming({ editing, type: "app", slots, vertical, list: apps, onPlace });
  useLayoutEffect(() => {
    const element = list.current;
    const before = moved.current;
    moved.current = null;
    if (!element || !before) return;
    const from = new Map<string, number>();
    for (const { key, start } of readSlots(element, vertical)) {
      const drawn = before.get(key);
      if (drawn !== undefined) from.set(key, drawn - start);
    }
    carry(from);
  }, [incoming, carry, vertical]);
  /** The app that comes in has its place instead of its old one, if it stands here already. */
  const others = incoming ? apps.filter((app) => app.key !== incoming.key) : apps;
  const count = others.length + (incoming ? 1 : 0);

  // A new app's slot opens first and its icon shows after, so it never
  // draws over a neighbour while the slots shrink to make room. The first
  // list (start-up) shows at once.
  const known = useRef<Set<string> | null>(null);
  /** An app was coming in from the panel: once it is there it has its place, and no wait. */
  const hadIncoming = useRef(false);
  const [entering, setEntering] = useState<ReadonlySet<string>>(() => new Set());
  useLayoutEffect(() => {
    const keys = new Set(apps.map((app) => app.key));
    const before = known.current;
    known.current = keys;
    const dropped = hadIncoming.current;
    hadIncoming.current = incoming !== null;
    refresh();
    if (!before || before.size === 0 || dropped) return;
    const added = [...keys].filter((key) => !before.has(key));
    if (added.length > 0) setEntering((now) => new Set([...now, ...added]));
  }, [apps, incoming, refresh]);

  // The icons show once the slots have been drawn at their new size, or the
  // glass has changed.
  useEffect(() => {
    const glass = list.current?.parentElement;
    if (entering.size === 0 || !glass) return;
    const show = () => {
      setEntering(new Set());
    };
    let first: string | null = null;
    let frame = 0;
    const observer = new ResizeObserver(([entry]) => {
      const size = entry ? `${String(entry.contentRect.width)}x${String(entry.contentRect.height)}` : "";
      if (first === null) {
        first = size;
        frame = requestAnimationFrame(() => {
          frame = requestAnimationFrame(show);
        });
      } else if (size !== first) {
        cancelAnimationFrame(frame);
        frame = requestAnimationFrame(show);
      }
    });
    observer.observe(glass);
    const late = window.setTimeout(show, ENTER_WAIT_MS);
    return () => {
      observer.disconnect();
      cancelAnimationFrame(frame);
      window.clearTimeout(late);
    };
  }, [entering]);

  // The dock shortcut: focus goes to the app in front, else the first app
  // after Start, so the arrow keys and Enter work at once. The ring shows
  // at once ([data-keys]): browsers only draw focus-visible after a key
  // press in the page, and the shortcut was pressed outside it.
  useEffect(() => {
    let live = true;
    let stop: (() => void) | undefined;
    void core
      .onFocusApps(() => {
        const element = list.current;
        if (!element) return;
        const buttons = element.querySelectorAll<HTMLButtonElement>("button.app");
        const target = element.querySelector<HTMLButtonElement>("button.app[data-active]") ?? buttons[2] ?? buttons[0];
        ringUntilLeft(element);
        target?.focus({ focusVisible: true });
      })
      .then((unlisten) => {
        if (live) stop = unlisten;
        else unlisten();
      });
    return () => {
      live = false;
      stop?.();
    };
  }, [core]);

  // Win+T, Win+B and Win+Alt+N, taken over from the taskbar: the core has
  // brought the dock forward; focus goes where the shortcut says.
  useEffect(() => {
    let live = true;
    let stop: (() => void) | undefined;
    void core
      .onKeysToDock((to) => {
        if (list.current) keysTo(list.current, to, core);
      })
      .then((unlisten) => {
        if (live) stop = unlisten;
        else unlisten();
      });
    return () => {
      live = false;
      stop?.();
    };
  }, [core]);

  const told = useRef("");
  const tellWidgets = useCallback(
    (ids: readonly number[]) => {
      if (told.current === ids.join()) return;
      told.current = ids.join();
      onWidgetsBehind?.(ids);
    },
    [onWidgetsBehind],
  );

  // Many apps on a small screen: first the tray's battery, Wi-Fi and sound
  // go to icon only (Figma 392:21287, "they open up to the full tiles
  // whenever there is room"; on a side edge they always are), then pinned
  // widgets go behind the "+3" tile from the end, then the slots shrink to fit what is left,
  // and where they would be smaller than an S dock's what has no room goes behind "More apps" and
  // the Hidden icons arrow (fit.ts): the arrow, the tray and the clock always
  // stay, with the dots of a sensor in use, the input language and the bell,
  // smaller if they must be.
  useLayoutEffect(() => {
    const element = list.current;
    const glass = element?.parentElement;
    if (!element || !glass) return;
    const along = (box: Element) => {
      const rect = box.getBoundingClientRect();
      return vertical ? rect.height : rect.width;
    };
    const fit = () => {
      element.style.setProperty("--app-fit", "1");
      const room = vertical ? glass.clientHeight : glass.clientWidth;
      const style = getComputedStyle(glass);
      const padding = vertical
        ? parseFloat(style.paddingTop) + parseFloat(style.paddingBottom)
        : parseFloat(style.paddingLeft) + parseFloat(style.paddingRight);
      // Every slot is as long as the first. Worked out for all the apps, so
      // the ones behind "More apps" count too, and a new one whose icon is
      // still to show: the glass is as long as it gets, so what it takes
      // comes from the others at once (KD-087).
      const gap = parseFloat(vertical ? getComputedStyle(element).rowGap : getComputedStyle(element).columnGap) || 0;
      const first = element.querySelector<HTMLElement>("li");
      const slot = first ? slotLength(first, vertical) : 0;
      const slots = 2 + count;
      const need = slots * slot + (slots - 1) * gap;
      let free = room - padding;
      const strip = glass.querySelector<HTMLElement>(":scope > .show-desktop");
      if (strip) {
        const own = getComputedStyle(strip);
        const [before, after] = vertical ? [own.marginTop, own.marginBottom] : [own.marginLeft, own.marginRight];
        // Its margins are in its own zoom, its box in the page's.
        free -= along(strip) + ((parseFloat(before) || 0) + (parseFloat(after) || 0)) * (parseFloat(own.zoom) || 1);
      }
      const tray = glass.querySelector<HTMLElement>(":scope > .tray");
      const widgets = glass.querySelector<HTMLElement>(":scope > .dock-widgets");
      const tiles = widgets ? [...widgets.querySelectorAll<HTMLElement>(":scope > .dock-w:not(.dock-more)")] : [];
      for (const tile of tiles) delete tile.dataset.dropped;
      const more = widgets?.querySelector<HTMLElement>(":scope > .dock-more");
      if (more) more.hidden = true;
      const icons = tray ? [...tray.querySelectorAll<HTMLElement>("[data-icon-id]")] : [];
      for (const icon of icons) delete icon.dataset.dropped;
      let long = 0;
      const widgetsNeed = () => (widgets ? along(widgets) : 0);
      if (tray) {
        delete tray.dataset.layout;
        tray.style.removeProperty("--tray-fit");
        if (!vertical && need + widgetsNeed() + along(tray) > free) tray.dataset.layout = "icon";
        long = along(tray);
        free -= long;
      }
      const widgetsBehind: number[] = [];
      while (tiles.length > 0 && need + widgetsNeed() > free) {
        const last = tiles.pop();
        if (!last) break;
        last.dataset.dropped = "";
        // It takes room too, in the last widget's place.
        if (more) more.hidden = false;
        widgetsBehind.unshift(Number(last.dataset.widgetId));
      }
      tellWidgets(widgetsBehind);
      free -= widgetsNeed();
      const fitted = fitApps({
        free,
        slot,
        gap,
        // Empty only where no style sheet is: the M dock's.
        least: SMALL_DOCK / (parseFloat(getComputedStyle(element).getPropertyValue("--app-k")) || 1),
        apps: count,
        icons: icons.length,
        icon: iconPitch(icons, vertical),
        tray: long,
        tile: Math.min(...tilesOf(tray).map(along)),
      });
      element.style.setProperty("--app-fit", String(fitted.scale));
      const behind = icons.slice(fitted.icons);
      for (const icon of behind) icon.dataset.dropped = "";
      if (tray && fitted.tray < 1) tray.style.setProperty("--tray-fit", String(fitted.tray));
      setRoom(fitted.shown);
      const ids = behind.map((icon) => Number(icon.dataset.iconId));
      setIconsBehind((before) => (before.join() === ids.join() ? before : ids));
    };
    fit();
    // An observer is heard between a frame's layout and its paint. React
    // would draw the apps that now have room a frame after their new size,
    // and the tray would stand off its place for that one (KD-149).
    const fitNow = () => {
      flushSync(fit);
    };
    const observer = new ResizeObserver(fitNow);
    observer.observe(glass);
    // The tray arrives once the core has read it, and changes width with
    // the clock's seconds or a network's name; pinned widgets come and go
    // and change width with a track's name.
    let watched: Element[] = [];
    // A tile that is added while the sizes of a frame are being told (a
    // widget that has just loaded) is only told of in the next one.
    const tiles = new MutationObserver(fitNow);
    // One of the tray icons without room can come, go or move, and the tray
    // stays as long as it was.
    const icons = new MutationObserver(fitNow);
    let mirrors: Element | null = null;
    const watchIcons = () => {
      const now = glass.querySelector(":scope > .tray > .mirrors");
      if (now === mirrors) return;
      mirrors = now;
      icons.disconnect();
      if (now) icons.observe(now, { childList: true });
      fit();
    };
    const watchTray = () => {
      watchIcons();
      const now = [...glass.querySelectorAll(":scope > .tray, :scope > .dock-widgets")];
      if (now.length === watched.length && now.every((element, at) => element === watched[at])) return;
      for (const element of watched) observer.unobserve(element);
      tiles.disconnect();
      for (const element of now) {
        observer.observe(element);
        tiles.observe(element, { childList: true });
      }
      watched = now;
      fit();
    };
    watchTray();
    const children = new MutationObserver(() => {
      flushSync(watchTray);
    });
    children.observe(glass, { childList: true });
    return () => {
      observer.disconnect();
      children.disconnect();
      icons.disconnect();
      tiles.disconnect();
    };
  }, [count, vertical, tellWidgets]);

  const places = room - (incoming ? 1 : 0);
  const shown = others.slice(0, places);
  const hidden = others.slice(places);
  const slotOf = (app: DockAppInfo) => (
    <AppSlot
      key={app.key}
      app={app}
      icon={icons.get(app.key)}
      entering={entering.has(app.key)}
      core={core}
      preview={preview}
    />
  );
  // What is behind the two buttons, for their lists: "More apps" follows
  // the dock while it is open, and Hidden icons shows the tray icons.
  const appsBehind = JSON.stringify(hidden.map((app) => app.key));
  useEffect(() => {
    void core.reportBehind(JSON.parse(appsBehind) as string[], [...iconsBehind]);
  }, [core, appsBehind, iconsBehind]);
  return (
    <>
      <ul
        ref={list}
        className="apps"
        aria-label="Apps"
        onPointerMove={(event) => {
          if (!editing) magnify.onPointerMove(event);
          drag.onPointerMove(event);
        }}
        onPointerUp={drag.onPointerUp}
        onLostPointerCapture={drag.onLostPointerCapture}
        onClickCapture={drag.onClickCapture}
        // A menu takes the pointer until it closes: icons settle first, so
        // none is left magnified next to it.
        onContextMenuCapture={magnify.onPointerLeave}
        onPointerLeave={(event) => {
          drag.onPointerLeave(event);
          magnify.onPointerLeave();
          preview.away();
        }}
        onPointerDown={(event) => {
          delete event.currentTarget.dataset.keys;
          preview.pressed();
          drag.onPointerDown(event);
        }}
        onBlur={(event) => {
          const group = event.currentTarget;
          if (event.relatedTarget === null) {
            whenPageLeft(() => delete group.dataset.keys);
          } else if (!group.contains(event.relatedTarget)) {
            delete group.dataset.keys;
          }
        }}
        onKeyDown={(event) => {
          if (drag.onKeyDown(event)) return;
          if (event.key === "Escape" && !editing) {
            delete event.currentTarget.dataset.keys;
            if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
            void core.returnKeyboard();
            return;
          }
          moveFocus(event, vertical);
        }}
      >
        <StartSlot core={core} preview={preview} />
        <SearchSlot core={core} preview={preview} />
        {shown.slice(0, incoming?.to).map(slotOf)}
        {incoming && <IncomingSlot app={incoming} />}
        {incoming && shown.slice(incoming.to).map(slotOf)}
        {hidden.length > 0 && <MoreSlot apps={hidden} core={core} preview={preview} />}
      </ul>
      <span className="apps-status" role="status" aria-live="polite">
        {drag.announcement}
      </span>
    </>
  );
}
