// The shortcuts Ruler and Reference image have (Figma 261:26861).
import { useEffect, useState } from "react";
import type { Store } from "./store";
import { useStore } from "./store";

/** Whether the user switched it on: one answer for every widget of a kind. Off at first, because Word and some keyboards use these keys too. */
const shortcutStore: Store<boolean> = {
  prefix: "kd.shortcut",
  fresh: () => false,
  read: (value) => (typeof value === "boolean" ? value : null),
};

const KINDS = { ruler: { id: 1, keys: "Ctrl + Alt + M" }, reference: { id: 2, keys: "Ctrl + Alt + R" } };

type Arm = (on: boolean) => Promise<boolean>;

/** How many widgets hold each, and what was asked last: the core hears one thing after the other. */
const held = new Map<Arm, number>();
let asked: Promise<unknown> = Promise.resolve();

function ask(arm: Arm, on: boolean): Promise<boolean> {
  const answer = asked.then(() => arm(on));
  asked = answer.catch(() => undefined);
  return answer;
}

/** Holds the shortcut while the widget is there; whether it works, null until that is known. */
function useHeld(arm: Arm | undefined, on: boolean): boolean | null {
  const [works, setWorks] = useState<boolean | null>(null);
  useEffect(() => {
    if (!arm) return undefined;
    let gone = false;
    held.set(arm, (held.get(arm) ?? 0) + 1);
    void ask(arm, on).then((does) => {
      if (!gone) setWorks(does);
    });
    return () => {
      gone = true;
      const left = (held.get(arm) ?? 1) - 1;
      if (left > 0) {
        held.set(arm, left);
        return;
      }
      held.delete(arm);
      // Not when the same widget takes it again at once.
      queueMicrotask(() => {
        if (!held.has(arm)) void ask(arm, false);
      });
    };
  }, [arm, on]);
  return works;
}

/** The key cap: it says the shortcut and a press switches it on or off. */
export function Shortcut({ kind, arm }: { kind: keyof typeof KINDS; arm: Arm | undefined }) {
  const { id, keys } = KINDS[kind];
  const [on, change] = useStore(shortcutStore, id, undefined);
  const works = useHeld(arm, on);
  // Another program has it, or a keyboard types a letter with it.
  const taken = on && works === false;
  return (
    <button
      type="button"
      className="kl-plain kl-keycap kl-shortcut"
      aria-pressed={on}
      aria-label={`Shortcut ${keys}`}
      title={taken ? `${keys} is already used by another app or your keyboard` : on ? "Press to switch the shortcut off" : `Press to switch ${keys} on`}
      onClick={() => {
        change((was) => !was);
      }}
    >
      <span className="kd-w-caption">{taken ? "Shortcut in use" : on ? keys : "Shortcut off"}</span>
    </button>
  );
}
