// The page of scripts/readable.mjs: draws the faces the tests wrote down with
// the app's own styles, and reads what each text is drawn in and on.
import "@fontsource-variable/funnel-display";
import "@fontsource-variable/funnel-sans";
import "../styles/tokens.css";
import "../styles/base.css";
import "../styles/glass.css";
import "../tray/Tray.css";
import "../dock/Dock.css";
import "../dock/DockWidgets.css";
import "../widgets/widgets.css";
import "../widgets/local/local.css";
import "../widgets/local/tiles.css";
import "../widgets/online/online.css";
import "../widgets/online/tiles.css";
import "../menu/Menu.css";
import "../control/ControlCenter.css";
import "../clock/ClockFlyout.css";
import "../search/Search.css";
import "../tray/IconDrag.css";
import "../tray/HiddenIcons.css";
import "../flyout/Flyout.css";
import "../preview/Previews.css";
import "../settings/settings.css";
import "../library/library.css";
import "../wallpapers/wallpapers.css";
import { texts } from "./measure";
import type { Rgba, Text } from "./measure";

interface Face {
  place: "S" | "M" | "L" | "dock" | "popup";
  html: string;
  root?: string;
}

type Both = Pick<Text, "words" | "pictured" | "at"> & Record<"light" | "dark", { ink: Rgba; ground: Rgba }>;

declare global {
  interface Window {
    readable: { draw: (faces: readonly Face[], scene: string) => void; read: () => Both[][] };
  }
}

const still = document.createElement("style");
still.textContent = `
  html, body { overflow: auto; }
  * { pointer-events: auto !important; animation: none !important; transition: none !important; }
  .face { position: relative !important; float: left; margin: 8px; color: var(--kd-ink-primary); }
  .face.menu { width: 280px; }
  .face.previews { width: 900px; height: 300px; }
  /* All of a page of Settings, and not only what fits its window. */
  .face.kd-set { width: 960px; height: auto; }
  .face.kd-set * { overflow: visible !important; }
`;
document.head.append(still);

let drawn: HTMLElement[] = [];

function draw(faces: readonly Face[], scene: string) {
  document.documentElement.dataset.scene = scene;
  drawn = faces.map(({ place, html, root = "" }) => {
    const face = document.createElement("div");
    face.className = `face ${place === "dock" ? "tray" : place === "popup" ? root : "kd-widget kd-glass"}`;
    if (place === "popup") face.dataset.stage = "show";
    else if (place !== "dock") face.dataset.size = place;
    face.innerHTML = html;
    return face;
  });
  document.body.replaceChildren(...drawn);
}

/** Each face's texts, in both tones: the same texts, so in the same order. */
function read(): Both[][] {
  return drawn.map((face) => {
    face.scrollIntoView({ block: "center" });
    const inTone = (tone: "light" | "dark") => {
      face.dataset.tone = tone;
      return texts(face);
    };
    const dark = inTone("dark");
    return inTone("light").flatMap(({ words, pictured, at, ink, ground }, nth) => {
      const other = dark[nth];
      return other ? [{ words, pictured, at, light: { ink, ground }, dark: { ink: other.ink, ground: other.ground } }] : [];
    });
  });
}

window.readable = { draw, read };
