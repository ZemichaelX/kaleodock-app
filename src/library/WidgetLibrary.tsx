import { useCallback, useEffect, useId, useRef, useState } from "react";
import { useCoreValue } from "../ipc/useCoreValue";
import { Button, PageHead, Segments } from "../settings/controls";
import { KitIcon } from "../settings/KitIcon";
import type { Filter } from "./catalogue";
import { noteOf, sections, whereabouts } from "./catalogue";
import type { LibraryCore, LibraryView, LibraryWidget, Place } from "./core";
import { Preview } from "./Preview";
import { Waiting } from "./Waiting";
import "./library.css";

const FILTERS: readonly { value: Filter; label: string }[] = [
  { value: "all", label: "All" },
  { value: "dock", label: "In the dock" },
  { value: "desktop", label: "On the desktop" },
];

const PLACES: readonly { value: Place; label: string }[] = [
  { value: "s", label: "S" },
  { value: "m", label: "M" },
  { value: "l", label: "L" },
  { value: "dock", label: "Dock" },
];

const NOTHING_OUT: Readonly<Record<Exclude<Filter, "all">, string>> = {
  dock: "No widgets in the dock",
  desktop: "No widgets on the desktop",
};

interface LibraryProps {
  core: LibraryCore;
  /** Opened at a widget that waits for space, by id. */
  opensAt?: number | null;
  /** "Request a widget": an email to support. */
  onRequest: () => void;
}

/** Settings > Widgets (Figma 657:92455): find a widget, see it, add it. */
export function WidgetLibrary({
  core,
  opensAt = null,
  onRequest,
}: LibraryProps) {
  const view = useCoreValue(core.read, core.listen);
  const [filter, setFilter] = useState<Filter>("all");
  const [search, setSearch] = useState("");
  const [picked, setPicked] = useState<LibraryWidget | null>(null);
  // The card the keyboard goes back to after its widget's page.
  const [from, setFrom] = useState<string | null>(null);
  const [show, setShow] = useState(opensAt);
  const shown = useCallback(() => {
    setShow(null);
  }, []);
  const searchBox = useRef<HTMLInputElement>(null);
  const toSearch = useCallback(() => {
    searchBox.current?.focus();
  }, []);
  if (!view) return null;
  if (picked) {
    return (
      <WidgetPage
        core={core}
        view={view}
        widget={picked}
        onBack={() => {
          setFrom(picked.kind);
          setPicked(null);
        }}
      />
    );
  }
  const found = sections(view, filter, search);
  const typed = search.trim();
  // Always the last card (Figma 657:92309).
  const request = <RequestCard onRequest={onRequest} />;
  return (
    <>
      <PageHead
        title="Widgets"
        text="Pick a widget, then choose where it goes: the dock or the desktop."
      />
      <div className="kd-lib-tools">
        <label className="kd-lib-search">
          <KitIcon name="search" />
          <input
            ref={searchBox}
            type="search"
            aria-label="Search widgets"
            placeholder="Search widgets"
            spellCheck={false}
            value={search}
            onChange={(event) => {
              setSearch(event.target.value);
            }}
            onKeyDown={(event) => {
              // Esc clears the search first; the next one closes the window.
              if (event.key === "Escape" && search !== "") {
                event.stopPropagation();
                setSearch("");
              }
            }}
          />
        </label>
        <Segments
          label="Show"
          options={FILTERS}
          value={filter}
          onChange={setFilter}
        />
      </div>
      {filter === "all" && typed === "" && (
        <Waiting
          view={view}
          show={show}
          core={core}
          onShown={shown}
          onEmptied={toSearch}
        />
      )}
      {found.length === 0 && (
        <div className="kd-lib-none" role="status">
          <p className="kd-set-row-title">
            {typed !== ""
              ? `No widgets match “${typed}”`
              : filter !== "all" && NOTHING_OUT[filter]}
          </p>
          <p className="kd-set-caption">
            {typed !== ""
              ? "Try a shorter word, or a category like Time or System."
              : "Pick one under All."}
          </p>
        </div>
      )}
      {found.length === 0 && request}
      {found.map(({ category, widgets }, at) => (
        <section
          key={category}
          className="kd-lib-section"
          aria-label={category}
        >
          <h2 className="kd-set-row-title">{category}</h2>
          <ul className="kd-lib-grid">
            {widgets.map((widget) => (
              <li key={widget.kind}>
                <Preview
                  widget={widget}
                  place="s"
                  calendar={view.out.calendar}
                  searchCities={core.searchCities}
                  Face={core.Face}
                />
                <button
                  type="button"
                  className="kd-lib-pick"
                  aria-label={widget.name}
                  autoFocus={widget.kind === from}
                  onClick={() => {
                    setPicked(widget);
                  }}
                />
              </li>
            ))}
            {at === found.length - 1 && <li>{request}</li>}
          </ul>
        </section>
      ))}
    </>
  );
}

