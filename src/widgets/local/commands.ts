// The commands there are: all built in, none is typed.
import { useEffect, useState } from "react";
import { isFocusKey, running, load as loadFocus, save as saveFocus, start as startFocus } from "../focus";
import type { LocalCore } from "./core";
import type { GlyphName } from "./Glyph";
import { useQuiet } from "./quiet";
import { useReading } from "../useReading";
import { useAsked } from "./useAsked";
import { useVolume } from "./sound";
import type { Store } from "./store";
import { MINUTE } from "./when";

const FOCUS = 25 * MINUTE;

const COMMANDS = {
  bin: { name: "Empty bin", icon: "trash", words: "Asks before it deletes" },
  lock: { name: "Lock PC", icon: "lock", words: "The lock screen" },
  dark: { name: "Dark mode", icon: "moon", words: "Dark or light, Windows and apps" },
  explorer: { name: "Explorer", icon: "folder", words: "A File Explorer window" },
  forget: { name: "Clear copied", icon: "copy", words: "Empties the clipboard" },
  mic: { name: "Mute mic", icon: "microphone-off", words: "For every app" },
  sleep: { name: "Sleep", icon: "bed", words: "Puts the PC to sleep" },
  focus: { name: "Focus 25", icon: "target", words: "25 minutes without notifications" },
  sound: { name: "Mute sound", icon: "volume-off", words: "The whole PC" },
  quiet: { name: "Do not disturb", icon: "bell-off", words: "On or off" },
  play: { name: "Play or pause", icon: "play", words: "What plays now" },
  downloads: { name: "Downloads", icon: "download", words: "Opens the folder" },
} satisfies Record<string, { name: string; icon: GlyphName; words: string }>;

export type CommandKey = keyof typeof COMMANDS;

export interface Command {
  key: CommandKey;
  name: string;
  icon: GlyphName;
  words: string;
}

export const commandOf = (key: CommandKey): Command => ({ key, ...COMMANDS[key] });
export const ALL_COMMANDS: readonly Command[] = (Object.keys(COMMANDS) as CommandKey[]).map(commandOf);

/** Two rows of four. */
export const MOST = 8;

export const commandStore: Store<readonly CommandKey[]> = {
  prefix: "kd.commands",
  fresh: () => ["bin", "lock", "dark", "explorer", "forget", "mic", "sleep", "focus"],
  read: (value) => (Array.isArray(value) ? [...new Set(value.filter((one): one is CommandKey => typeof one === "string" && Object.hasOwn(COMMANDS, one)))].slice(0, MOST) : null),
};

/** Starts the Focus timer if one is out, in every window that shows it. */
function startTimer(now: number): void {
  const key = Object.keys(window.localStorage).find(isFocusKey);
  const id = Number(key?.split(".").at(-1));
  if (key === undefined || !Number.isInteger(id)) return;
  const was = loadFocus(id, now);
  if (running(was) || was.phase !== "focus") return;
  saveFocus(id, startFocus(was, now));
  // The browser tells only the other windows.
  window.dispatchEvent(new StorageEvent("storage", { key }));
}

/** How long a tile says what came of a press, and how long a question waits. */
const SAID = 2_000;
const ASKS = 4_000;

/** `on`, `asks` and `done` for one command. */
export interface CommandState {
  /** A switch that is on. */
  on: boolean;
  /** The next press does it. */
  asks: boolean;
  said: "Done" | "Couldn’t" | null;
}

interface Said {
  key: CommandKey;
  words: "ask" | "Done" | "Couldn’t";
}

export type CommandCore = Pick<LocalCore, "oneShot" | "emptyBin" | "mic" | "theme" | "files" | "playing" | "quiet" | "readQuietUntil" | "setQuietUntil" | "volume">;

const nothing = () => Promise.resolve(null);
const both = () => null;

/** The commands' states, and a press on one; `shown` are the ones to keep an eye on. */
export function useCommands(core: CommandCore, shown: readonly CommandKey[], fixed: { said: Said } | undefined): { state: (key: CommandKey) => CommandState; press: (key: CommandKey) => void } {
  const [last, setSaid] = useState<Said | null>(null);
  const said = fixed ? fixed.said : last;
  const [mic, askMic] = useAsked(useReading(shown.includes("mic") && core.mic ? core.mic.read : nothing, null, both, undefined));
  const muted = mic?.muted ?? null;
  const [theme, askTheme] = useAsked(useReading(shown.includes("dark") && core.theme ? core.theme.read : nothing, null, both, undefined));
  const dark = theme?.dark ?? null;
  const { level, mute } = useVolume(core, undefined);
  const { quiet, until, set, setUntil } = useQuiet(core, undefined, undefined);
  const focusing = until !== null && until.to - until.from <= FOCUS + MINUTE;
  useEffect(() => {
    if (last === null) return undefined;
    const timer = window.setTimeout(
      () => {
        setSaid(null);
      },
      last.words === "ask" ? ASKS : SAID,
    );
    return () => {
      window.clearTimeout(timer);
    };
  }, [last]);

  const on: Partial<Record<CommandKey, boolean>> = {
    mic: muted === true,
    dark: dark === true,
    sound: level?.muted === true,
    quiet: quiet?.on === true && !focusing,
    focus: focusing,
  };
  const press = (key: CommandKey) => {
    const say = (words: Said["words"]) => {
      setSaid({ key, words });
    };
    const once = (act: Parameters<NonNullable<CommandCore["oneShot"]>>[0]) => {
      void core.oneShot?.(act).then((done) => {
        say(done ? "Done" : "Couldn’t");
      });
    };
    switch (key) {
      case "bin":
        if (said?.key === "bin" && said.words === "ask") {
          core.emptyBin?.();
          say("Done");
        } else say("ask");
        break;
      case "lock":
      case "sleep":
      case "forget":
      case "explorer":
        once(key);
        break;
      case "dark":
        if (dark === null || !core.theme) say("Couldn’t");
        else {
          askTheme({ dark: !dark });
          void core.theme.set(!dark).then((done) => {
            if (done) return;
            askTheme({ dark });
            say("Couldn’t");
          });
        }
        break;
      case "mic":
        if (muted === null) say("Couldn’t");
        else {
          core.mic?.mute(!muted);
          askMic({ muted: !muted });
        }
        break;
      case "sound":
        if (level) mute(!level.muted);
        else say("Couldn’t");
        break;
      case "quiet":
        set(quiet?.on !== true);
        break;
      case "focus":
        if (focusing) set(false);
        else {
          setUntil(Date.now() + FOCUS);
          startTimer(Date.now());
        }
        break;
      case "play":
        core.playing?.press("playPause");
        break;
      case "downloads":
        core.files?.openFolder("downloads");
        break;
    }
  };
  return {
    state: (key) => ({
      on: on[key] === true,
      asks: said?.key === key && said.words === "ask",
      said: said?.key === key && said.words !== "ask" ? said.words : null,
    }),
    press,
  };
}

/** What a tile is called, for Narrator and as its caption at L. */
export function commandLabel({ name }: Command, { asks, said }: CommandState): string {
  if (asks) return "Sure?";
  return said ?? name;
}
