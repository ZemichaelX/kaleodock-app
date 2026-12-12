import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { Dock } from "./dock/Dock";
import { Flyout } from "./flyout/Flyout";
import { tauriCore, tauriFlyoutCore, tauriMenuCore, tauriPreviewCore } from "./ipc/core";
import { Menu } from "./menu/Menu";
import { Previews } from "./preview/Previews";
import "./styles/tokens.css";
import "./styles/base.css";
import "./styles/glass.css";

// No browser menus anywhere: right-click is ours.
document.addEventListener("contextmenu", (event) => {
  event.preventDefault();
});

const query = new URLSearchParams(window.location.search);
// The measurement build loads index.html?probe to time hover (see Dock).
const probe = query.has("probe");
// The windows made after start-up: the previews (src-tauri/src/preview.rs),
// the menus (src-tauri/src/menu.rs) and the tooltip (src-tauri/src/flyout.rs).
const view = query.get("view");

function surface() {
  if (view === "preview") return <Previews core={tauriPreviewCore} />;
  if (view === "menu") return <Menu core={tauriMenuCore} />;
  if (view === "flyout") return <Flyout core={tauriFlyoutCore} />;
  return <Dock core={tauriCore} probe={probe} />;
}

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(<StrictMode>{surface()}</StrictMode>);
}
