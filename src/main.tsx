import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { Dock } from "./dock/Dock";
import { tauriCore } from "./ipc/core";
import "./styles/tokens.css";
import "./styles/base.css";

// No browser menus anywhere: right-click is ours.
document.addEventListener("contextmenu", (event) => {
  event.preventDefault();
});

// The measurement build loads index.html?probe to time hover (see Dock).
const probe = new URLSearchParams(window.location.search).has("probe");

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      <Dock core={tauriCore} probe={probe} />
    </StrictMode>,
  );
}
