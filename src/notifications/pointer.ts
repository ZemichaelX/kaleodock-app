// For a window that never takes the pointer (docs/island-hover.md): the
// core's sensor takes it on the parts the page gives, and tells the page
// what the pointer did there. The page gets no pointer events of its own,
// so this marks the button under the pointer and the one held down (the
// styles use the marks, not :hover and :active) and clicks a button on a
// press and a release that both land on it.

import { useEffect, useRef, useState } from "react";
import type { IslandInput } from "../island/Island";
import type { Part } from "../island/shape";

export type PointerInput = IslandInput;

/**
 * A rounded box of the window as rectangles for the core. The corners are
 * cut into rows one pixel tall, each as wide as the box is at its
 * narrowest there, so the rectangles are never outside the box.
 */
export function boxParts(box: { x: number; y: number; width: number; height: number }, radius: number): Part[] {
  const round = Math.max(0, Math.min(radius, box.width / 2, box.height / 2));
  const top = Math.ceil(box.y);
  const bottom = Math.floor(box.y + box.height);
  const out: Part[] = [];
  for (let y = top; y < bottom; y += 1) {
    // How deep this row's shallower edge is from the nearer end.
    const depth = Math.min(y - box.y, box.y + box.height - (y + 1));
    const inset = depth >= round ? 0 : round - Math.sqrt(round ** 2 - (round - depth) ** 2);
    const x = Math.ceil(box.x + inset);
    const width = Math.floor(box.x + box.width - inset) - x;
    if (width <= 0) continue;
    const last = out.at(-1);
    // Rows of one width are one rectangle: the straight middle.
    if (last?.x === x && last.width === width && last.y + last.height === y) last.height += 1;
    else out.push({ x, y, width, height: 1 });
  }
  return out;
}

/**
 * Acts on what the core's sensor tells. Returns whether a mouse is on the
 * surface (a finger or a pen does not rest on it).
 */
export function usePointerRelay(
  onInput: ((listener: (input: PointerInput) => void) => Promise<() => void>) | undefined,
): boolean {
  const [on, setOn] = useState(false);
  const marked = useRef<{ hover: Element | null; press: Element | null }>({ hover: null, press: null });
  useEffect(() => {
    if (!onInput) return undefined;
    const mark = (which: "hover" | "press", next: Element | null) => {
      const was = marked.current[which];
      if (was === next) return;
      was?.removeAttribute(`data-${which}`);
      next?.setAttribute(`data-${which}`, "");
      marked.current[which] = next;
    };
    const buttonAt = (x: number, y: number) => {
      const at = typeof document.elementFromPoint === "function" ? document.elementFromPoint(x, y) : null;
      const button = at?.closest("button") ?? null;
      return button instanceof HTMLButtonElement && !button.disabled ? button : null;
    };
    let pressed: HTMLButtonElement | null = null;
    const hear = (input: PointerInput) => {
      if (input.kind === "leave") {
        setOn(false);
        mark("hover", null);
        mark("press", null);
        pressed = null;
        return;
      }
      if (input.kind === "wheel") return;
      const button = buttonAt(input.x, input.y);
      if (input.kind === "move") {
        if (input.touch) return;
        setOn(true);
        mark("hover", button);
        return;
      }
      if (input.button !== "left") return;
      if (input.kind === "press") {
        pressed = button;
        mark("press", button);
        return;
      }
      const began = pressed;
      pressed = null;
      mark("press", null);
      if (button && began === button) button.click();
    };
    let live = true;
    let stop: (() => void) | null = null;
    void onInput((input) => {
      if (live) hear(input);
    }).then((unlisten) => {
      if (live) stop = unlisten;
      else unlisten();
    });
    return () => {
      live = false;
      stop?.();
    };
  }, [onInput]);
  return on;
}
