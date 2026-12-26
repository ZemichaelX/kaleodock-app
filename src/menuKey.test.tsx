import { cleanup, createEvent, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { onePressOneMenu } from "./menuKey";

/** The menu key as Windows' web view tells a page of it: the press, and as
 * it comes up a right-click, unless the page took the key coming up. */
function comesUp(on: Element) {
  const up = createEvent.keyUp(on, { key: "ContextMenu" });
  fireEvent(on, up);
  if (!up.defaultPrevented) fireEvent.contextMenu(on, { button: -1 });
}
function menuKey(on: Element) {
  fireEvent.keyDown(on, { key: "ContextMenu" });
  comesUp(on);
}

const opened = vi.fn<(how: string) => void>();

/** Opens its menu on the press, as the dock and what is on it do. */
function Tile() {
  return (
    <button
      type="button"
      onKeyDown={(event) => {
        if (event.key !== "ContextMenu") return;
        event.preventDefault();
        opened("key");
      }}
      onContextMenu={() => {
        opened("right-click");
      }}
    >
      Start
    </button>
  );
}

describe("the menu key", () => {
  let stop: () => void;
  beforeEach(() => {
    vi.useFakeTimers();
    stop = onePressOneMenu(window);
  });
  afterEach(() => {
    cleanup();
    stop();
    opened.mockClear();
    vi.useRealTimers();
  });

  it("opens one menu, not a second one as it comes up", () => {
    render(<Tile />);
    menuKey(screen.getByRole("button"));
    menuKey(screen.getByRole("button"));
    expect(opened.mock.calls).toEqual([["key"], ["key"]]);
  });

  it("holds the right-click back even where the key coming up doesn't", () => {
    render(<Tile />);
    const tile = screen.getByRole("button");
    fireEvent.keyDown(tile, { key: "ContextMenu" });
    fireEvent.keyUp(tile, { key: "ContextMenu" });
    fireEvent.contextMenu(tile, { button: -1 });
    expect(opened.mock.calls).toEqual([["key"]]);
  });

  it("leaves the pointer's right-click alone, also right after", () => {
    render(<Tile />);
    const tile = screen.getByRole("button");
    fireEvent.contextMenu(tile);
    menuKey(tile);
    vi.runAllTimers();
    fireEvent.contextMenu(tile);
    expect(opened.mock.calls).toEqual([["right-click"], ["key"], ["right-click"]]);
  });

  // The menu came while the key was still down, and has the keyboard now.
  it("does nothing in a window that didn't hear the press", () => {
    render(<Tile />);
    comesUp(screen.getByRole("button"));
    expect(opened).not.toHaveBeenCalled();
  });

  // A row of "More apps" opens its app's menu on the right-click alone.
  it("still opens the menu of something that left the press alone", () => {
    render(
      <button
        type="button"
        onContextMenu={() => {
          opened("row");
        }}
      >
        Mail
      </button>,
    );
    menuKey(screen.getByRole("button"));
    expect(opened.mock.calls).toEqual([["row"]]);
  });

  it("still opens it where the press was kept from the page and not taken", () => {
    render(
      <button
        type="button"
        onKeyDown={(event) => {
          event.stopPropagation();
        }}
        onContextMenu={() => {
          opened("right-click");
        }}
      >
        Mail
      </button>,
    );
    menuKey(screen.getByRole("button"));
    expect(opened.mock.calls).toEqual([["right-click"]]);
  });
});
