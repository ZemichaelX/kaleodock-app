import { useEffect, useMemo, useRef } from "react";
import type { DockAppInfo, DockCore } from "../ipc/core";

/** How long the pointer rests on an app before its previews open. */
export const PREVIEW_DWELL_MS = 400;

export interface PreviewTrigger {
  /** The pointer arrived on an app's slot. */
  enter: (app: DockAppInfo, slot: Element) => void;
  /** The pointer left the slot (the core waits a moment before closing). */
  leave: () => void;
  /** A click or menu: no previews now. */
  dismiss: () => void;
}

/**
 * Opens window previews after the pointer rests on a running app. Once
 * they are open, moving to another running app switches at once.
 */
export function usePreviewTrigger(core: DockCore): PreviewTrigger {
  const timer = useRef<number | undefined>(undefined);
  const open = useRef(false);
  useEffect(
    () => () => {
      window.clearTimeout(timer.current);
    },
    [],
  );
  return useMemo(() => {
    const cancel = () => {
      window.clearTimeout(timer.current);
      timer.current = undefined;
    };
    const show = (key: string, slot: Element) => {
      open.current = true;
      // The core works in physical pixels of the dock window.
      const box = slot.getBoundingClientRect();
      const px = (css: number) => Math.round(css * window.devicePixelRatio);
      void core.showPreview(key, {
        x: px(box.left),
        y: px(box.top),
        width: px(box.right) - px(box.left),
        height: px(box.bottom) - px(box.top),
      });
    };
    const dismiss = () => {
      cancel();
      if (open.current) {
        open.current = false;
        void core.hidePreview();
      }
    };
    return {
      enter: (app, slot) => {
        cancel();
        if (app.windows.length === 0) {
          dismiss();
        } else if (open.current) {
          show(app.key, slot);
        } else {
          timer.current = window.setTimeout(() => {
            show(app.key, slot);
          }, PREVIEW_DWELL_MS);
        }
      },
      leave: () => {
        cancel();
        if (open.current) void core.hidePreview();
      },
      dismiss,
    };
  }, [core]);
}
