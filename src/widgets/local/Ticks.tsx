import { useEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { fold } from "../../language/fold";
import { Glyph } from "./Glyph";
import type { GlyphName } from "./Glyph";
import { ChipButton, Head } from "./parts";

export interface Tick {
  key: string;
  name: string;
  on: boolean;
  /** Its place is gone: there are as many as fit. */
  full?: boolean;
  picture: ReactNode;
}

/**
 * What a widget shows, ticked in a list: Quick launcher's apps and
 * Commands' actions. The ticked ones stand first as the list opens, and
 * stay where they are while it is changed.
 */
export function Ticks({
  icon,
  title,
  find,
  rows,
  empty,
  takeKeyboard,
  onPress,
  onDone,
}: {
  icon: GlyphName;
  title: string;
  /** What the field above a long list says; none for a short one. */
  find?: string;
  rows: readonly Tick[];
  /** What stands there while the list is read. */
  empty: string;
  takeKeyboard: () => void;
  onPress: (key: string, on: boolean) => void;
  onDone: () => void;
}) {
  const [query, setQuery] = useState("");
  const field = useRef<HTMLInputElement>(null);
  const [first] = useState(() => new Set(rows.filter(({ on }) => on).map(({ key }) => key)));
  useEffect(() => {
    takeKeyboard();
    field.current?.focus();
  }, [takeKeyboard]);
  const asked = fold(query.trim());
  const fits = rows.filter(({ name }) => fold(name).includes(asked));
  const shown = [...fits.filter(({ key }) => first.has(key)), ...fits.filter(({ key }) => !first.has(key))];
  return (
    <div
      className="kl-pick kl-ticks"
      onKeyDown={(event) => {
        if (event.key === "Escape") onDone();
      }}
    >
      <Head icon={icon} title={title}>
        <ChipButton icon="check" accent label="Done" onClick={onDone} />
      </Head>
      {find === undefined ? null : (
        <label className="kl-search">
          <Glyph name="search" />
          <input
            ref={field}
            className="kd-w-label"
            type="text"
            value={query}
            placeholder={find}
            aria-label={find}
            spellCheck={false}
            onChange={(event) => {
              setQuery(event.target.value);
            }}
          />
        </label>
      )}
      <span className="kl-scroll" role="group" aria-label={title}>
        {shown.map(({ key, name, on, full, picture }) => (
          <button
            key={key}
            type="button"
            role="checkbox"
            className="kl-choice kl-tick kd-w-label"
            aria-checked={on}
            disabled={full && !on}
            title={name}
            onClick={() => {
              onPress(key, on);
            }}
          >
            {picture}
            <span className="kl-choice-name">{name}</span>
            <Glyph name={on ? "checkbox" : "checkbox-blank"} />
          </button>
        ))}
        {shown.length === 0 ? <span className="kd-w-label kl-say">{rows.length === 0 ? empty : "Nothing found"}</span> : null}
      </span>
    </div>
  );
}
