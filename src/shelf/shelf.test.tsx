import { createEvent, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { ShelfFace, ShelfTile } from "./FileShelf";
import { ShelfFlyout } from "./ShelfFlyout";
import type { ShelfActions, ShelfView } from "./types";

const FULL: ShelfView = {
  items: [
    { path: "C:\\Downloads\\Pitch deck v3.pdf", name: "Pitch deck v3.pdf", size: "4.8 MB", detail: "PDF, 4.8 MB, Downloads", glyph: "text", missing: false },
    { path: "C:\\Desktop\\hero-shot.png", name: "hero-shot.png", size: "1.2 MB", detail: "PNG, 1.2 MB, Desktop", glyph: "image", missing: false, thumb: "data:image/png;base64,AA==" },
    { path: "C:\\Documents\\Lease draft.pdf", name: "Lease draft.pdf", size: "312 KB", detail: "PDF, 312 KB, Documents", glyph: "text", missing: false },
    { path: "C:\\Downloads\\Q4 invoices.zip", name: "Q4 invoices.zip", size: "", detail: "Moved or deleted", glyph: "missing", missing: true },
    { path: "C:\\Downloads\\fifth.txt", name: "fifth.txt", size: "1.0 KB", detail: "TXT, 1.0 KB, Downloads", glyph: "text", missing: false },
  ],
  count: "5 files",
  total: "6.3 MB in 4 files",
  summary: "4 files here, 1 missing",
};
const NONE: ShelfView = { items: [], count: "No files", total: "", summary: "" };

function actions() {
  return { remove: vi.fn(), clearAll: vi.fn(), dragOut: vi.fn(), open: vi.fn() } satisfies ShelfActions;
}

describe("the File shelf widget", () => {
  it("S shows the count and a stack of the newest three", () => {
    render(<ShelfFace size="S" view={FULL} actions={actions()} />);
    const face = within(screen.getByRole("group", { name: "File shelf, 5 files" }));
    expect(face.getByText("5")).toBeTruthy();
    expect(face.getByText("files")).toBeTruthy();
    const cards = document.querySelectorAll(".shelf-card");
    expect(cards).toHaveLength(3);
    // The newest is in front (drawn last); the one with a thumbnail shows it.
    expect(cards[2]?.querySelector("[data-icon='file-text']")).toBeTruthy();
    expect(cards[1]?.querySelector("img")?.getAttribute("src")).toBe("data:image/png;base64,AA==");
  });

  it("S says one file as one file", () => {
    render(<ShelfFace size="S" view={{ ...FULL, items: FULL.items.slice(0, 1), count: "1 file" }} actions={actions()} />);
    expect(screen.getByText("file")).toBeTruthy();
    expect(document.querySelectorAll(".shelf-card[data-empty='true']")).toHaveLength(2);
  });

  it("M shows the first four with their size, and how many there are", () => {
    render(<ShelfFace size="M" view={FULL} actions={actions()} />);
    expect(screen.getByText("5 files")).toBeTruthy();
    expect(screen.getByText("Pitch deck v3.pdf")).toBeTruthy();
    expect(screen.getByText("4.8 MB")).toBeTruthy();
    expect(screen.getByText("Moved or deleted")).toBeTruthy();
    expect(screen.queryByText("fifth.txt")).toBeNull();
  });

  it("L lists size and where each came from, with Clear all", () => {
    const told = actions();
    render(<ShelfFace size="L" view={FULL} actions={told} />);
    expect(screen.getByText("PDF, 4.8 MB, Downloads")).toBeTruthy();
    expect(screen.getByText("Drop more files here")).toBeTruthy();
    expect(screen.getByText("6.3 MB in 4 files")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Clear all" }));
    expect(told.clearAll).toHaveBeenCalledTimes(1);
  });

  it("empty, it says where to drop and has nothing to clear", () => {
    const { rerender } = render(<ShelfFace size="M" view={NONE} actions={actions()} />);
    expect(screen.getByText("Drop files here")).toBeTruthy();
    rerender(<ShelfFace size="L" view={NONE} actions={actions()} />);
    expect(screen.getByText("Drop files here")).toBeTruthy();
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Clear all" }).disabled).toBe(true);
  });

  it("dragging a row hands the file to the core, and the page's own drag never starts", () => {
    const told = actions();
    render(<ShelfFace size="L" view={FULL} actions={told} />);
    const row = screen.getByTitle("hero-shot.png");
    expect(row.getAttribute("draggable")).toBe("true");
    const drag = createEvent.dragStart(row);
    fireEvent(row, drag);
    expect(drag.defaultPrevented).toBe(true);
    expect(told.dragOut).toHaveBeenCalledWith("C:\\Desktop\\hero-shot.png");
  });

  it("a missing file can't be dragged, and nothing can where the core can't carry it", () => {
    const told = actions();
    const { rerender } = render(<ShelfFace size="M" view={FULL} actions={told} />);
    expect(screen.getByTitle("Q4 invoices.zip").getAttribute("draggable")).toBe("false");
    rerender(<ShelfFace size="M" view={FULL} actions={{ ...told, dragOut: undefined }} />);
    expect(screen.getByTitle("hero-shot.png").getAttribute("draggable")).toBe("false");
  });

  it("the dock tile shows three stacked thumbnails and the count", () => {
    render(<ShelfTile view={FULL} />);
    expect(screen.getByText("5")).toBeTruthy();
    expect(screen.getByText("files")).toBeTruthy();
    expect(document.querySelectorAll(".shelf-stack-dock .shelf-thumb")).toHaveLength(3);
  });
});

describe("the File shelf flyout", () => {
  it("lists every file, and says what is missing", () => {
    render(<ShelfFlyout view={FULL} actions={actions()} />);
    const flyout = within(screen.getByRole("dialog", { name: "File shelf" }));
    expect(flyout.getAllByRole("listitem")).toHaveLength(5);
    expect(flyout.getByText("fifth.txt")).toBeTruthy();
    expect(flyout.getByText("4 files here, 1 missing")).toBeTruthy();
    expect(flyout.getByText("Moved or deleted")).toBeTruthy();
  });

  it("each row removes its own link, by the icon or by Remove on a missing one", () => {
    const told = actions();
    render(<ShelfFlyout view={FULL} actions={told} />);
    fireEvent.click(screen.getByRole("button", { name: "Remove hero-shot.png" }));
    expect(told.remove).toHaveBeenLastCalledWith("C:\\Desktop\\hero-shot.png");
    const missing = screen.getByRole("button", { name: "Remove Q4 invoices.zip" });
    expect(missing.textContent).toBe("Remove");
    fireEvent.click(missing);
    expect(told.remove).toHaveBeenLastCalledWith("C:\\Downloads\\Q4 invoices.zip");
    fireEvent.click(screen.getByRole("button", { name: "Clear all" }));
    expect(told.clearAll).toHaveBeenCalledTimes(1);
  });

  it("a row drags out, with a grip to show it; a missing one has neither", () => {
    const told = actions();
    render(<ShelfFlyout view={FULL} actions={told} />);
    const row = screen.getByTitle("Lease draft.pdf");
    expect(row.querySelector("[data-icon='grip-vertical']")).toBeTruthy();
    fireEvent.dragStart(row);
    expect(told.dragOut).toHaveBeenCalledWith("C:\\Documents\\Lease draft.pdf");
    const gone = screen.getByTitle("Q4 invoices.zip");
    expect(gone.getAttribute("draggable")).toBe("false");
    expect(gone.querySelector("[data-icon='grip-vertical']")).toBeNull();
  });

  it("empty, it says how files get here", () => {
    render(<ShelfFlyout view={NONE} actions={actions()} />);
    expect(screen.getByText(/Drop files on the shelf's tile in the dock/)).toBeTruthy();
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Clear all" }).disabled).toBe(true);
  });
});
