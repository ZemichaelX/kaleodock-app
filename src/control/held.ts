/** On a panel's card while it is held at its old size (panelSize.ts). */
export const HELD = "data-held";

/**
 * Runs `run` at the next frame in which the panel around `element` rests:
 * while it is held nothing in it has the size it will keep. Returns how to call
 * it off.
 */
export function whenAtRest(element: Element, run: () => void): () => void {
  let frame = 0;
  const look = () => {
    if (element.closest(`[${HELD}]`)) frame = requestAnimationFrame(look);
    else run();
  };
  frame = requestAnimationFrame(look);
  return () => {
    cancelAnimationFrame(frame);
  };
}
