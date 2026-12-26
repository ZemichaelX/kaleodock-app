import { commands, events } from "../ipc/bindings";
import type { EditDragStep, EditItem, EditOver, EditTile, EditView } from "../ipc/bindings";
import { tauriCore, tauriControlCore, tauriSearchCore } from "../ipc/core";
import type { DockCore, PanelCore, SearchCore } from "../ipc/core";

export type { EditItem, EditOver, EditTile, EditView } from "../ipc/bindings";

type Listen<T> = (listener: (value: T) => void) => Promise<() => void>;

/** What Edit dock's panel asks of the core (src-tauri/src/edit.rs). */
export interface EditPanelCore
  extends PanelCore, Pick<SearchCore, "getAppIcons" | "onAppIcons" | "loadIcons" | "onSearchIcons"> {
  read: () => Promise<EditView | null>;
  onChanged: (listener: () => void) => Promise<() => void>;
  put: (tile: EditTile, on: boolean) => void;
  undo: () => void;
  /** A tile is dragged out, the pointer at `x`, `y` physical pixels in the window. */
  drag: (tile: EditTile, x: number, y: number, step: EditDragStep) => void;
  keysToDock: () => void;
  /** A menu with "Edit dock" in it is on screen: the panel may be next. */
  onOffered: (listener: () => void) => Promise<() => void>;
}

/** What the dock's own page asks while it is edited. */
export interface DockEditCore
  extends Pick<PanelCore, "getPanel" | "onPanel">, Pick<DockCore, "dragStarted" | "onDragEscape" | "getDragThreshold"> {
  /** Puts a tile dragged out of the panel in at place `to`. */
  put: (tile: EditTile, to: number) => void;
  takeOut: (item: EditItem) => void;
  /** A widget's drag ended: at place `to`, or nowhere. */
  moveWidget: (id: number, to: number | null) => void;
  undo: () => void;
  keysToPanel: () => void;
  close: () => void;
  onDragged: Listen<EditOver | null>;
}

function send(command: Promise<unknown>) {
  void command.catch(() => undefined);
}

/** The row's words in the dock's menu (src-tauri/src/menu.rs). */
const ROW = "Edit dock";

export const tauriEditPanelCore: EditPanelCore = {
  getPanel: tauriControlCore.getPanel,
  onPanel: tauriControlCore.onPanel,
  panelDrawn: tauriControlCore.panelDrawn,
  closePanel: tauriControlCore.closePanel,
  panelLeft: tauriControlCore.panelLeft,
  getAppIcons: tauriSearchCore.getAppIcons,
  onAppIcons: tauriSearchCore.onAppIcons,
  loadIcons: tauriSearchCore.loadIcons,
  onSearchIcons: tauriSearchCore.onSearchIcons,
  read: () => commands.editView(),
  onChanged: (listener) =>
    events.editChanged.listen(() => {
      listener();
    }),
  put: (tile, on) => {
    send(commands.editPut(tile, on, null));
  },
  undo: () => {
    send(commands.editUndo());
  },
  drag: (tile, x, y, step) => {
    send(commands.editDrag(tile, x, y, step));
  },
  keysToDock: () => {
    send(commands.editKeys(true));
  },
  onOffered: (listener) =>
    events.menuChanged.listen(({ payload }) => {
      if (payload?.sections.some(({ items }) => items.some(({ label }) => label === ROW))) listener();
    }),
};

export const tauriDockEditCore: DockEditCore = {
  getPanel: tauriControlCore.getPanel,
  onPanel: tauriControlCore.onPanel,
  dragStarted: tauriCore.dragStarted,
  onDragEscape: tauriCore.onDragEscape,
  getDragThreshold: tauriCore.getDragThreshold,
  put: (tile, to) => {
    send(commands.editPut(tile, true, to));
  },
  takeOut: (item) => {
    send(commands.editTakeOut(item));
  },
  moveWidget: (id, to) => {
    send(commands.editMoveWidget(id, to));
  },
  undo: () => {
    send(commands.editUndo());
  },
  keysToPanel: () => {
    send(commands.editKeys(false));
  },
  close: () => {
    send(commands.editClose());
  },
  onDragged: (listener) =>
    events.editDragged.listen((event) => {
      listener(event.payload);
    }),
};
