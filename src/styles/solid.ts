// Windows' transparency effects: off, every surface on the page is drawn
// solid: Figma's Surface mode Solid, `data-surface="solid"` (styles/glass.css). The core answers once as the
// page starts, then says whenever the setting changes, so what is on
// screen switches at once.

/** Where the setting comes from: the core, or a fake in tests. */
export interface SolidSource {
  getSolid: () => Promise<boolean>;
  onSolid: (listener: (solid: boolean) => void) => Promise<() => void>;
}

/**
 * Keeps `data-surface="solid"` on `root` in step with the setting. Listens first and
 * then asks, so a switch while the page starts is never missed; a switch
 * heard before the answer arrives wins over it, as the newer.
 */
export async function followSolid(source: SolidSource, root: HTMLElement = document.documentElement): Promise<void> {
  const seen = { event: false };
  const apply = (solid: boolean) => {
    if (solid) root.setAttribute("data-surface", "solid");
    else root.removeAttribute("data-surface");
  };
  await source.onSolid((solid) => {
    seen.event = true;
    apply(solid);
  });
  const answer = await source.getSolid();
  if (!seen.event) apply(answer);
}
