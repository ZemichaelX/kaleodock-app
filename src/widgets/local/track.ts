// Where the track that plays is, and a way to move it (Mini player).
import type { NowPlayingView } from "../../ipc/bindings";
import type { LocalCore } from "./core";
import { useAsked } from "./useAsked";
import { useHeard } from "./useHeard";

export const usePlaying = (core: Pick<LocalCore, "playing">, fixed: NowPlayingView | null | undefined) => useHeard(core.playing, fixed);

/**
 * The view, moved at once when the user asks, and `seek`. The app that
 * plays tells its new place a moment later, which takes over; one that
 * can't be moved puts the bar back.
 */
export function useSeek(core: Pick<LocalCore, "seek">, reading: NowPlayingView | null): [NowPlayingView | null, (ms: number) => void] {
  const [view, ask] = useAsked(reading);
  return [
    view,
    (ms) => {
      if (!view || !core.seek) return;
      ask({ ...view, positionMs: ms, sampledMs: Date.now() });
      void core.seek(ms).then((taken) => {
        if (!taken) ask(view);
      });
    },
  ];
}
