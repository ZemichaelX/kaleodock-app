// For the Island's tests: a stand-in for the core's sensor, which takes
// the pointer on the surface and tells the page what it did there.

import { act } from "@testing-library/react";
import { vi } from "vitest";
import type { IslandControls, IslandInput } from "./Island";

export function sensor() {
  let tell: ((input: IslandInput) => void) | null = null;
  const onInput = vi.fn<IslandControls["onInput"]>((listener) => {
    tell = listener;
    return Promise.resolve(() => {
      tell = null;
    });
  });
  const say = (kind: IslandInput["kind"], rest: Partial<IslandInput> = {}) => {
    act(() => {
      tell?.({ kind, x: 0, y: 0, button: "left", delta: 0, horizontal: false, touch: false, ...rest });
    });
  };
  const click = (x: number, y: number, rest: Partial<IslandInput> = {}) => {
    say("press", { x, y, ...rest });
    say("release", { x, y, ...rest });
  };
  return {
    onInput,
    say,
    /** A mouse moves on the surface, at (`x`, `y`) of the window. */
    move: (x: number, y: number) => {
      say("move", { x, y });
    },
    /** The mouse leaves the surface. */
    leave: () => {
      say("leave");
    },
    /** A mouse's left button, down and up at (`x`, `y`). */
    click,
    /** A finger's tap at (`x`, `y`): Windows moves the pointer there, then presses and lets go. */
    tap: (x: number, y: number) => {
      say("move", { x, y, touch: true });
      click(x, y, { touch: true });
    },
    /** The wheel, `delta` away from the user (120 a notch). */
    wheel: (delta: number) => {
      say("wheel", { delta });
    },
  };
}

/** Says what `document.elementFromPoint` finds (jsdom lays nothing out); undone by `restore`. */
export function at(find: (x: number, y: number) => Element | null) {
  const spy = vi.fn(find);
  Object.defineProperty(document, "elementFromPoint", { value: spy, configurable: true });
  return {
    spy,
    restore: () => {
      Reflect.deleteProperty(document, "elementFromPoint");
    },
  };
}

/**
 * Runs the Island's animation frames by hand, 16 ms apart (the tests'
 * `requestAnimationFrame` is a spy that runs nothing). Call it before the
 * Island renders; the function it gives runs up to `count` frames.
 */
export function frames() {
  const queue: FrameRequestCallback[] = [];
  vi.spyOn(window, "requestAnimationFrame").mockImplementation((frame) => queue.push(frame));
  let time = 0;
  return (count = 600) => {
    time = Math.max(time, performance.now());
    for (let each = 0; each < count; each += 1) {
      const frame = queue.shift();
      if (!frame) return;
      time += 16;
      act(() => {
        frame(time);
      });
    }
  };
}
