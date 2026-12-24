import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { WindowsTaskbarTile } from "./WindowsTaskbarTile";

describe("WindowsTaskbarTile", () => {
  it("holds the Windows taskbar up while the pointer is on it", () => {
    const pointer = vi.fn(() => Promise.resolve());
    render(<WindowsTaskbarTile core={{ needed: () => Promise.resolve(true), pointer }} />);
    const tile = screen.getByRole("img", { name: "Other apps' icons: point here to show the Windows taskbar" });
    fireEvent.pointerEnter(tile);
    expect(pointer).toHaveBeenLastCalledWith(true);
    fireEvent.pointerLeave(tile);
    expect(pointer).toHaveBeenLastCalledWith(false);
    expect(pointer).toHaveBeenCalledTimes(2);
  });
});
