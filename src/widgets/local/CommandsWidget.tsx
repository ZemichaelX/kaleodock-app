import { useState } from "react";
import type { WidgetSize } from "../../ipc/bindings";
import type { LocalCore } from "./core";
import type { Command, CommandCore, CommandKey } from "./commands";
import { NO_MIC, ALL_COMMANDS, MOST, commandLabel, commandOf, commandStore, findCommands, useCommands } from "./commands";
import { Glyph } from "./Glyph";
import { ChipButton, Head, TextButton } from "./parts";
import { useStore } from "./store";
import { Ticks } from "./Ticks";

interface CommandsWidgetProps {
  id: number;
  size: WidgetSize;
  core: CommandCore & Pick<LocalCore, "takeKeyboard">;
  /** For tests and the design shots. */
  picked?: readonly CommandKey[];
  said?: { key: CommandKey; words: "ask" | "Done" };
  choosing?: boolean;
}

/**
 * Commands (Figma 471:46440): one-click actions, all of them built in. The
 * user picks which ones stand here; the field finds any of them by name
 * and never runs what is typed.
 */
export function CommandsWidget({ id, size, core, picked: fixed, said, choosing: chosen }: CommandsWidgetProps) {
  const [picked, change] = useStore(commandStore, id, fixed);
  const [choosing, setChoosing] = useState(chosen ?? false);
  const [query, setQuery] = useState("");
  const asked = query.trim();
  const shown = asked === "" ? picked.map(commandOf) : findCommands(asked).slice(0, MOST);
  const { state, press } = useCommands(
    core,
    shown.map(({ key }) => key),
    said && { said },
  );

  if (choosing) {
    return (
      <div className="kl" data-size={size}>
        <Ticks
          icon="apps"
          title={size === "S" ? "Choose" : "Choose commands"}
          rows={ALL_COMMANDS.map(({ key, name, icon }) => ({ key, name, on: picked.includes(key), full: picked.length >= MOST, picture: <Glyph name={icon} /> }))}
          empty=""
          takeKeyboard={core.takeKeyboard}
          onPress={(key, on) => {
            change((was) => (on ? was.filter((one) => one !== key) : [...was, key as CommandKey].slice(0, MOST)));
          }}
          onDone={() => {
            setChoosing(false);
          }}
        />
      </div>
    );
  }

  const choose = () => {
    setChoosing(true);
  };
  const tile = (command: Command) => {
    const now = state(command.key);
    const label = commandLabel(command, now);
    const name = now.missing ? NO_MIC.words : now.asks ? "Empty the Recycle Bin for good? Press again" : now.said ? `${command.name}. ${now.said}` : command.name;
    return (
      <button
        key={command.key}
        type="button"
        className="kl-plain kl-launch"
        aria-label={name}
        aria-pressed={now.on || undefined}
        title={now.missing ? NO_MIC.words : now.asks ? "Press again to empty the Recycle Bin for good" : `${command.name}. ${command.words}`}
        data-asks={now.asks ? "" : undefined}
        disabled={now.missing}
        onClick={() => {
          void press(command.key);
        }}
      >
        <span className="kl-launch-tile">
          {now.asks && size !== "L" ? <span className="kd-w-label">Sure?</span> : <Glyph name={now.said === "Done" ? "check" : now.said ? "close" : command.icon} size={20} />}
        </span>
        {size === "L" ? <span className="kd-w-caption kl-cut">{label}</span> : null}
      </button>
    );
  };
  const grid =
    shown.length === 0 ? (
      <span className="kd-w-label kl-say">{asked === "" ? "Add the ones you want here." : "No command by that name."}</span>
    ) : (
      <span className="kl-launches">{shown.slice(0, size === "S" ? 4 : MOST).map(tile)}</span>
    );

  if (size !== "L") {
    return (
      <div className="kl" data-size={size}>
        <Head icon="apps" title="Commands">
          <ChipButton icon="add" label="Choose commands" onClick={choose} />
        </Head>
        {grid}
      </div>
    );
  }
  const [first] = shown;
  return (
    <div className="kl kl-launcher-l" data-size="L">
      <Head icon="apps" title="Commands" />
      <div className="kl-finder">
        <label className="kl-search kl-find">
          <Glyph name="search" />
          <input
            className="kd-w-label"
            type="text"
            value={query}
            placeholder="Find a command"
            aria-label="Find a command"
            maxLength={40}
            spellCheck={false}
            onFocus={() => {
              core.takeKeyboard();
            }}
            onChange={(event) => {
              setQuery(event.target.value);
            }}
            onKeyDown={(event) => {
              if (event.key === "Escape") setQuery("");
              if (event.key === "Enter" && !event.nativeEvent.isComposing && asked !== "" && first) void press(first.key);
            }}
          />
        </label>
        {grid}
        <span className="kl-foot">
          <TextButton icon="add" wide onClick={choose}>
            Add command
          </TextButton>
        </span>
      </div>
    </div>
  );
}
