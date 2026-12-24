import { useEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { Icon } from "../../design/Icon";
import type { IconName } from "../../design/icons";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import type { FeedsCore } from "./feeds";
import { MOST_FEEDS, follow } from "./feeds";
import type { Following, Section } from "./feeds";

export interface FeedProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  core: FeedsCore;
  takeKeyboard: () => void;
  /** For tests and the design shots. */
  now?: number | undefined;
}

/** Before anything is followed or saved: the Connect card's layout (478:30087). */
export function Start({
  size,
  icon,
  head,
  title,
  words,
  button,
  onStart,
}: {
  size: WidgetSize;
  icon: IconName;
  head: string;
  /** L only, over the words. */
  title: string;
  /** At S, and at M and L. */
  words: readonly [string, string];
  button: string;
  onStart: () => void;
}) {
  return (
    <div className="kd-on kd-on-connect" data-size={size}>
      <div className="kd-on-head">
        <Icon name={icon} size={16} />
        <span className="kd-w-label">{head}</span>
      </div>
      <div className="kd-on-say">
        {size === "L" && (
          <>
            <span className="kd-on-well">
              <Icon name={icon} size={20} />
            </span>
            <span className="kd-w-title">{title}</span>
          </>
        )}
        <span className="kd-w-body kd-on-quiet">{size === "S" ? words[0] : words[1]}</span>
      </div>
      <button type="button" className="kd-wbtn kd-w-title" data-primary="" onClick={onStart}>
        <Icon name="add" size={16} />
        {button}
      </button>
    </div>
  );
}

export interface Item {
  key: string;
  title: string;
  /** Under Narrator's and the pointer's eye: the address. */
  address: string;
  /** What is wrong with it. */
  note?: string | null | undefined;
}

/**
 * Behind the heading of the three: a field for an address, and what was
 * added so far, each with a button that takes it off.
 */
export function Editor({
  size,
  head,
  field,
  items,
  add,
  remove,
  onDone,
  takeKeyboard,
}: {
  size: WidgetSize;
  /** The heading, or Headlines' sections. */
  head: ReactNode;
  /** What goes in the field, for Narrator. */
  field: string;
  items: readonly Item[];
  /** Tries an address: what it added, or why it didn't. */
  add: (address: string) => Promise<{ added: string } | { wrong: string }>;
  remove: (key: string) => void;
  onDone: () => void;
  takeKeyboard: () => void;
}) {
  const [text, setText] = useState("");
  const [state, setState] = useState<{ busy: boolean; said: string; wrong: boolean }>({
    busy: false,
    said: "",
    wrong: false,
  });
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => {
    takeKeyboard();
    input.current?.focus();
  }, [takeKeyboard]);
  const ready = text.trim() !== "" && !state.busy;
  return (
    <form
      className="kd-on kd-on-editor"
      data-size={size}
      data-gap="8"
      onSubmit={(event) => {
        event.preventDefault();
        if (!ready) return;
        setState({ busy: true, said: "Looking at it", wrong: false });
        void add(text).then((result) => {
          if ("added" in result) setText("");
          setState(
            "added" in result
              ? { busy: false, said: `Added ${result.added}`, wrong: false }
              : { busy: false, said: result.wrong, wrong: true },
          );
        });
      }}
      onKeyDown={(event) => {
        if (event.key === "Escape") onDone();
      }}
    >
      <div className="kd-on-head">
        {head}
        <button type="button" className="kd-on-close" aria-label="Back" onClick={onDone}>
          <Icon name="close" size={16} />
        </button>
      </div>
      <label className="kd-agenda-field" data-failed={state.wrong ? "" : undefined}>
        {size !== "S" && <Icon name="link" size={16} />}
        <input
          ref={input}
          className="kd-w-label"
          type="text"
          inputMode="url"
          aria-label={field}
          placeholder={size === "S" ? "Paste address" : "Paste an address"}
          spellCheck={false}
          value={text}
          readOnly={state.busy}
          onChange={(event) => {
            setText(event.target.value);
            setState({ busy: false, said: "", wrong: false });
          }}
        />
        <button type="submit" className="kd-on-close kd-on-add" aria-label="Add" disabled={!ready}>
          <Icon name="add" size={16} />
        </button>
      </label>
      <span
        className="kd-w-caption kd-on-told"
        role="status"
        data-wrong={state.wrong ? "" : undefined}
        data-empty={state.said === "" ? "" : undefined}
      >
        {state.said}
      </span>
      {/* At S and M what was said takes the list's room until the next address. */}
      {(size === "L" || state.said === "") && (
        <ul className="kd-on-list kd-on-items">
          {items.map((item) => (
            <li key={item.key} className="kd-on-item" title={item.address}>
              <span className="kd-w-label kd-on-clip" dir="auto">{item.title}</span>
              {item.note && size !== "S" && <span className="kd-w-caption kd-on-quiet">{item.note}</span>}
              <button
                type="button"
                className="kd-on-close"
                aria-label={`Remove ${item.title}`}
                onClick={() => {
                  remove(item.key);
                }}
              >
                <Icon name="trash" size={16} />
              </button>
            </li>
          ))}
        </ul>
      )}
    </form>
  );
}

/** The feeds of RSS feed, or of one of Headlines' sections. */
export function FeedEditor({
  head,
  size,
  section,
  following,
  change,
  health,
  core,
  onDone,
  takeKeyboard,
}: {
  head: ReactNode;
  size: WidgetSize;
  section: Section;
  following: Following;
  change: (next: (now: Following) => Following) => void;
  /** How a feed is doing, by its address. */
  health: ReadonlyMap<string, string>;
  core: FeedsCore;
  onDone: () => void;
  takeKeyboard: () => void;
}) {
  const here = following.feeds.filter((feed) => feed.section === section);
  const add = async (address: string): Promise<{ added: string } | { wrong: string }> => {
    if (following.feeds.length >= MOST_FEEDS) return { wrong: `${String(MOST_FEEDS)} is the most. Remove one first.` };
    const found = await core.find(address).catch(() => ({ result: "notReached" }) as const);
    switch (found.result) {
      case "noAddress":
        return { wrong: "That is not a web address." };
      case "notReached":
        return { wrong: "Not reached. Check the address." };
      case "noFeed":
        return { wrong: "There is no feed on that page." };
      case "feed": {
        if (here.some((feed) => feed.url === found.url)) return { wrong: "You follow that one already." };
        change((now) => follow(now, found, section));
        return { added: found.title };
      }
    }
  };
  return (
    <Editor
      size={size}
      head={head}
      field="Address of a site or its feed"
      items={here.map(({ url, title }) => ({ key: url, title, address: url, note: health.get(url) }))}
      add={add}
      remove={(url) => {
        change((now) => ({
          ...now,
          feeds: now.feeds.filter((feed) => feed.url !== url || feed.section !== section),
        }));
      }}
      onDone={onDone}
      takeKeyboard={takeKeyboard}
    />
  );
}

/** What the editor writes beside a feed that didn't answer. */
export function troubles(feeds: readonly { url: string; health: string }[] | undefined): Map<string, string> {
  return new Map(
    (feeds ?? [])
      .filter(({ health }) => health !== "good")
      .map(({ url, health }) => [
        url,
        health === "offline" ? "Not reached" : health === "limited" ? "On hold" : "No answer",
      ]),
  );
}
