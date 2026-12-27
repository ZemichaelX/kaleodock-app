/** A wait of the page, and how many without a frame say that none comes. */
const WAIT_MS = 400;
const WAITS = 5;

/**
 * Calls `say` once where the page is given no frame: a window that is hidden
 * may get none, and it shows only on this page's word (KD-600). Two seconds
 * at the least. Counted in waits, not by the time of day: a slow start keeps
 * the page busy, not without frames, and any frame begins the count again.
 * Returns a cancel.
 */
export function whenNoFrameComes(say: () => void): () => void {
  let waits = 0;
  let timer = 0;
  let frame = 0;
  const stop = () => {
    window.clearTimeout(timer);
    cancelAnimationFrame(frame);
  };
  const wait = () => {
    timer = window.setTimeout(() => {
      waits += 1;
      if (waits < WAITS) {
        wait();
        return;
      }
      stop();
      say();
    }, WAIT_MS);
  };
  const came = () => {
    window.clearTimeout(timer);
    waits = 0;
    wait();
    frame = requestAnimationFrame(came);
  };
  frame = requestAnimationFrame(came);
  wait();
  return stop;
}
