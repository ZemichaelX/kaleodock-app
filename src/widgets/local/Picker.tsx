import { useEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { Icon } from "../../design/Icon";

export interface Choice<T> {
  key: string;
  name: string;
  /** Told beside the name: the country, the time there. */
  detail: string;
  value: T;
}

/**
 * Search and pick, inside the widget (no Figma state; the Weather widget's
 * city search, for anything with a name). The list is on the PC.
 */
export function Picker<T>({
  placeholder,
  room,
  search,
  takeKeyboard,
  onPick,
  onCancel,
  children,
}: {
  placeholder: string;
  /** How many results the size has room for. */
  room: number;
  /** Keeps its identity between renders. */
  search: (query: string) => Promise<Choice<T>[]>;
  takeKeyboard: () => void;
  onPick: (value: T) => void;
  onCancel: () => void;
  /** More buttons beside Cancel. */
  children?: ReactNode;
}) {
  const [query, setQuery] = useState("");
  const [found, setFound] = useState<{ query: string; choices: Choice<T>[] }>({ query: "", choices: [] });
  const field = useRef<HTMLInputElement>(null);
  useEffect(() => {
    takeKeyboard();
    field.current?.focus();
  }, [takeKeyboard]);
  useEffect(() => {
    let live = true;
    const asked = query.trim();
    void (asked === "" ? Promise.resolve([]) : search(asked)).then((choices) => {
      if (live) setFound({ query: asked, choices });
    });
    return () => {
      live = false;
    };
  }, [search, query]);
  const nothing = query.trim() !== "" && found.query === query.trim() && found.choices.length === 0;
  return (
    <div
      className="kl-pick"
      onKeyDown={(event) => {
        if (event.key === "Escape") onCancel();
      }}
    >
      <label className="kl-search">
        <Icon name="search" size={16} />
        <input
          ref={field}
          className="kd-w-label"
          type="text"
          value={query}
          placeholder={placeholder}
          aria-label={placeholder}
          spellCheck={false}
          onChange={(event) => {
            setQuery(event.target.value);
          }}
          onKeyDown={(event) => {
            const first = found.choices[0];
            if (event.key === "Enter" && first) onPick(first.value);
          }}
        />
      </label>
      <span className="kl-found" role="list">
        {found.choices.slice(0, room).map((choice) => (
          <span key={choice.key} role="listitem">
            <button
              type="button"
              className="kl-choice kd-w-label"
              aria-label={[choice.name, choice.detail].filter(Boolean).join(", ")}
              onClick={() => {
                onPick(choice.value);
              }}
            >
              <span className="kl-choice-name">{choice.name}</span>
              <span className="kl-choice-detail">{choice.detail}</span>
            </button>
          </span>
        ))}
        {nothing ? <span className="kd-w-label kl-quiet">Nothing found</span> : null}
      </span>
      <span className="kl-actions">
        <button type="button" className="kd-wbtn kd-w-title kl-small" onClick={onCancel}>
          Cancel
        </button>
        {children}
      </span>
    </div>
  );
}
