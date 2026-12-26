import { listen } from "@tauri-apps/api/event";
import { StrictMode, Suspense, lazy } from "react";
import { createRoot } from "react-dom/client";
import { startStorm } from "./bench/storm";
import { Panel } from "./control/ControlCenter";
import { Dock } from "./dock/Dock";
import { PageGuard } from "./fault/Guard";
import { sendFaults } from "./fault/tell";
import { Flyout } from "./flyout/Flyout";
import { followGlass } from "./glass/follow";
import {
  tauriControlCore,
  tauriCore,
  tauriDockWidgetsCore,
  tauriFault,
  tauriFlyoutCore,
  tauriGlass,
  tauriIslandCore,
  tauriToastCore,
  tauriLicenseCore,
  tauriMenuCore,
  tauriPreviewCore,
  tauriSaved,
  tauriScenes,
  tauriSearchCore,
  tauriSettingsCore,
  tauriSwitcherCore,
  tauriSolid,
  tauriTray,
  tauriUsed,
  tauriWidgetsCore,
  tauriZone,
} from "./ipc/core";
import { matchSaved, sendSaved } from "./widgets/local/saved";
import { keepComposing } from "./language/composing";
import { Menu } from "./menu/Menu";
import { onePressOneMenu } from "./menuKey";
import { Previews } from "./preview/Previews";
import { followScene } from "./scenes/follow";
import { Edit } from "./edit/Edit";
import { tauriDockEditCore, tauriEditPanelCore } from "./edit/core";
import { Search } from "./search/Search";
import { SwitcherPopup } from "./switcher/Switcher";
import { followSolid } from "./styles/solid";
import { tellUsed } from "./used";
import { followZone } from "./zone/zone";
import "./styles/tokens.css";
import "./styles/base.css";
import "./styles/glass.css";
import "./styles/wells.css";
import "./styles/legible.css";
import "./styles/forced.css";

// Windows that only some starts need load their code when they open, so
// the dock's page doesn't carry it: Settings, the license window and the
// desktop widgets.
const SettingsWindow = lazy(async () => ({ default: (await import("./settings/SettingsWindow")).SettingsWindow }));
const LicenseWindow = lazy(async () => ({ default: (await import("./license/LicenseWindow")).LicenseWindow }));
const Desktop = lazy(async () => ({ default: (await import("./widgets/Desktop")).Desktop }));
// The Island is a window of its own: only that window loads its page.
const Island = lazy(async () => ({ default: (await import("./island/Island")).Island }));
// The toast is a window of its own too.
const ToastWindow = lazy(async () => ({
  default: (await import("./notifications/ToastWindow")).ToastWindow,
}));

// No browser menus anywhere: right-click is ours.
document.addEventListener("contextmenu", (event) => {
  event.preventDefault();
});
// The menu key comes as a press and then as a right-click too.
onePressOneMenu(window);

const query = new URLSearchParams(window.location.search);
// The measurement build loads index.html?probe to time hover (see Dock).
const probe = query.has("probe");
// The popups' window, made after start-up (src-tauri/src/popups.rs): the
// previews, the menus, the tooltip and the Control Center take it in turn, and each draws
// nothing while another holds it.
const popups = query.get("view") === "popup";
// The desktop widgets' window, made while a widget is out
// (src-tauri/src/widgets.rs).
const widgets = query.get("view") === "widgets";
// The Island's window, warm from start-up (src-tauri/src/island.rs).
const island = query.get("view") === "island";
// The toast's window, warm from start-up (src-tauri/src/notifications.rs).
const toast = query.get("view") === "toast";
// The license window, made when it is wanted (src-tauri/src/license.rs).
const license = query.get("view") === "license";
// The Settings window, made when it is opened
// (src-tauri/src/settings_window.rs).
const settings = query.get("view") === "settings";

// Memory goes back 10 s after the last use. A popup or a toast in use is on
// screen, which the core sees by itself. Before anything else that listens
// for keys: a key of an unfinished word is a use too.
if (!popups && !toast) tellUsed(window, tauriUsed, { pointer: widgets || island || license || settings });

// Enter in the middle of a Japanese word takes the word, and nothing else.
keepComposing(window);

// The measurement build's storms (src/bench/storm.ts).
startStorm(query.get("storm"), (event, take) => listen(event, take), () => tauriCore.getPlacement());

// What the window lies over, for its glass.
const over = widgets ? "widgets" : island || toast ? "desk" : popups || license || settings ? null : "dock";

function surface() {
  if (settings) {
    return <SettingsWindow core={tauriSettingsCore} />;
  }
  if (license) {
    return <LicenseWindow core={tauriLicenseCore} />;
  }
  if (island) {
    return <Island core={tauriIslandCore} />;
  }
  if (toast) {
    return <ToastWindow core={tauriToastCore} />;
  }
  if (widgets) {
    return <Desktop core={tauriWidgetsCore} />;
  }
  if (popups) {
    return (
      <>
        <PageGuard what="previews">
          <Previews core={tauriPreviewCore} />
        </PageGuard>
        <PageGuard what="menu">
          <Menu core={tauriMenuCore} />
        </PageGuard>
        <PageGuard what="flyout">
          <Flyout core={tauriFlyoutCore} />
        </PageGuard>
        <PageGuard what="panel">
          <Panel core={tauriControlCore} />
        </PageGuard>
        <PageGuard what="search">
          <Search core={tauriSearchCore} />
        </PageGuard>
        <PageGuard what="edit dock">
          <Edit core={tauriEditPanelCore} />
        </PageGuard>
        <PageGuard what="switcher">
          <SwitcherPopup core={tauriSwitcherCore} />
        </PageGuard>
      </>
    );
  }
  return <Dock core={tauriCore} tray={tauriTray} widgets={tauriDockWidgetsCore} probe={probe} edit={tauriDockEditCore} />;
}

sendFaults(tauriFault);

// The pages where a widget or its tile, or the Island, saves something.
const dock = over === "dock";
if (dock || widgets || island) sendSaved(tauriSaved);
if (dock) void matchSaved(tauriSaved).catch(() => undefined);

function render() {
  const root = document.getElementById("root");
  if (!root) return;
  const page = createRoot(root);
  const draw = () => {
    page.render(
      <StrictMode>
        <PageGuard what="page">
          <Suspense fallback={null}>{surface()}</Suspense>
        </PageGuard>
      </StrictMode>,
    );
  };
  draw();
  // Every time on it is written anew once the PC's clock or zone is set.
  void followZone(tauriZone, draw);
}

// Solid or glass, which glass, and which Scene is on, are known before the
// first frame (calls to the core at once, about a millisecond), so a page
// never shows the wrong look first. If the core can't say, the page starts as
// Clear glass and as the Desktop, and still follows changes.
void Promise.allSettled([
  followSolid(tauriSolid(license || settings ? "windows" : "everywhere")),
  followGlass(tauriGlass, { over }),
  followScene(tauriScenes),
]).then(render);