function RequestCard({ onRequest }: { onRequest: () => void }) {
  return (
    <button type="button" className="kd-lib-request" onClick={onRequest}>
      <span className="kd-lib-bulb">
        <KitIcon name="bulb" />
      </span>
      <span className="kd-set-row-title">Request a widget</span>
      <span className="kd-set-caption">Missing one you’d use? Tell us.</span>
    </button>
  );
}

/** What adding it does, or why it can't go there. */
function placeText(
  { name, docks }: LibraryWidget,
  place: Place,
  inDock: boolean,
): string {
  if (place !== "dock") return "It goes in the first free spot. Drag it anywhere.";
  if (!docks) return `${name} has no dock tile yet. S, M and L go on the desktop.`;
  return inDock
    ? "Right-click its tile to take it out."
    : "It stays on the desktop too.";
}

/** One widget: how it looks in each place, and the button that adds it. */
function WidgetPage({
  core,
  view,
  widget,
  onBack,
}: {
  core: LibraryCore;
  view: LibraryView;
  widget: LibraryWidget;
  onBack: () => void;
}) {
  const [place, setPlace] = useState<Place>("m");
  const textId = useId();
  const back = useRef<HTMLButtonElement>(null);
  const toBack = useCallback(() => {
    back.current?.focus();
  }, []);
  useEffect(toBack, [toBack]);
  const { kind, name, docks } = widget;
  const inDock = whereabouts(view).dock.has(kind);
  const onDesktop = view.out.items.filter((item) => item.kind === kind).length;
  const waiting = view.out.waiting.filter((item) => item.kind === kind).length;
  const counts = [
    onDesktop > 0 && `${String(onDesktop)} on the desktop`,
    inDock && "1 in the dock",
    waiting > 0 && `${String(waiting)} waiting for space`,
  ].filter(Boolean);
  const toDock = place === "dock";
  return (
    <>
      <button
        type="button"
        className="kd-lib-back"
        ref={back}
        onClick={onBack}
      >
        <KitIcon name="back" />
        All widgets
      </button>
      <PageHead title={name} text={noteOf(kind) ?? ""} />
      <div className="kd-lib-stage">
        {toDock && !docks ? (
          <p className="kd-set-caption">No dock tile yet</p>
        ) : (
          <Preview
            widget={widget}
            place={place}
            calendar={view.out.calendar}
            searchCities={core.searchCities}
            Face={core.Face}
          />
        )}
      </div>
      <div className="kd-lib-add">
        <Segments
          label="Where it goes"
          options={PLACES}
          value={place}
          onChange={setPlace}
        />
        <p className="kd-set-caption" id={textId}>
          {placeText(widget, place, inDock)}
        </p>
        <Button
          primary
          disabled={toDock && !docks}
          off={toDock && inDock}
          describedby={textId}
          onClick={() => {
            core.add(kind, place);
          }}
        >
          {toDock ? "Add to the dock" : "Add to the desktop"}
        </Button>
      </div>
      <p className="kd-set-caption" role="status">
        {counts.join(", ")}
      </p>
      <Waiting view={view} only={kind} core={core} onEmptied={toBack} />
    </>
  );
}
