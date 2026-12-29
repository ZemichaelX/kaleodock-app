import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useLeave } from "../control/ControlCenter";
import { PanelFrame } from "../control/PanelFrame";
import { useReportSize } from "../control/panelSize";
import { useIcons } from "../dock/useApps";
import type { PanelView } from "../ipc/core";
import type { WidgetKind } from "../ipc/bindings";
import { DESKTOP, SCENES } from "../scenes/core";
import { nameOf } from "../widgets/names";
import type { EditPanelCore, EditTile as Tile, EditView } from "./core";
import { EditPanel } from "./EditPanel";
import type { Picked } from "./EditPanel";
import type { EditTile } from "./list";
import type { TileOut } from "./useTileOut";

const WIDTH = 720;
const HEIGHT = 460;

const tileOf = ({ shelf, tile }: Picked): Tile =>
  shelf === "apps" ? { type: "app", id: tile.id } : { type: "widget", kind: tile.id as WidgetKind };

const placeOf = ({ scene }: EditView): string => (scene ? SCENES[scene].name : DESKTOP);

/** What Narrator says of a change, whatever made it: a press, a drag, the minus in the dock, Undo. */
export function changeSaid(was: EditView, now: EditView): string {
  if (was.scene !== now.scene) return `${placeOf(now)}’s dock`;
  const pinned = new Map(was.apps.map((app) => [app.id, app.pinned]));
  const say = (name: string, inDock: boolean) => `${name}, ${inDock ? "in the dock" : "taken out of the dock"}`;
  return [
    ...now.apps.filter((app) => pinned.has(app.id) && pinned.get(app.id) !== app.pinned).map((app) => say(app.name, app.pinned)),
    ...now.widgets
      .filter((kind) => was.docked.includes(kind) !== now.docked.includes(kind))
      .map((kind) => say(nameOf(kind), now.docked.includes(kind))),
  ].join(". ");
}

interface Shown {
  view: EditView;
  said: string;
}

/** What the panel shows, asked again whenever the core says it is another. */
function useView(core: EditPanelCore): Shown | null {
  const [shown, setShown] = useState<Shown | null>(null);
  useEffect(() => {
    let live = true;
    let asked = 0;
    let stop: (() => void) | undefined;
    const ask = () => {
      const mine = ++asked;
      void core.read().then((next) => {
        // The last one asked for is the one: an earlier may come after it.
        if (!live || mine !== asked || !next) return;
        setShown((was) => {
          const said = was ? changeSaid(was.view, next) : "";
          return { view: next, said: said === "" ? (was?.said ?? "") : said };
        });
      });
    };
    void core.onChanged(ask).then((unlisten) => {
      if (live) stop = unlisten;
      else unlisten();
    });
    ask();
    return () => {
      live = false;
      stop?.();
    };
  }, [core]);
  return shown;
}

/** The icons by the tiles' IDs: the dock's own, and those the Start menu's apps are asked for as they come in sight. */
function useTileIcons(core: EditPanelCore, view: EditView | null) {
  const dock = useIcons(core);
  const [loaded, setLoaded] = useState<ReadonlyMap<string, string>>(new Map());
  const asked = useRef(new Set<string>());
  useEffect(() => {
    let live = true;
    let stop: (() => void) | undefined;
    void core
      .onSearchIcons((icons) => {
        if (live) setLoaded((now) => new Map([...now, ...icons.map(({ key, url }) => [key, url] as const)]));
      })
      .then((unlisten) => {
        if (live) stop = unlisten;
        else unlisten();
      });
    return () => {
      live = false;
      stop?.();
    };
  }, [core]);
  const keys = useMemo(() => new Map(view?.apps.map(({ id, icon }) => [id, icon])), [view]);
  const icons = useMemo(() => {
    const all = new Map<string, string>();
    for (const [id, key] of keys) {
      const url = dock.get(key) ?? loaded.get(key);
      if (url) all.set(id, url);
    }
    return all;
  }, [keys, dock, loaded]);
  const want = useCallback(
    (ids: readonly string[]) => {
      const missing = ids
        .map((id) => keys.get(id) ?? "")
        .filter((key) => key.startsWith("start:") && !asked.current.has(key));
      if (missing.length === 0) return;
      for (const key of missing) asked.current.add(key);
      void core.loadIcons(missing);
    },
    [core, keys],
  );
  return { icons, want };
}

const NONE: readonly EditTile[] = [];

/** Tells the core of a tile that is dragged out, in the window's own pixels. */
function tellDrag(core: EditPanelCore): TileOut<Picked> {
  const at = (value: number) => Math.round(value * (window.devicePixelRatio || 1));
  let last: Picked | null = null;
  return {
    moved: (picked, x, y) => {
      last = picked;
      core.drag(tileOf(picked), at(x), at(y), "moved");
    },
    dropped: (picked, x, y) => {
      last = null;
      core.drag(tileOf(picked), at(x), at(y), "dropped");
    },
    cancelled: () => {
      if (last) core.drag(tileOf(last), 0, 0, "cancelled");
      last = null;
    },
  };
}

/** Edit dock with what the core knows: src/edit/EditPanel.tsx is how it looks. */
export function EditCard({ core, panel }: { core: EditPanelCore; panel: PanelView }) {
  const now = useView(core);
  const view = now?.view ?? null;
  const { icons, want } = useTileIcons(core, view);
  const root = useReportSize(core, panel, view !== null);
  useLeave(core, panel, root);
  const apps = useMemo(
    () => view?.apps.map(({ id, name, pinned }) => ({ id, name, inDock: pinned })) ?? NONE,
    [view],
  );
  const widgets = useMemo(
    () => view?.widgets.map((kind) => ({ id: kind, name: nameOf(kind), inDock: view.docked.includes(kind) })) ?? NONE,
    [view],
  );
  const shown = panel.stage === "show" && view !== null;
  useEffect(() => {
    if (shown) root.current?.querySelector<HTMLElement>(".edit-search input")?.focus();
  }, [shown, root]);

  const out = useMemo(() => tellDrag(core), [core]);

  if (!now || !view) return null;
  return (
    <PanelFrame frame={panel.frame}>
      <EditPanel
        ref={root}
        edge={panel.edge}
        stage={panel.stage}
        look={panel.look}
        width={Math.min(WIDTH, panel.across ?? WIDTH)}
        height={Math.min(HEIGHT, panel.room ?? HEIGHT)}
        place={placeOf(view)}
        apps={apps}
        reading={!view.ready}
        widgets={widgets}
        first={view.first}
        icons={icons}
        canUndo={view.canUndo}
        said={now.said}
        onSeen={want}
        onPress={(picked) => {
          core.put(tileOf(picked), !picked.tile.inDock);
        }}
        onUndo={core.undo}
        onDone={() => {
          void core.closePanel(panel.seq);
        }}
        out={out}
        onLeave={core.keysToDock}
      />
    </PanelFrame>
  );
}
