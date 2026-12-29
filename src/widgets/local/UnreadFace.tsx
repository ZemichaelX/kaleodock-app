import type { WidgetSize } from "../../ipc/bindings";
import type { KeptList } from "./core";
import type { GlyphName } from "./Glyph";
import { Head } from "./parts";

/** What can't be read, and what the user gets back by starting the app again. */
const WORDS: Readonly<Record<KeptList, readonly [string, string]>> = {
  pins: ["Can't read your pinned files right now.", "Quit Kaleo Dock and start it again to see them."],
  usage: ["Can't read your screen time right now.", "Quit Kaleo Dock and start it again to see it. Until then nothing is counted."],
  games: ["Can't read your game times right now.", "Quit Kaleo Dock and start it again to see them. Until then no time is kept."],
  played: ["Can't read what you played right now.", "Quit Kaleo Dock and start it again to see it."],
  exports: ["Can't read your folders right now.", "Quit Kaleo Dock and start it again to watch them."],
  reference: ["Can't read your reference image right now.", "Quit Kaleo Dock and start it again to see it."],
};

export function UnreadWords({ list, size }: { list: KeptList; size: WidgetSize }) {
  const [what, then] = WORDS[list];
  return (
    <span className="kd-w-label kl-say" role="status">
      {size === "S" ? what : `${what} ${then}`}
    </span>
  );
}

/** In place of the widget: no empty list, and no button that would start a new one. */
export function Unread({ list, size, icon, title }: { list: KeptList; size: WidgetSize; icon: GlyphName; title: string }) {
  return (
    <div className="kl" data-size={size}>
      <Head icon={icon} title={title} />
      <UnreadWords list={list} size={size} />
    </div>
  );
}
