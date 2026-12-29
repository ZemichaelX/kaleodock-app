import { fold } from "../language/fold";

/** One tile of the panel: an app the search knows, or a widget with a dock tile. */
export interface EditTile {
  /** The app's id, or the widget's kind. */
  id: string;
  name: string;
  inDock: boolean;
}

/**
 * The tiles whose name has every word of `query` in it. Those where each
 * begins a word of the name come first; both parts keep the order given.
 */
export function matching<Tile extends EditTile>(tiles: readonly Tile[], query: string): Tile[] {
  const typed = fold(query).split(/\s+/).filter(Boolean);
  const begins: Tile[] = [];
  const inside: Tile[] = [];
  for (const tile of tiles) {
    const name = fold(tile.name);
    if (!typed.every((word) => name.includes(word))) continue;
    const words = name.split(/[^\p{L}\p{N}]+/u);
    const starts = typed.every((word) => name.startsWith(word) || words.some((one) => one.startsWith(word)));
    (starts ? begins : inside).push(tile);
  }
  return [...begins, ...inside];
}

/** `tiles` with those of `first` before the rest, as they stand there; the rest keep their order. */
export function firstOf<Tile extends EditTile>(tiles: readonly Tile[], first: readonly string[]): [Tile[], Tile[]] {
  const front = first.flatMap((id) => tiles.filter((tile) => tile.id === id));
  return [front, tiles.filter((tile) => !first.includes(tile.id))];
}
