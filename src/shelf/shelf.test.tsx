import { createEvent, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { readFileSync } from "node:fs";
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

  it("M says a file's drive is away, not that the file is gone", () => {
    const items = FULL.items.map((item) => (item.missing ? { ...item, detail: "Drive not connected" } : item));
    render(<ShelfFace size="M" view={{ ...FULL, items }} actions={actions()} />);
    expect(screen.getByText("Drive not connected")).toBeTruthy();
    expect(screen.queryByText("Moved or deleted")).toBeNull();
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

  it("empty, it says where to drop at every size and has nothing to clear", () => {
    const { rerender, container } = render(<ShelfFace size="S" view={NONE} actions={actions()} />);
    // Not "0 files": a figure nobody can do anything with.
    expect(screen.getByText("Drop files here")).toBeTruthy();
    expect(container.querySelector(".shelf-figure")).toBeNull();
    rerender(<ShelfFace size="M" view={NONE} actions={actions()} />);
    expect(screen.getByText("Drop files here")).toBeTruthy();
    rerender(<ShelfFace size="L" view={NONE} actions={actions()} />);
    expect(screen.getByText("Drop files here")).toBeTruthy();
    // The button comes with the first file, not greyed out before it.
    expect(screen.queryByRole("button", { name: "Clear all" })).toBeNull();
    rerender(<ShelfFace size="L" view={FULL} actions={actions()} />);
    expect(screen.getByRole("button", { name: "Clear all" })).toBeTruthy();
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

  it("keeps its stack as the glyph of a side dock's small tile, narrow enough for it", () => {
    render(<ShelfTile view={FULL} />);
    // What a side dock keeps of a tile says so (src/dock/DockWidgets.css).
    expect(document.querySelector(".shelf-stack-dock")?.getAttribute("data-side")).toBe("glyph");
    // The small tile has 42 px for it.
    const css = readFileSync("src/shelf/shelf.css", "utf8");
    const width = /\.shelf-stack-dock \{[^}]*\bwidth: (\d+)px;/.exec(css)?.[1];
    expect(Number(width)).toBeGreaterThan(0);
    expect(Number(width)).toBeLessThanOrEqual(42);
  });

  it("read and empty, it says what to do in place of a count", () => {
    const { container } = render(<ShelfTile view={NONE} />);
    expect(container.querySelector(".dock-w-figure")).toBeNull();
    expect(container.querySelector(".dock-w-label")?.textContent).toBe("Drop files");
    expect(container.querySelectorAll('.shelf-thumb[data-empty="true"]')).toHaveLength(3);
  });

  it("is the empty stack before the shelf has been read: never blank, and no count it doesn't know", () => {
    const { container } = render(<ShelfTile view={null} />);
    expect(container.querySelectorAll(".shelf-stack-dock .shelf-thumb")).toHaveLength(3);
    expect(container.querySelectorAll('.shelf-thumb[data-empty="true"]')).toHaveLength(3);
    expect(container.querySelector(".dock-w-figure")).toBeNull();
    expect(container.querySelector(".dock-w-label")).toBeNull();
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
    expect(flyout.queryByText("5 files")).toBeNull();
  });

  it("says how many files there are once, in the foot, as L does (KD-243)", () => {
    const view = { ...FULL, items: FULL.items.filter((item) => !item.missing), count: "4 files", summary: "4 files here" };
    render(<ShelfFlyout view={view} actions={actions()} />);
    expect(screen.getByText(view.total)).toBeTruthy();
    expect(screen.queryByText("4 files")).toBeNull();
    expect(screen.queryByText("4 files here")).toBeNull();
  });

  it("each file starts where the head does: nothing stands before its picture (KD-243)", () => {
    render(<ShelfFlyout view={FULL} actions={actions()} />);
    const row = screen.getByTitle("Lease draft.pdf");
    expect(row.firstElementChild?.className).toContain("shelf-thumb");
    const css = readFileSync("src/shelf/shelf.css", "utf8");
    expect(css).toContain("margin: 0 -4px;");
  });

  it("Clear all is one button here and in Notifications (KD-243)", () => {
    expect(readFileSync("src/notifications/button.css", "utf8")).toContain(".note-clear,\n.shelf-button {");
    expect(readFileSync("src/shelf/shelf.css", "utf8")).not.toContain(".shelf-button {");
    expect(readFileSync("src/notifications/notifications.css", "utf8")).not.toContain(".note-clear {");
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

  describe("the keyboard (KD-086, as in the bell's list)", () => {
    const without = (...names: string[]): ShelfView => ({
      ...FULL,
      items: FULL.items.filter((item) => !names.includes(item.name)),
    });

    it("opened from the keyboard, the first row's remove takes the focus", () => {
      render(<ShelfFlyout view={FULL} actions={actions()} takeFocus />);
      expect(document.activeElement).toBe(screen.getByRole("button", { name: "Remove Pitch deck v3.pdf" }));
    });

    it("opened from the keyboard with nothing parked, the flyout itself takes it, not the page", () => {
      render(<ShelfFlyout view={NONE} actions={actions()} takeFocus />);
      expect(document.activeElement).toBe(screen.getByRole("dialog", { name: "File shelf" }));
    });

    it("opened with the mouse, nothing takes the focus", () => {
      const { container } = render(<ShelfFlyout view={FULL} actions={actions()} />);
      expect(container.contains(document.activeElement)).toBe(false);
    });

    it("after a file is removed, the next row's remove has the focus", () => {
      const told = actions();
      const { rerender } = render(<ShelfFlyout view={FULL} actions={told} />);
      const remove = screen.getByRole("button", { name: "Remove hero-shot.png" });
      remove.focus();
      fireEvent.click(remove);
      expect(told.remove).toHaveBeenCalledWith("C:\\Desktop\\hero-shot.png");
      // The core has not answered yet: the row is still there and keeps it.
      rerender(<ShelfFlyout view={FULL} actions={told} />);
      expect(document.activeElement).toBe(remove);
      rerender(<ShelfFlyout view={without("hero-shot.png")} actions={told} />);
      expect(document.activeElement).toBe(screen.getByRole("button", { name: "Remove Lease draft.pdf" }));
    });

    it("after the last row is removed, the one before it has the focus", () => {
      const told = actions();
      const { rerender } = render(<ShelfFlyout view={FULL} actions={told} />);
      const remove = screen.getByRole("button", { name: "Remove fifth.txt" });
      remove.focus();
      fireEvent.click(remove);
      rerender(<ShelfFlyout view={without("fifth.txt")} actions={told} />);
      expect(document.activeElement).toBe(screen.getByRole("button", { name: "Remove Q4 invoices.zip" }));
    });

    it("after the only file is removed, or Clear all, the flyout holds the focus, never the page", () => {
      const told = actions();
      const one: ShelfView = { ...FULL, items: FULL.items.slice(0, 1) };
      const { rerender } = render(<ShelfFlyout view={one} actions={told} />);
      const remove = screen.getByRole("button", { name: "Remove Pitch deck v3.pdf" });
      remove.focus();
      fireEvent.click(remove);
      rerender(<ShelfFlyout view={NONE} actions={told} />);
      expect(document.activeElement).toBe(screen.getByRole("dialog", { name: "File shelf" }));
      rerender(<ShelfFlyout view={FULL} actions={told} />);
      const clear = screen.getByRole("button", { name: "Clear all" });
      clear.focus();
      fireEvent.click(clear);
      expect(told.clearAll).toHaveBeenCalledTimes(1);
      rerender(<ShelfFlyout view={NONE} actions={told} />);
      expect(document.activeElement).toBe(screen.getByRole("dialog", { name: "File shelf" }));
    });

    it("a file that went by itself moves no focus", () => {
      const told = actions();
      const { container, rerender } = render(<ShelfFlyout view={FULL} actions={told} />);
      rerender(<ShelfFlyout view={without("hero-shot.png")} actions={told} />);
      expect(container.contains(document.activeElement)).toBe(false);
    });
  });

  it("is never taller than the room the panel gives it: the rows give way (KD-081, as in the bell's list)", () => {
    const css = readFileSync("src/shelf/shelf.css", "utf8");
    const rule = (selector: string) => css.split(`\n${selector} {`)[1]?.split("}")[0] ?? "";
    expect(rule(".shelf-flyout")).toContain("max-height: var(--panel-room, none)");
    expect(rule(".shelf-flyout > :not(.shelf-rows)")).toContain("flex: none");
    const rows = rule(".shelf-rows");
    expect(rows).toContain("flex: 0 1 auto");
    expect(rows).toContain("min-height: 0");
    expect(rows).toContain("overflow-y: auto");
  });

  it("shows half of the next file where the list is cut, with the bar of the other lists (KD-115)", () => {
    const { container } = render(<ShelfFlyout view={FULL} actions={actions()} />);
    // The shared rule for lists that grow (src/notifications/halfRow.ts), by file.
    const rows = container.querySelector(".shelf-rows");
    expect(rows?.classList.contains("half-row-list")).toBe(true);
    expect(rows?.querySelectorAll(".shelf-flyout-row")).toHaveLength(5);
    const css = readFileSync("src/shelf/shelf.css", "utf8");
    expect(css).not.toContain("scrollbar-width");
  });

  it("empty, it says how files get here", () => {
    render(<ShelfFlyout view={NONE} actions={actions()} />);
    expect(screen.getByText(/Drop files on the shelf's tile in the dock/)).toBeTruthy();
    // No foot: nothing to clear, and "No files" is said once, in the head.
    expect(screen.queryByRole("button", { name: "Clear all" })).toBeNull();
    expect(screen.getAllByText("No files")).toHaveLength(1);
    expect(document.querySelector(".shelf-foot")).toBeNull();
  });
});
