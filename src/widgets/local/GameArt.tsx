import type { LocalCore } from "./core";
import { useArt } from "./games";
import { Glyph } from "./Glyph";

/** A game's picture, its icon when it has none, or a gamepad. */
export function Art({ core, id, wide, high }: { core: Pick<LocalCore, "games">; id: string; wide: number; high: number }) {
  const art = useArt(core, id);
  if (art && !art.icon) return <img className="kl-cover kl-cover-s" src={art.url} alt="" width={wide} height={high} />;
  const px = Math.min(48, Math.round(high * 0.7));
  return (
    <span className="kl-cover kl-cover-s" style={{ width: wide, height: high }}>
      {art ? <img className="kl-app-icon" src={art.url} alt="" width={px} height={px} /> : <Glyph name="gamepad" size={high > 40 ? 20 : 16} />}
    </span>
  );
}
