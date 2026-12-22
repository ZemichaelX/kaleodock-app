import { useEffect } from "react";
import { alarmStore, answered } from "./alarms";
import type { AlarmAnswer, LocalCore, Ring } from "./core";
import { load, save } from "./store";

/**
 * Keeps the core told of the rings widget `id` has coming. Only the widget
 * on the desktop does (every widget has one), not its tile in the dock.
 */
export function useRings(id: number, rings: readonly Ring[], setRings: LocalCore["setRings"] | undefined): void {
  const told = JSON.stringify(rings);
  useEffect(() => {
    if (setRings) void setRings(id, JSON.parse(told) as Ring[]);
  }, [id, told, setRings]);
  // A widget that is taken off the desktop rings no more. A page that is
  // let go doesn't get here, so its rings stay.
  useEffect(() => {
    if (!setRings) return undefined;
    return () => {
      void setRings(id, []);
    };
  }, [id, setRings]);
}

/**
 * Keeps what the user answered to widget `id`'s alarm, wherever they did:
 * here, in the dock or in the Island. The widget and its tile both listen,
 * as either page may be let go; hearing it twice changes nothing.
 */
export function useAnswers(id: number, alarm: LocalCore["alarm"]): void {
  useEffect(() => {
    if (!alarm) return undefined;
    let active = true;
    let stop: (() => void) | undefined;
    const keep = (answer: AlarmAnswer | null) => {
      if (!active || answer?.widget !== id) return;
      const was = load(alarmStore, id);
      const now = answered(was, answer);
      if (now !== was) save(alarmStore, id, now);
    };
    void alarm.onAnswer(keep).then((unlisten) => {
      if (active) stop = unlisten;
      else unlisten();
    });
    void alarm.answer(id).then(keep);
    return () => {
      active = false;
      stop?.();
    };
  }, [id, alarm]);
}
