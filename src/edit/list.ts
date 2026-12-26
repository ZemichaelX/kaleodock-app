import { fold } from "../language/fold";

/** One tile of the panel: an app the search knows, or a widget with a dock tile. */
export interface EditTile {
  /** The app's id, or the widget's kind. */
  id: string;
  name: string;
  inDock: boolean;
}

/**
 * The order the panel opens with, which it keeps: those in the dock first,
 * as they stand there, then the rest by name. `order` is the ids in it.
 */
export function openingOrder(tiles: readonly EditTile[], dock: readonly string[]): string[] {
  const at = (id: string) => {
    const found = dock.indexOf(id);
    return found < 0 ? dock.length : found;
  };
  return [...tiles]
    .sort((a, b) => at(a.id) - at(b.id) || a.name.localeCompare(b.name, undefined, { sensitivity: "base", numeric: true }))
    .map((tile) => tile.id);
}

/** The tiles in the order the panel opened with; one that has come since goes last. */
export function inOrder<Tile extends EditTile>(tiles: readonly Tile[], order: readonly string[]): Tile[] {
  const at = (id: string) => {
    const found = order.indexOf(id);
    return found < 0 ? order.length : found;
  };
  return [...tiles].sort((a, b) => at(a.id) - at(b.id));
}

/** The tiles whose name has every word of `query` in it. */
export function matching<Tile extends EditTile>(tiles: readonly Tile[], query: string): Tile[] {
  const words = fold(query).split(/\s+/).filter(Boolean);
  return tiles.filter((tile) => {
    const name = fold(tile.name);
    return words.every((word) => name.includes(word));
  });
}
