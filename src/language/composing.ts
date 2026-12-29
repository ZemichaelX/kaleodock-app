// A Japanese, Chinese or Korean keyboard puts a word together before it is
// in the field. Until then its keys are the keyboard's own: Enter takes the
// word, the arrows go through its choices and Escape drops it.

/**
 * Keeps the keys of an unfinished word from everything on this page. The
 * keyboard and the field still have them.
 */
export function keepComposing(page: Window): () => void {
  const onKey = (event: KeyboardEvent) => {
    if (event.isComposing) event.stopImmediatePropagation();
  };
  // Before any other listener, whatever it is on.
  page.addEventListener("keydown", onKey, true);
  return () => {
    page.removeEventListener("keydown", onKey, true);
  };
}
