// Measurement surface for CI: an Island-sized glass pill, to price what a
// second web view window costs. Not part of the product UI.
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "../styles/tokens.css";
import "../styles/base.css";
import "../styles/forced.css";
import "./bench.css";

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      <div className="bench-surface" />
    </StrictMode>,
  );
}
