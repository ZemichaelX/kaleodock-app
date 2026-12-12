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
// The popups' window, made after start-up (src-tauri/src/popups.rs): the
// previews, the menus and the tooltip take it in turn, and each draws
// nothing while another holds it.
const popups = query.get("view") === "popup";

function surface() {
  if (popups) {
    return (
      <>
        <Previews core={tauriPreviewCore} />
        <Menu core={tauriMenuCore} />
        <Flyout core={tauriFlyoutCore} />
      </>
    );
  }
  return <Dock core={tauriCore} probe={probe} />;
}

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(<StrictMode>{surface()}</StrictMode>);
}
