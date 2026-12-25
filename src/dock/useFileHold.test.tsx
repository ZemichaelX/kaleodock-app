import { render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { iconAt, useFileHold } from "./useFileHold";

type At = { x: number; y: number; visit: number } | null;
type Over = (at: At) => void;

function fakeCore() {
  let hear: Over | undefined;
  const stop = vi.fn();
  const core = {
    onFileOver: vi.fn((listener: Over) => {
      hear = listener;
      return Promise.resolve(stop);
    }),
    fileOnIcon: vi.fn<(key: string | null, anchor: unknown, visit: number) => Promise<void>>(() => Promise.resolve()),
  };
  return {
    core,
    stop,
    // The file's first visit to the dock, unless a test says another.
    over: (at: { x: number; y: number; visit?: number } | null) => {
      hear?.(at ? { visit: 1, ...at } : null);
    },
  };
}

function Dock({ core }: { core: ReturnType<typeof fakeCore>["core"] }) {
  useFileHold(core);
  return (
    <ul>
      <li data-slot="start">
        <button type="button" className="app app-start">
          Start
        </button>
      </li>
      <li data-slot="path:notepad">
        <button type="button" className="app" data-running>
          Notepad
        </button>
      </li>
      <li data-slot="path:paint">
        <button type="button" className="app">
          Paint
        </button>
      </li>
      <li data-slot="more">
        <button type="button" className="app app-more">
          More apps
        </button>
      </li>
    </ul>
  );
}

/** jsdom lays nothing out: the point's x picks the element, by its place in the list. */
function pointAt(x: number): Element | null {
  const buttons = [...document.querySelectorAll("li > button")];
  return buttons[Math.floor(x / 100)] ?? null;
}

describe("a file dragged over the dock", () => {
  beforeEach(() => {
    // jsdom has no elementFromPoint.
    Object.defineProperty(document, "elementFromPoint", {
      configurable: true,
      value: (x: number) => pointAt(x),
    });
  });
  afterEach(() => {
    Reflect.deleteProperty(document, "elementFromPoint");
  });

  it("finds the app whose icon is at a point, and no app on Start or More apps", () => {
    const { core } = fakeCore();
    render(<Dock core={core} />);
    expect(iconAt(150, 10)?.key).toBe("path:notepad");
    expect(iconAt(250, 10)?.key).toBe("path:paint");
    // Start and "More apps" are drawn as an app's button, but are no app.
    expect(iconAt(50, 10)).toBeNull();
    expect(iconAt(350, 10)).toBeNull();
    expect(iconAt(950, 10)).toBeNull();
  });

  it("tells the core which icon the file is on, once per change", () => {
    const { core, over } = fakeCore();
    render(<Dock core={core} />);
    over({ x: 150, y: 10 });
    expect(core.fileOnIcon).toHaveBeenCalledTimes(1);
    expect(core.fileOnIcon).toHaveBeenLastCalledWith("path:notepad", expect.objectContaining({ x: 0, y: 0 }), 1);
    // Moving about on the same icon says nothing new.
    over({ x: 160, y: 12 });
    over({ x: 170, y: 14 });
    expect(core.fileOnIcon).toHaveBeenCalledTimes(1);
    over({ x: 250, y: 10 });
    expect(core.fileOnIcon).toHaveBeenLastCalledWith("path:paint", expect.anything(), 1);
    // Off the icons: on none.
    over({ x: 950, y: 10 });
    expect(core.fileOnIcon).toHaveBeenLastCalledWith(null, null, 1);
    expect(core.fileOnIcon).toHaveBeenCalledTimes(3);
  });

  it("says no icon as the file leaves, and starts fresh on the next visit", () => {
    const { core, over } = fakeCore();
    render(<Dock core={core} />);
    over({ x: 150, y: 10 });
    // Left or dropped: on no icon now, said about the visit that ended.
    over(null);
    expect(core.fileOnIcon).toHaveBeenCalledTimes(2);
    expect(core.fileOnIcon).toHaveBeenLastCalledWith(null, null, 1);
    // The next visit onto the same icon is told again, as its own.
    over({ x: 150, y: 10, visit: 2 });
    expect(core.fileOnIcon).toHaveBeenCalledTimes(3);
    expect(core.fileOnIcon).toHaveBeenLastCalledWith("path:notepad", expect.anything(), 2);
  });

  it("says nothing as a file leaves that was on no icon", () => {
    const { core, over } = fakeCore();
    render(<Dock core={core} />);
    over({ x: 950, y: 10 });
    over(null);
    expect(core.fileOnIcon).not.toHaveBeenCalled();
  });

  it("names the visit with every word, so a late one is known for what it is (KD-313)", () => {
    // The file crosses an icon, leaves the dock and is back over plain
    // glass within milliseconds.
    const { core, over } = fakeCore();
    render(<Dock core={core} />);
    over({ x: 150, y: 10, visit: 7 });
    over(null);
    over({ x: 950, y: 10, visit: 8 });
    expect(core.fileOnIcon.mock.calls).toEqual([
      ["path:notepad", expect.anything(), 7],
      [null, null, 7],
    ]);
    // Onto an icon in the new visit: said as the new visit's.
    over({ x: 250, y: 10, visit: 8 });
    expect(core.fileOnIcon).toHaveBeenLastCalledWith("path:paint", expect.anything(), 8);
  });

  it("tells an icon again when the file is back on it in a new visit without a leave in between", () => {
    // The leave can be lost or come late; the visit's number alone says so.
    const { core, over } = fakeCore();
    render(<Dock core={core} />);
    over({ x: 150, y: 10, visit: 3 });
    over({ x: 150, y: 10, visit: 4 });
    expect(core.fileOnIcon).toHaveBeenCalledTimes(2);
    expect(core.fileOnIcon).toHaveBeenLastCalledWith("path:notepad", expect.anything(), 4);
  });

  it("changes nothing on the icons while a file passes over them", () => {
    const { core, over } = fakeCore();
    const { container } = render(<Dock core={core} />);
    const before = container.innerHTML;
    over({ x: 150, y: 10 });
    over({ x: 250, y: 10 });
    over(null);
    expect(container.innerHTML).toBe(before);
  });

  it("stops listening when the dock goes", async () => {
    const { core, stop } = fakeCore();
    const { unmount } = render(<Dock core={core} />);
    await Promise.resolve();
    unmount();
    expect(stop).toHaveBeenCalledTimes(1);
  });
});
