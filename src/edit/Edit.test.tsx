import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeAll, describe, expect, it, vi } from "vitest";
import type { PanelView } from "../ipc/core";
import type { EditPanelCore, EditView } from "./core";
import { Edit } from "./Edit";
import { changeSaid } from "./EditCard";

const panel: PanelView = {
  seq: 7,
  kind: "edit",
  tile: null,
  keyboard: false,
  look: { dark: true, guard: 55, help: 0 },
  edge: "bottom",
  stage: "show",
};

const app = (id: string, name: string, pinned = false, icon = id) => ({ id, name, pinned, icon });

const view: EditView = {
  scene: "create",
  apps: [app("start:files", "Files", true, "path:files"), app("start:photos", "Photos"), app("start:relay", "Relay Chat")],
  ready: true,
  widgets: ["cpu", "weather", "nowPlaying"],
  first: ["nowPlaying"],
  docked: ["nowPlaying"],
  canUndo: false,
};

function fake(first: EditView = view, start: PanelView | null = panel) {
  let now = first;
  let changed: () => void = () => undefined;
  let panels: (panel: PanelView | null) => void = () => undefined;
  let offered: () => void = () => undefined;
  const stop = () => undefined;
  const core = {
    getPanel: vi.fn(() => Promise.resolve(start)),
    onPanel: vi.fn((next: typeof panels) => {
      panels = next;
      return Promise.resolve(stop);
    }),
    panelDrawn: vi.fn(() => Promise.resolve()),
    closePanel: vi.fn(() => Promise.resolve()),
    panelLeft: vi.fn(() => Promise.resolve()),
    getAppIcons: vi.fn(() => Promise.resolve([{ key: "path:files", url: "data:files" }])),
    onAppIcons: vi.fn(() => Promise.resolve(stop)),
    loadIcons: vi.fn<EditPanelCore["loadIcons"]>(() => Promise.resolve()),
    onSearchIcons: vi.fn(() => Promise.resolve(stop)),
    read: vi.fn(() => Promise.resolve<EditView | null>(now)),
    onChanged: vi.fn((next: () => void) => {
      changed = next;
      return Promise.resolve(stop);
    }),
    put: vi.fn<EditPanelCore["put"]>(),
    undo: vi.fn(),
    drag: vi.fn<EditPanelCore["drag"]>(),
    keysToDock: vi.fn(),
    onOffered: vi.fn((next: () => void) => {
      offered = next;
      return Promise.resolve(stop);
    }),
  } satisfies EditPanelCore;
  return {
    core,
    become: (next: Partial<EditView>) =>
      act(async () => {
        now = { ...now, ...next };
        changed();
        await Promise.resolve();
      }),
    show: (next: PanelView | null) => {
      act(() => {
        panels(next);
      });
    },
    offer: () => {
      offered();
    },
  };
}

const tile = (name: string) => screen.getByRole("button", { name });
const names = () =>
  within(screen.getByRole("dialog"))
    .getAllByRole("button", { name: /in the dock$/ })
    .map((one) => one.textContent);

