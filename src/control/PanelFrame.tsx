import type { CSSProperties, ReactNode } from "react";
import type { PanelFrame as Frame } from "../ipc/core";
import "./PanelFrame.css";

const px = (value: number) => `${String(value)}px`;

/**
 * An open panel's window, as the core made it (src-tauri/src/panel.rs): it
 * takes the room beside the dock and stays still, and the card stands in it
 * at its edge at the dock. Sized by what the core says, not by the page's
 * own height: that follows the window a frame or two late.
 *
 * Without a frame (a page by itself) the card is placed by its own styles.
 */
export function PanelFrame({ frame, children }: { frame: Frame | null | undefined; children: ReactNode }) {
  if (!frame) return children;
  const scale = window.devicePixelRatio || 1;
  const style = {
    height: px(frame.height / scale),
    "--panel-foot": px(frame.foot / scale),
  } as CSSProperties;
  return (
    <div className="cc-frame" style={style}>
      {children}
    </div>
  );
}
