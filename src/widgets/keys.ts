import { useEffect, useRef } from "react";
import type { KeyboardEvent, RefObject } from "react";
import { tabStays, tabStops, useKeysOnNothing } from "../dock/keysStay";
import { ringUntilLeft } from "../dock/keysTo";
import type { WidgetsCore } from "../ipc/core";

const cards = (desktop: Element) => [...desktop.querySelectorAll<HTMLElement>(":scope > .kd-widget")];

/** Tells whether something in `card` changed since: a form or a question closed, a field was emptied. */
function watched(card: HTMLElement): () => boolean {
  const at = document.activeElement;
  const text = () => (at instanceof HTMLInputElement || at instanceof HTMLTextAreaElement ? at.value : null);
  const before = text();
  let changed = false;
  const observer = new MutationObserver(() => {
    changed = true;
  });
  observer.observe(card, { childList: true, subtree: true, characterData: true });
  return () => {
    changed ||= observer.takeRecords().length > 0 || document.activeElement !== at || text() !== before;
    observer.disconnect();
    return changed;
  };
}

/**
 * The keyboard in a widget (docs/dock-behaviour.md, F6): F6 and Shift+F6 go on along
 * the route, Tab stays in the widget and ends at its last control, the menu
 * key opens the widget's menu, and Esc gives the keyboard back, once the
 * widget itself has no use for it.
 */
export function useKeys(core: Pick<WidgetsCore, "keysOn" | "returnKeyboard" | "openMenu">) {
  const used = useRef<(() => boolean) | null>(null);
  return {
    onKeyDownCapture: (event: KeyboardEvent<HTMLElement>) => {
      if (event.key === "Escape") used.current = watched(event.currentTarget);
    },
    onKeyDown: (id: number, event: KeyboardEvent<HTMLElement>) => {
      const card = event.currentTarget;
      const target = event.target instanceof HTMLElement ? event.target : card;
      if (event.key === "F6") {
        event.preventDefault();
        void core.keysOn({ widget: id }, event.shiftKey);
      } else if (event.key === "Tab") {
        // Back from its first control is the widget itself, which the
        // browser's own Tab passes over.
        if (event.shiftKey && target !== card && target === tabStops(card)[0]) {
          event.preventDefault();
          card.focus();
        } else tabStays(event, card);
      } else if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) {
        // A text field has Windows' own menu.
        if (target.closest("input, textarea")) return;
        event.preventDefault();
        void core.openMenu(id, true);
      } else if (event.key === "Escape") {
        // The page draws what the widget did with it before this.
        queueMicrotask(() => {
          if (!used.current?.()) void core.returnKeyboard();
          // What had the keyboard closed: the widget has it now.
          else if (!card.contains(document.activeElement)) card.focus();
        });
      }
    },
  };
}

/**
 * The core sends the keyboard here with F6: the widget it names takes it,
 * with the ring at once. While it is here it never falls off: when what has
 * it goes (Start turns into Pause, a widget is removed), it moves to what
 * took that place. The page looks out for that only while it has the
 * keyboard. With the last widget gone there is no place left on it: the
 * keyboard goes back to the window that had it before.
 */
export function useKeyboardHere(
  desktop: RefObject<HTMLElement | null>,
  { onKeysToWidget: listen, keysOn, returnKeyboard }: Pick<WidgetsCore, "onKeysToWidget" | "keysOn" | "returnKeyboard">,
  ready: boolean,
) {
  const last = useRef<{ card: HTMLElement; at: number; control: number } | null>(null);

  useEffect(() => {
    const element = desktop.current;
    if (!ready || !element) return undefined;

    const note = (event: FocusEvent) => {
      const target = event.target instanceof HTMLElement ? event.target : null;
      const card = target?.closest<HTMLElement>(".kd-widget");
      if (card && target) last.current = { card, at: cards(element).indexOf(card), control: tabStops(card).indexOf(target) };
    };
    const catchIt = () => {
      const was = last.current;
      const has = document.activeElement;
      if (!was || !document.hasFocus() || (has && has !== document.body && !has.matches(":disabled"))) return;
      const all = cards(element);
      if (all.length === 0) {
        last.current = null;
        void returnKeyboard();
        return;
      }
      if (!all.includes(was.card)) {
        all[Math.min(was.at, all.length - 1)]?.focus();
        return;
      }
      const inside = was.control < 0 ? [] : tabStops(was.card);
      (inside[Math.min(was.control, inside.length - 1)] ?? was.card).focus();
    };
    const observer = new MutationObserver(catchIt);
    const watch = () => {
      observer.observe(element, { childList: true, subtree: true, attributes: true, attributeFilter: ["disabled"] });
    };
    const rest = () => {
      observer.disconnect();
      // The next time it comes, for a field that was clicked say, this
      // place is an old one.
      last.current = null;
    };
    element.addEventListener("focusin", note);
    window.addEventListener("focus", watch);
    window.addEventListener("blur", rest);
    if (document.hasFocus()) watch();
    return () => {
      rest();
      element.removeEventListener("focusin", note);
      window.removeEventListener("focus", watch);
      window.removeEventListener("blur", rest);
    };
  }, [desktop, ready, returnKeyboard]);

  useKeysOnNothing((event) => {
    const first = desktop.current && cards(desktop.current)[0];
    if (event.key === "Escape") void returnKeyboard();
    else if (event.key === "Tab" && first) {
      event.preventDefault();
      first.focus();
    } else if (event.key === "F6") {
      event.preventDefault();
      // With no widget here the route starts again from the dock.
      void keysOn({ widget: Number(first?.dataset.widget ?? 0) }, event.shiftKey);
    }
  });

  useEffect(() => {
    let live = true;
    let stop: (() => void) | undefined;
    void listen((id) => {
      const card = desktop.current?.querySelector<HTMLElement>(`:scope > [data-widget="${String(id)}"]`);
      if (!card) {
        // It went while the keyboard was on its way.
        const other = desktop.current && cards(desktop.current)[0];
        if (other) other.focus();
        else void returnKeyboard();
        return;
      }
      // The key was pressed in another page: see ringUntilLeft.
      ringUntilLeft(card);
      card.focus({ focusVisible: true });
    }).then((unlisten) => {
      if (live) stop = unlisten;
      else unlisten();
    });
    return () => {
      live = false;
      stop?.();
    };
  }, [desktop, listen, returnKeyboard]);
}