describe("Edit dock's panel", () => {
  // The panel's own file, as the menu with its row in it asks for it.
  beforeAll(async () => {
    Object.defineProperty(document, "fonts", { configurable: true, value: { ready: Promise.resolve() } });
    await import("./EditCard");
  });

  it("draws nothing while another panel, or none, is open", async () => {
    const { core } = fake(view, { ...panel, kind: "search" });
    const { container } = render(<Edit core={core} />);
    await act(() => Promise.resolve());
    expect(container.childElementCount).toBe(0);
    expect(core.read).not.toHaveBeenCalled();
  });

  it("says whose dock it is, and has the keyboard in the search field", async () => {
    render(<Edit core={fake().core} />);
    expect(await screen.findByRole("dialog", { name: "Edit dock, Create" })).toBeTruthy();
    // The card is in the page a moment before its effect moves the focus.
    await waitFor(() => {
      expect(document.activeElement).toBe(screen.getByRole("textbox"));
    });
  });

  it("names the Desktop's dock as such", async () => {
    render(<Edit core={fake({ ...view, scene: null }).core} />);
    expect(await screen.findByRole("dialog", { name: "Edit dock, Desktop" })).toBeTruthy();
  });

  it("puts a tile in with a press, and takes one out that is in", async () => {
    const { core } = fake();
    render(<Edit core={core} />);
    await screen.findByRole("dialog");
    fireEvent.click(tile("Photos, not in the dock"));
    expect(core.put).toHaveBeenLastCalledWith({ type: "app", id: "start:photos" }, true);
    fireEvent.click(tile("Files, in the dock"));
    expect(core.put).toHaveBeenLastCalledWith({ type: "app", id: "start:files" }, false);
    fireEvent.click(screen.getByRole("radio", { name: "Widgets" }));
    fireEvent.click(tile("CPU, not in the dock"));
    expect(core.put).toHaveBeenLastCalledWith({ type: "widget", kind: "cpu" }, true);
  });

  it("shows a change where the tile stands, says it, and has Undo from then on", async () => {
    const { core, become } = fake();
    render(<Edit core={core} />);
    await screen.findByRole("dialog");
    const before = names();
    fireEvent.click(tile("Undo"));
    expect(core.undo).not.toHaveBeenCalled();
    await become({ apps: view.apps.map((one) => ({ ...one, pinned: true })), canUndo: true });
    expect(names()).toEqual(before);
    expect(screen.getByRole("status").textContent).toBe("Photos, in the dock. Relay Chat, in the dock");
    fireEvent.keyDown(tile("Photos, in the dock"), { key: "z", ctrlKey: true });
    expect(core.undo).toHaveBeenCalledTimes(1);
  });

  it("asks for the icons the dock doesn't have, each once", async () => {
    const { core, become } = fake();
    render(<Edit core={core} />);
    await screen.findByRole("dialog");
    await become({ canUndo: true });
    expect(core.loadIcons.mock.calls.flatMap(([keys]) => keys)).toEqual(["start:photos", "start:relay"]);
  });

  it("closes with Done and Esc, which clears the search first", async () => {
    const { core } = fake();
    render(<Edit core={core} />);
    await screen.findByRole("dialog");
    const field = screen.getByRole("textbox");
    fireEvent.change(field, { target: { value: "ph" } });
    fireEvent.keyDown(field, { key: "Escape" });
    expect(core.closePanel).not.toHaveBeenCalled();
    fireEvent.keyDown(field, { key: "Escape" });
    fireEvent.click(tile("Done"));
    expect(core.closePanel.mock.calls).toEqual([[7], [7]]);
  });

  it("gives the keyboard to the dock with F6 and at the last Tab", async () => {
    const { core } = fake();
    render(<Edit core={core} />);
    await screen.findByRole("dialog");
    fireEvent.keyDown(screen.getByRole("textbox"), { key: "F6" });
    fireEvent.keyDown(tile("Files, in the dock"), { key: "Tab" });
    expect(core.keysToDock).toHaveBeenCalledTimes(2);
  });

  it("tells the core where a dragged tile is in the window's pixels, and how the drag ended", async () => {
    vi.stubGlobal("devicePixelRatio", 1.25);
    Element.prototype.setPointerCapture = vi.fn();
    const { core } = fake();
    render(<Edit core={core} />);
    await screen.findByRole("dialog");
    const photos = tile("Photos, not in the dock");
    const at = (x: number, y: number) => ({ pointerId: 1, button: 0, buttons: 1, clientX: x, clientY: y });
    fireEvent.pointerDown(photos, at(100, 100));
    fireEvent.pointerMove(photos, at(200, 420));
    fireEvent.pointerUp(photos, at(200, 480));
    // The press that became the drag is not a press.
    fireEvent.click(photos);
    const photo = { type: "app", id: "start:photos" };
    expect(core.drag.mock.calls).toEqual([
      [photo, 250, 525, "moved"],
      [photo, 250, 600, "dropped"],
    ]);
    expect(core.put).not.toHaveBeenCalled();
    fireEvent.pointerDown(photos, at(100, 100));
    fireEvent.pointerMove(photos, at(200, 420));
    fireEvent.keyDown(photos, { key: "Escape" });
    expect(core.drag).toHaveBeenLastCalledWith(photo, 0, 0, "cancelled");
    expect(core.closePanel).not.toHaveBeenCalled();
    vi.unstubAllGlobals();
  });

  it("starts afresh each time it opens", async () => {
    const { core, show } = fake();
    render(<Edit core={core} />);
    await screen.findByRole("dialog");
    fireEvent.change(screen.getByRole("textbox"), { target: { value: "ph" } });
    show(null);
    expect(screen.queryByRole("dialog")).toBeNull();
    show({ ...panel, seq: 8 });
    await screen.findByRole("dialog");
    expect(screen.getByRole<HTMLInputElement>("textbox").value).toBe("");
  });
});

describe("what Narrator says of a change", () => {
  it("names the new Scene's dock, not everything that is another in it", () => {
    expect(changeSaid(view, { ...view, scene: null, docked: [] })).toBe("Desktop’s dock");
  });

  it("names a widget that went", () => {
    expect(changeSaid(view, { ...view, docked: [] })).toBe("Now playing, taken out of the dock");
  });
});
