// The commands there are: all built in, none is typed.
import { useEffect, useState } from "react";
import { isFocusKey, running, load as loadFocus, save as saveFocus, start as startFocus } from "../focus";
import type { LocalCore } from "./core";
import type { IconName } from "../../design/icons";
import { fold } from "../../language/fold";
import { useQuiet } from "./quiet";
import { useReading } from "../useReading";
import { useAsked } from "./useAsked";
import { useVolume } from "./sound";
import type { Store } from "./store";
import { MINUTE } from "./when";

const FOCUS = 25 * MINUTE;

const COMMANDS = {
  bin: { name: "Empty bin", icon: "trash", words: "Asks before it deletes", also: "recycle delete trash" },
  lock: { name: "Lock PC", icon: "lock", words: "The lock screen", also: "computer screen" },
  dark: { name: "Dark mode", icon: "moon", words: "Dark or light, Windows and apps", also: "light theme" },
  explorer: { name: "Explorer", icon: "folder", words: "A File Explorer window", also: "file files" },
  forget: { name: "Clear copied", icon: "copy", words: "Empties the clipboard", also: "clipboard copy" },
  mic: { name: "Mute mic", icon: "microphone-off", words: "For every app", also: "microphone unmute" },
  sleep: { name: "Sleep", icon: "bed", words: "Puts the PC to sleep", also: "computer" },
  focus: { name: "Focus 25", icon: "target", words: "25 minutes without notifications", also: "timer pomodoro" },
  sound: { name: "Mute sound", icon: "volume-off", words: "The whole PC", also: "volume speaker unmute" },
  quiet: { name: "Do not disturb", icon: "bell-off", words: "On or off", also: "dnd notifications" },
  play: { name: "Play or pause", icon: "play", words: "What plays now", also: "music media" },
  downloads: { name: "Downloads", icon: "download", words: "Opens the folder", also: "folder files" },
} satisfies Record<string, { name: string; icon: IconName; words: string; also: string }>;

export type CommandKey = keyof typeof COMMANDS;

export interface Command {
  key: CommandKey;
  name: string;
  icon: IconName;
  words: string;
  /** Other words it is found by. */
  also: string;
}

export const commandOf = (key: CommandKey): Command => ({ key, ...COMMANDS[key] });
export const ALL_COMMANDS: readonly Command[] = (Object.keys(COMMANDS) as CommandKey[]).map(commandOf);

/**
 * The commands `query` finds: each of its words starts a word of the
 * command's name, or of the other words for it. Those whose name starts
 * with it come first.
 */
export function findCommands(query: string): readonly Command[] {
  const words = (text: string) => fold(text).split(/\s+/).filter((word) => word !== "");
  const asked = words(query);
  if (asked.length === 0) return [];
  const has = (text: string) => {
    const all = words(text);
    return asked.every((one) => all.some((word) => word.startsWith(one)));
  };
  const named = ALL_COMMANDS.filter(({ name }) => has(name));
  return [...named, ...ALL_COMMANDS.filter((one) => !named.includes(one) && has(`${one.name} ${one.also}`))];
}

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
  /** What it is for isn't on this PC. */
  missing?: boolean;
}

/** What came of a press: it asks first, Windows took it, or didn't. */
export type Outcome = "asks" | "done" | "failed";

interface Said {
  key: CommandKey;
  words: "ask" | "Done" | "Couldn’t";
}

export type CommandCore = Pick<LocalCore, "oneShot" | "emptyBin" | "mic" | "theme" | "quiet" | "readQuietUntil" | "setQuietUntil" | "volume"> & {
  files?: Pick<NonNullable<LocalCore["files"]>, "openFolder">;
  playing?: Pick<NonNullable<LocalCore["playing"]>, "press">;
};

const nothing = () => Promise.resolve(null);
const both = () => null;

/** The commands' states, and a press on one; `shown` are the ones to keep an eye on. */
export function useCommands(core: CommandCore, shown: readonly CommandKey[], fixed: { said: Said } | undefined): { state: (key: CommandKey) => CommandState; press: (key: CommandKey) => Promise<Outcome> } {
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
  const press = async (key: CommandKey): Promise<Outcome> => {
    const say = (words: Said["words"]) => {
      setSaid({ key, words });
    };
    const failed = (): Outcome => {
      say("Couldn’t");
      return "failed";
    };
    switch (key) {
      case "bin":
        if (said?.key !== "bin" || said.words !== "ask") {
          say("ask");
          return "asks";
        }
        core.emptyBin?.();
        say("Done");
        return "done";
      case "lock":
      case "sleep":
      case "forget":
      case "explorer":
        if (!(await core.oneShot?.(key))) return failed();
        say("Done");
        return "done";
      case "dark":
        if (dark === null || !core.theme) return failed();
        askTheme({ dark: !dark });
        if (await core.theme.set(!dark)) return "done";
        askTheme({ dark });
        return failed();
      case "mic":
        if (muted === null) return failed();
        core.mic?.mute(!muted);
        askMic({ muted: !muted });
        return "done";
      case "sound":
        if (!level) return failed();
        mute(!level.muted);
        return "done";
      case "quiet":
        set(quiet?.on !== true);
        return "done";
      case "focus":
        if (focusing) set(false);
        else {
          setUntil(Date.now() + FOCUS);
          startTimer(Date.now());
        }
        return "done";
      case "play":
        core.playing?.press("playPause");
        return "done";
      case "downloads":
        core.files?.openFolder("downloads");
        return "done";
    }
  };
  return {
    state: (key) => ({
      on: on[key] === true,
      asks: said?.key === key && said.words === "ask",
      said: said?.key === key && said.words !== "ask" ? said.words : null,
      missing: key === "mic" && mic !== null && muted === null,
    }),
    press,
  };
}

/** The one command that needs something a PC may not have. */
export const NO_MIC = { name: "No mic", words: "This PC has no microphone." };

/** What a tile is called, for Narrator and as its caption at L. */
export function commandLabel({ name }: Command, { asks, said, missing }: CommandState): string {
  if (missing) return NO_MIC.name;
  if (asks) return "Sure?";
  return said ?? name;
}
