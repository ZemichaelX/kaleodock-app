const MAX_US = 0xffff_ffff;

/**
 * Calls `report` with the microseconds from `start` (an event's timeStamp)
 * to the frame after the next one: the first frame that shows what the event
 * changed has been handed to the compositor by then. Returns a cancel.
 */
export function timeFirstFrame(
  start: number,
  report: (latencyUs: number) => void,
): () => void {
  let second = 0;
  const first = requestAnimationFrame(() => {
    second = requestAnimationFrame(() => {
      const us = Math.round((performance.now() - start) * 1000);
      report(Math.min(Math.max(us, 0), MAX_US));
    });
  });
  return () => {
    cancelAnimationFrame(first);
    cancelAnimationFrame(second);
  };
}
