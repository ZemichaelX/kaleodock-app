// What the player's widgets, its dock tile and the Island share. Apart from
// NowPlayingWidget.tsx, which only the desktop's page loads.

import { useWaits } from "./FirstWords";
import { useEffect, useState } from "react";
import type { IconName } from "../design/icons";
import type { MediaButton, NowPlayingView, SoundView } from "../ipc/bindings";
import type { AppsCore } from "./local/openApp";

/** What the Now playing widget asks of the core. */
export interface NowPlayingCore {
  read: () => Promise<NowPlayingView | null>;
  listen: (
    listener: (view: NowPlayingView | null) => void,
  ) => Promise<() => void>;
  press: (button: MediaButton) => void;
  /** The PC's sound, for L's speaker. */
  readSound: () => Promise<SoundView | null>;
  listenSound: (
    listener: (sound: SoundView | null) => void,
  ) => Promise<() => void>;
  setMuted: (muted: boolean) => void;
  /** The Start menu's apps, for the button while nothing plays. */
  apps?: AppsCore;
}

/** "1:11", "1:02:05". */
export function clock(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const seconds = String(total % 60).padStart(2, "0");
  return hours > 0
    ? `${String(hours)}:${String(minutes).padStart(2, "0")}:${seconds}`
    : `${String(minutes)}:${seconds}`;
}

/**
 * Where the track is at `now`: the app's last report moved on by the time
 * since, while it plays, and never past the end.
 */
export function positionAt(view: NowPlayingView, now: number): number {
  const position = view.positionMs ?? 0;
  const duration = view.durationMs ?? 0;
  const sampled = view.sampledMs ?? 0;
  const moved = view.playing && sampled > 0 ? Math.max(0, now - sampled) : 0;
  return duration > 0 ? Math.min(duration, position + moved) : position + moved;
}

/** The speaker for the PC's sound: off when muted, else by the volume. */
export function speaker(sound: SoundView | null): IconName {
  if (!sound) return "volume-high";
  if (sound.muted) return "volume-off";
  if (sound.volume === 0) return "volume-none";
  if (sound.volume < 34) return "volume-low";
  if (sound.volume < 67) return "volume-medium";
  return "volume-high";
}

/** A value read once and then kept up to date by its event. */
export function useListened<T>(
  read: () => Promise<T | null>,
  listen: (listener: (value: T | null) => void) => Promise<() => void>,
  fixed: T | null | undefined,
): T | null {
  const [value, setValue] = useState<T | null>(null);
  const waits = useWaits();
  useEffect(() => {
    if (fixed !== undefined) return undefined;
    let live = true;
    // An event that came before the first read's answer is newer: the
    // answer must not put the older value back.
    let heard = false;
    let unlisten: (() => void) | null = null;
    void listen((next) => {
      heard = true;
      if (live) setValue(next);
    }).then((stop) => {
      if (live) unlisten = stop;
      else stop();
    });
    void waits(read()).then((next) => {
      if (live && !heard) setValue(next);
    });
    return () => {
      live = false;
      unlisten?.();
    };
  }, [read, listen, fixed, waits]);
  return fixed === undefined ? value : fixed;
}
