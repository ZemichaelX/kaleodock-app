import "../design/allIcons";
import type { ComponentType, PointerEvent as ReactPointerEvent } from "react";
import { useEffect, useRef, useState } from "react";
import { Icon } from "../design/Icon";
import { GlassPage } from "../glass/GlassPage";
import { useCoreValue } from "../ipc/useCoreValue";
import { WidgetLibrary } from "../library/WidgetLibrary";
import { SmartMomentsPage } from "../moments/MomentsPage";
import fan from "../license/fan.svg";
import { ScenesPage } from "../scenes/ScenesPage";
import { WallpapersPage } from "../wallpapers/WallpapersPage";
import type { SettingsCore } from "./core";
import type { KitIconName } from "./KitIcon";
import { KitIcon } from "./KitIcon";
import type { PageProps } from "./pages";
import {
  AboutPage,
  DockPage,
  GeneralPage,
  KeyboardPage,
  LicensePage,
} from "./pages";
import "./settings.css";

interface Page {
  id: string;
  label: string;
  icon: KitIconName;
  Content: ComponentType<PageProps & { item: number | null }>;
}

function WidgetsPage({ core, item }: PageProps & { item: number | null }) {
  return (
    <WidgetLibrary
      core={core.library}
      opensAt={item}
      onRequest={() => {
        core.license.open("support");
      }}
    />
  );
}

function Scenes({ core, view }: PageProps) {
  return (
    <ScenesPage core={core.scenes} wallpapers={core.wallpapers} dark={view.dark} region={view} />
  );
}

function Wallpapers({ core, view }: PageProps) {
  return <WallpapersPage core={core.wallpapers} locale={view.locale} />;
}

/**
 * The sidebar, in Figma's order (653:47347). Send feedback is a row in
 * About.
 */
const PAGES: readonly [Page, ...Page[]] = [
  { id: "general", label: "General", icon: "sliders", Content: GeneralPage },
  { id: "dock", label: "Dock", icon: "monitor", Content: DockPage },
  { id: "scenes", label: "Scenes", icon: "palette", Content: Scenes },
  { id: "glass", label: "Glass", icon: "drop", Content: GlassPage },
  { id: "widgets", label: "Widgets", icon: "widgets", Content: WidgetsPage },
  { id: "wallpapers", label: "Wallpapers", icon: "images", Content: Wallpapers },
  { id: "moments", label: "Smart moments", icon: "sparkle", Content: SmartMomentsPage },
  { id: "keyboard", label: "Keyboard", icon: "keyboard", Content: KeyboardPage },
  { id: "license", label: "License", icon: "key", Content: LicensePage },
  { id: "about", label: "About", icon: "about", Content: AboutPage },
];

interface Place {
  page: Page;
  /** The one thing on it the core opened it at. */
  item: number | null;
  /** New each time, so the page starts over when it is opened at an item. */
  visit: number;
}

let visits = 0;

/**
 * The page in the address (`#dock`), so the window comes back to it after
 * the core reloads its pages (src-tauri/src/recycle.rs). `#widgets/7` is
 * the library at waiting widget 7: read once, then the address is the
 * page's, so the same one can be asked for again.
 */
function placeInAddress(): Place {
  const [id, item] = window.location.hash.slice(1).split("/");
  const page = PAGES.find((one) => one.id === id) ?? PAGES[0];
  if (!item) return { page, item: null, visit: 0 };
  visits += 1;
  return { page, item: Number(item), visit: visits };
}

/** Drags the window by its title bar; its buttons stay buttons. */
function useTitleDrag(core: SettingsCore) {
  const dragging = useRef(false);
  const end = () => {
    dragging.current = false;
  };
  return {
    onPointerDown: (event: ReactPointerEvent<HTMLElement>) => {
      const onButton =
        event.target instanceof Element && event.target.closest("button");
      if (event.button !== 0 || onButton) return;
      dragging.current = true;
      event.currentTarget.setPointerCapture(event.pointerId);
      core.drag(true);
    },
    onPointerMove: () => {
      if (dragging.current) core.drag(false);
    },
    onPointerUp: end,
    onPointerCancel: end,
    onLostPointerCapture: end,
  };
}

/** The Settings window: title bar, sidebar and page (Figma 653:47347). */
export function SettingsWindow({ core }: { core: SettingsCore }) {
  const view = useCoreValue(core.read, core.listen);
  const [{ page, item, visit }, setPlace] = useState(placeInAddress);
  const titleDrag = useTitleDrag(core);
  const ready = view !== null;

  useEffect(() => {
    if (!ready) return;
    // Two frames: the first has the content laid out, the second is after
    // it was painted.
    let next = requestAnimationFrame(() => {
      next = requestAnimationFrame(core.drawn);
    });
    return () => {
      cancelAnimationFrame(next);
    };
  }, [core, ready]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") core.close();
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, [core]);

  useEffect(() => {
    if (item !== null) window.history.replaceState(null, "", `#${page.id}`);
  }, [page, item, visit]);

  // The dock's menu opens a page by its address, the window open or not.
  useEffect(() => {
    const onHash = () => {
      setPlace(placeInAddress());
    };
    window.addEventListener("hashchange", onHash);
    return () => {
      window.removeEventListener("hashchange", onHash);
    };
  }, []);

  if (!view) return null;
  const go = (next: Page) => {
    window.history.replaceState(null, "", `#${next.id}`);
    setPlace({ page: next, item: null, visit: 0 });
  };
  return (
    <div
      className="kd-set"
      data-tone={view.dark ? "dark" : "light"}
      onPointerDownCapture={() => {
        // A click never activates a Kaleo window by itself (frameless.rs).
        // Not asked of the page: `hasFocus` stays true in a web view whose
        // window lost the front, so Settings stayed behind (KD-668).
        core.pressed();
      }}
    >
      <header className="kd-set-bar" {...titleDrag}>
        <img src={fan} alt="" width={20} height={20} draggable={false} />
        <p className="kd-set-row-title">Kaleo Dock settings</p>
        <button
          type="button"
          className="kd-set-round"
          aria-label="Minimise"
          onClick={core.minimise}
        >
          <KitIcon name="minus" />
        </button>
        <button
          type="button"
          className="kd-set-round"
          aria-label="Close"
          onClick={core.close}
        >
          <Icon name="close" size={16} />
        </button>
      </header>
      <div className="kd-set-panes">
        <nav className="kd-set-nav" aria-label="Settings">
          {PAGES.map((item) => (
            <button
              key={item.id}
              type="button"
              className="kd-set-nav-item"
              aria-current={item.id === page.id ? "page" : undefined}
              onClick={() => {
                go(item);
              }}
            >
              <KitIcon name={item.icon} />
              {item.label}
            </button>
          ))}
        </nav>
        <main className="kd-set-content" key={`${page.id}/${String(visit)}`}>
          <page.Content core={core} view={view} item={item} />
        </main>
      </div>
    </div>
  );
}
