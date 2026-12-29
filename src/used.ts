// Tells the core that the user is using this page. Every page goes to
// WebView2's Low memory target once none has been used for a while
// (src-tauri/src/memory.rs); what is touched after that stays in memory
// until the next time, so each use has to be known.

/** At most one word to the core in this time, however much is done. */
const TELL_EVERY = 2_000;

/**
 * Calls `tell` at the first key, press, wheel turn or pointer move, and
 * again each `TELL_EVERY` ms while more come. Without them nothing runs.
 * `pointer: false` for the dock, which says itself when the pointer comes
 * and goes.
 */
export function tellUsed(page: Window, tell: () => void, { pointer = true } = {}): () => void {
  let resting: number | undefined;
  let more = false;
  const note = () => {
    if (resting !== undefined) {
      more = true;
      return;
    }
    tell();
    resting = page.setTimeout(() => {
      resting = undefined;
      if (more) {
        more = false;
        note();
      }
    }, TELL_EVERY);
  };
  // A page that changes under a still pointer is not used by it.
  let at: { x: number; y: number } | undefined;
  const onMove = (event: PointerEvent) => {
    if (at?.x === event.screenX && at.y === event.screenY) return;
    at = { x: event.screenX, y: event.screenY };
    note();
  };
  const quiet = { capture: true, passive: true };
  page.addEventListener("keydown", note, quiet);
  if (pointer) {
    page.addEventListener("pointerdown", note, quiet);
    page.addEventListener("wheel", note, quiet);
    page.addEventListener("pointermove", onMove, quiet);
  }
  return () => {
    page.clearTimeout(resting);
    page.removeEventListener("keydown", note, quiet);
    page.removeEventListener("pointerdown", note, quiet);
    page.removeEventListener("wheel", note, quiet);
    page.removeEventListener("pointermove", onMove, quiet);
  };
}
