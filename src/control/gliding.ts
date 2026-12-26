/** On a panel's card while it glides to another size (panelSize.ts). */
export const GLIDING = "data-gliding";

/**
 * Runs `run` at the next frame in which the panel around `element` rests:
 * in a glide nothing in it has the size it will keep. Returns how to call
 * it off.
 */
export function whenAtRest(element: Element, run: () => void): () => void {
  let frame = 0;
  const look = () => {
    if (element.closest(`[${GLIDING}]`)) frame = requestAnimationFrame(look);
    else run();
  };
  frame = requestAnimationFrame(look);
  return () => {
    cancelAnimationFrame(frame);
  };
}
