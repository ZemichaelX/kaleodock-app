// The Scene's accent on a page: Figma's Scene mode, `data-scene` on the
// root (styles/tokens.css). The core answers once as the page starts, then
// says whenever another Scene is on.
import { tokens } from "../design/tokens";
import type { ScenesSource } from "./core";

/**
 * Keeps `data-scene` on `root` in step with the Scene that is on. Listens
 * first and then asks, as `followSolid` does (styles/solid.ts).
 */
export async function followScene(source: ScenesSource, root: HTMLElement = document.documentElement): Promise<void> {
  const seen = { event: false };
  await source.listen((view) => {
    seen.event = true;
    root.dataset.scene = view.on ?? tokens.sceneDefault;
  });
  const answer = await source.read();
  if (!seen.event) root.dataset.scene = answer.on ?? tokens.sceneDefault;
}
