import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { WindowsTaskbarTile } from "./WindowsTaskbarTile";

const NAME = "Other apps' icons: show the Windows taskbar";

function tile() {
  const pointer = vi.fn(() => Promise.resolve());
  const open = vi.fn<(keyboard: boolean) => Promise<void>>(() => Promise.resolve());
  render(<WindowsTaskbarTile core={{ needed: () => Promise.resolve(true), pointer, open }} />);
  return { pointer, open, button: screen.getByRole("button", { name: NAME }) };
}

describe("WindowsTaskbarTile", () => {
  it("holds the Windows taskbar up while the pointer is on it", () => {
    const { pointer, button } = tile();
    fireEvent.pointerEnter(button);
    expect(pointer).toHaveBeenLastCalledWith(true);
    fireEvent.pointerLeave(button);
    expect(pointer).toHaveBeenLastCalledWith(false);
    expect(pointer).toHaveBeenCalledTimes(2);
  });

  it("is a button the keyboard reaches, and Enter opens the taskbar as the keyboard's (KD-177)", () => {
    const { open, button } = tile();
    button.focus();
    expect(document.activeElement).toBe(button);
    // A browser turns Enter or Space on a button into a click that no
    // pointer made: its count is 0.
    fireEvent.click(button, { detail: 0 });
    expect(open).toHaveBeenCalledTimes(1);
    expect(open).toHaveBeenLastCalledWith(true);
  });

  it("a tap or a click opens the taskbar as the pointer's (KD-177)", () => {
    const { open, button } = tile();
    fireEvent.click(button, { detail: 1 });
    expect(open).toHaveBeenCalledTimes(1);
    expect(open).toHaveBeenLastCalledWith(false);
  });
});
