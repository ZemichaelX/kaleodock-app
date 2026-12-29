import { createRoot } from "react-dom/client";
import { expect, it, vi } from "vitest";
import type { PanelView } from "../ipc/core";
import type { EditPanelCore, EditView } from "./core";
import { Edit } from "./Edit";

// In a file of its own: the first opening after a start is the one that was
// late, and there is one of those in a page.
type Scope = typeof globalThis & { IS_REACT_ACT_ENVIRONMENT?: boolean };

const panel: PanelView = {
  seq: 1,
  kind: "edit",
  tile: null,
  keyboard: false,
  look: { dark: true, guard: 55 },
  edge: "bottom",
  stage: "show",
};

const view: EditView = {
  scene: null,
  apps: [],
  ready: true,
  widgets: ["cpu"],
  first: [],
  docked: [],
  canUndo: false,
};

it("shows the first Edit dock after a start as soon as it is loaded, not 300 ms later (KD-487)", async () => {
  // Drawn as the page is, without the test library's `act`, which skips the
  // waits React makes on its own.
  (globalThis as Scope).IS_REACT_ACT_ENVIRONMENT = false;
  Object.defineProperty(document, "fonts", { configurable: true, value: { ready: Promise.resolve() } });
  let open: ((next: PanelView | null) => void) | undefined;
  let offered: (() => void) | undefined;
  const stop = () => undefined;
  const core: EditPanelCore = {
    getPanel: () => Promise.resolve(null),
    onPanel: (next) => {
      open = next;
      return Promise.resolve(stop);
    },
    panelDrawn: () => Promise.resolve(),
    closePanel: () => Promise.resolve(),
    panelLeft: () => Promise.resolve(),
    getAppIcons: () => Promise.resolve([]),
    onAppIcons: () => Promise.resolve(stop),
    loadIcons: () => Promise.resolve(),
    onSearchIcons: () => Promise.resolve(stop),
    read: () => Promise.resolve(view),
    onChanged: () => Promise.resolve(stop),
    put: () => undefined,
    undo: () => undefined,
    drag: () => undefined,
    keysToDock: () => undefined,
    onOffered: (next) => {
      offered = next;
      return Promise.resolve(stop);
    },
  };
  const at = document.body.appendChild(document.createElement("div"));
  const root = createRoot(at);
  root.render(<Edit core={core} />);
  await vi.waitFor(() => {
    expect(offered && open).toBeTruthy();
  });
  // The menu with its row asks for the panel's code, which is there by the
  // time the row is pressed.
  offered?.();
  await import("./EditCard");
  const pressed = performance.now();
  open?.(panel);
  await vi.waitFor(
    () => {
      expect(at.querySelector('[role="dialog"]')).not.toBeNull();
    },
    { timeout: 3000, interval: 5 },
  );
  expect(performance.now() - pressed).toBeLessThan(200);
  root.unmount();
});
