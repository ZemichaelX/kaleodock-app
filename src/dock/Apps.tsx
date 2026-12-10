import { useEffect, useLayoutEffect, useRef } from "react";
import type { KeyboardEvent, MouseEvent } from "react";
import type { DockAppInfo, DockCore, DockPlacement } from "../ipc/core";
import { useApps } from "./useApps";
import { useMagnify } from "./useMagnify";
import { slotPx, usePreviewTrigger } from "./usePreviewTrigger";
import type { PreviewTrigger } from "./usePreviewTrigger";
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

interface SlotProps {
  app: DockAppInfo;
  icon: string | undefined;
  core: DockCore;
  preview: PreviewTrigger;
}

function AppSlot({ app, icon, core, preview }: SlotProps) {
  const openMenu = (event: MouseEvent<HTMLButtonElement> | KeyboardEvent<HTMLButtonElement>, keyboard: boolean) => {
    event.preventDefault();
    preview.dismiss();
    // The dock's own menu is for the empty glass.
    event.stopPropagation();
    // Shift+right-click is the window menu; Shift+F10 is only the menu key.
    void core.openAppMenu(app.key, slotPx(event.currentTarget), keyboard, !keyboard && event.shiftKey);
  };
  const click = (event: MouseEvent<HTMLButtonElement>, middle: boolean) => {
    preview.dismiss();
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
    <li data-slot>
      <button
        type="button"
        className="app"
        aria-label={appLabel(app)}
        data-running={app.windows.length > 0 || undefined}
        data-active={app.active || undefined}
        data-attention={app.attention || undefined}
        data-starting={app.starting || undefined}
        onPointerEnter={(event) => {
          preview.enter(app, event.currentTarget);
        }}
        onPointerLeave={preview.leave}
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
          <span className="app-well" />
          {icon ? (
            <img className="app-icon" src={icon} alt="" draggable={false} />
          ) : (
            <span className="app-icon app-icon-blank">{app.name.slice(0, 1)}</span>
          )}
        </span>
        <span className="app-dot" />
      </button>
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

/** The Start button, first in the dock: opens the Start menu. */
function StartSlot({ core, preview }: { core: DockCore; preview: PreviewTrigger }) {
  return (
    <li data-slot>
      <button
        type="button"
        className="app app-start"
        aria-label="Start"
        onPointerEnter={() => {
          preview.leave();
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

/** Steps focus between apps with the arrow keys along the dock. */
function moveFocus(event: KeyboardEvent<HTMLUListElement>, vertical: boolean) {
  const back = vertical ? "ArrowUp" : "ArrowLeft";
  const ahead = vertical ? "ArrowDown" : "ArrowRight";
  if (event.key !== back && event.key !== ahead && event.key !== "Home" && event.key !== "End") return;
  const buttons = [...event.currentTarget.querySelectorAll<HTMLButtonElement>("button.app")];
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

interface AppsProps {
  core: DockCore;
  edge: DockPlacement["edge"];
}

/**
 * The Start button, then pinned apps, then running ones: icons, open-app
 * dots, the app in front.
 */
export function Apps({ core, edge }: AppsProps) {
  const { apps, icons } = useApps(core);
  const list = useRef<HTMLUListElement>(null);
  const vertical = edge === "left" || edge === "right";
  const reduced = useReducedMotion();
  const magnify = useMagnify(list, vertical, !reduced);
  const preview = usePreviewTrigger(core);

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
        const target =
          element.querySelector<HTMLButtonElement>("button.app[data-active]") ?? buttons[1] ?? buttons[0];
        element.dataset.keys = "";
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

  // Many apps on a small screen: slots shrink to fit the glass.
  useLayoutEffect(() => {
    const element = list.current;
    const glass = element?.parentElement;
    if (!element || !glass) return;
    const fit = () => {
      element.style.setProperty("--app-fit", "1");
      const room = vertical ? glass.clientHeight : glass.clientWidth;
      const style = getComputedStyle(glass);
      const padding = vertical
        ? parseFloat(style.paddingTop) + parseFloat(style.paddingBottom)
        : parseFloat(style.paddingLeft) + parseFloat(style.paddingRight);
      const need = vertical ? element.scrollHeight : element.scrollWidth;
      const fitTo = need > 0 ? Math.min(1, (room - padding) / need) : 1;
      element.style.setProperty("--app-fit", String(Math.max(0.5, fitTo)));
    };
    fit();
    const observer = new ResizeObserver(fit);
    observer.observe(glass);
    return () => {
      observer.disconnect();
    };
  }, [apps.length, vertical]);

  return (
    <ul
      ref={list}
      className="apps"
      aria-label="Apps"
      onPointerMove={magnify.onPointerMove}
      // A menu takes the pointer until it closes: icons settle first, so
      // none is left magnified next to it.
      onContextMenuCapture={magnify.onPointerLeave}
      onPointerLeave={() => {
        magnify.onPointerLeave();
        preview.dismiss();
      }}
      onPointerDown={(event) => {
        delete event.currentTarget.dataset.keys;
      }}
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget)) delete event.currentTarget.dataset.keys;
      }}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          delete event.currentTarget.dataset.keys;
          if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
          void core.returnKeyboard();
          return;
        }
        moveFocus(event, vertical);
      }}
    >
      <StartSlot core={core} preview={preview} />
      {apps.map((app) => (
        <AppSlot key={app.key} app={app} icon={icons.get(app.key)} core={core} preview={preview} />
      ))}
    </ul>
  );
}
