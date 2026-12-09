import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { Dock } from "./dock/Dock";
import { tauriCore, tauriPreviewCore } from "./ipc/core";
import { Previews } from "./preview/Previews";
import "./styles/tokens.css";
import "./styles/base.css";

// No browser menus anywhere: right-click is ours.
document.addEventListener("contextmenu", (event) => {
  event.preventDefault();
});

const query = new URLSearchParams(window.location.search);
// The measurement build loads index.html?probe to time hover (see Dock).
const probe = query.has("probe");
// The second window, made after start-up (src-tauri/src/preview.rs).
const previews = query.get("view") === "preview";

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      {previews ? <Previews core={tauriPreviewCore} /> : <Dock core={tauriCore} probe={probe} />}
    </StrictMode>,
  );
}
