// Windows' transparency effects: off, every surface on the page is drawn
// solid (styles/glass.css, `[data-solid]`). The core answers once as the
// page starts, then says whenever the setting changes, so what is on
// screen switches at once.

/** Where the setting comes from: the core, or a fake in tests. */
export interface SolidSource {
  getSolid: () => Promise<boolean>;
  onSolid: (listener: (solid: boolean) => void) => Promise<() => void>;
}

/**
 * Keeps `data-solid` on `root` in step with the setting. Listens first and
 * then asks, so a switch while the page starts is never missed; a switch
 * heard before the answer arrives wins over it, as the newer.
 */
export async function followSolid(source: SolidSource, root: HTMLElement = document.documentElement): Promise<void> {
  const seen = { event: false };
  const apply = (solid: boolean) => {
    root.toggleAttribute("data-solid", solid);
  };
  await source.onSolid((solid) => {
    seen.event = true;
    apply(solid);
  });
  const answer = await source.getSolid();
  if (!seen.event) apply(answer);
}
