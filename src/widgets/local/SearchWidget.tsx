import { useState } from "react";
import type { WidgetSize } from "../../ipc/bindings";
import type { Found, LocalCore } from "./core";
import { Finder, FoundRow } from "./FoundList";
import { Glyph } from "./Glyph";
import { ChipButton, Head } from "./parts";
import type { Searches } from "./search";
import { ENGINES, nextEngine, opened, searchStore } from "./search";
import { useStore } from "./store";

interface SearchWidgetProps {
  id: number;
  size: WidgetSize;
  core: Pick<LocalCore, "find" | "apps" | "takeKeyboard">;
  /** For tests and the design shots. */
  searches?: Searches;
  fixed?: { query: string; found: Found[] };
}

const ROOM = { S: 3, M: 3, L: "all" } as const;

/**
 * Search (Figma 213:2677): apps, the user's files by name and pages of
 * Windows Settings, and the web in the browser. It keeps the five things
 * opened last, on this PC, until it is removed.
 */
export function SearchWidget({ id, size, core, searches: fixedSearches, fixed }: SearchWidgetProps) {
  const [searches, change] = useStore(searchStore, id, fixedSearches);
  const [typing, setTyping] = useState(fixed !== undefined);
  const again = (found: Found) => {
    change((was) => opened(was, found));
  };
  const { recent, engine } = searches;
  const recents = (most: number) =>
    recent.slice(0, most).map((one) => (
      <FoundRow
        key={`${one.kind} ${one.id}`}
        core={core}
        row={one}
        active={false}
        small
        onPress={() => {
          core.find?.open(one);
          again(one);
        }}
      />
    ));

  if (size === "S" && !typing) {
    return (
      <div className="kl" data-size="S">
        <Head icon="search" title="Search" />
        <button
          type="button"
          className="kl-plain kl-find-big"
          aria-label="Search this PC"
          onClick={() => {
            setTyping(true);
          }}
        >
          <Glyph name="search" />
          <span className="kd-w-label kl-quiet">Search</span>
        </button>
        <span className="kl-foot kd-w-caption">Apps, files, settings</span>
      </div>
    );
  }

  const finder = (
    <Finder
      core={core}
      room={ROOM[size]}
      placeholder={size === "S" ? "Search" : "Search apps, files and settings"}
      engine={engine}
      autoFocus={size === "S"}
      onOpened={again}
      onLeave={() => {
        setTyping(false);
      }}
      fixed={fixed}
    >
      {size === "S" ? (
        <span className="kd-w-label kl-say">Type a name, then press Enter.</span>
      ) : recent.length === 0 ? (
        <span className="kd-w-label kl-say">What you open from here shows up below, on this PC only.</span>
      ) : size === "M" ? (
        <span className="kl-stack kl-gap-0 kl-found-part">{recents(3)}</span>
      ) : (
        <span className="kl-found-part">
          <span className="kl-between">
            <span className="kd-w-caption">Opened last</span>
            <button
              type="button"
              className="kl-plain"
              onClick={() => {
                change((was) => ({ ...was, recent: [] }));
              }}
            >
              <span className="kd-w-caption">Clear</span>
            </button>
          </span>
          {recents(5)}
        </span>
      )}
    </Finder>
  );
  if (size !== "L") {
    return (
      <div className="kl" data-size={size}>
        {finder}
      </div>
    );
  }
  return (
    <div className="kl kl-search-l" data-size="L">
      {finder}
      <span className="kl-foot kl-between">
        <span className="kl-note">
          <span className="kl-keycap kd-w-caption">Enter</span>
          <span className="kd-w-caption">to open</span>
        </span>
        <ChipButton
          icon="globe"
          label={`The web with ${ENGINES[engine]}. Change to ${ENGINES[nextEngine(engine)]}`}
          onClick={() => {
            change((was) => ({ ...was, engine: nextEngine(was.engine) }));
          }}
        >
          {ENGINES[engine]}
        </ChipButton>
      </span>
    </div>
  );
}
