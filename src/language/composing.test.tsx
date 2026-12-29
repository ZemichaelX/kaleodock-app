import { createEvent, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { keepComposing } from "./composing";

let stop: (() => void) | undefined;
afterEach(() => {
  stop?.();
});

describe("a word that a Japanese keyboard is still putting together", () => {
  it("keeps Enter, Escape and the arrows to itself", () => {
    stop = keepComposing(window);
    const [onField, onPage] = [vi.fn(), vi.fn()];
    window.addEventListener("keydown", onPage);
    render(<input aria-label="Search" onKeyDown={onField} />);
    const field = screen.getByRole("textbox");
    for (const key of ["Enter", "Escape", "ArrowDown"]) {
      const event = createEvent.keyDown(field, { key, isComposing: true });
      fireEvent(field, event);
      // The keyboard still has the key.
      expect(event.defaultPrevented).toBe(false);
    }
    expect(onField).not.toHaveBeenCalled();
    expect(onPage).not.toHaveBeenCalled();
    fireEvent.keyDown(field, { key: "Enter" });
    expect(onField).toHaveBeenCalledOnce();
    expect(onPage).toHaveBeenCalledOnce();
    window.removeEventListener("keydown", onPage);
  });
});
