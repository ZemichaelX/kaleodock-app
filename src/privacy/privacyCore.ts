import { useEffect, useState } from "react";
import type { PxRect } from "../ipc/core";

// The tray's "in use" dots (Figma "Tray privacy" 462:27378): what the
// tile asks of the core. The core reads Windows' own record of which app
// uses the camera, the microphone or location when Windows says it
// changed; this page only shows it.

/** What can be in use, in the order the tile and the flyout show them. */
export type Sensor = "camera" | "microphone" | "location";

/** One sensor in use and the apps that use it ("Google Meet, Zoom"). */
export interface InUseRow {
  sensor: Sensor;
  apps: string;
}

/** A dot per row. No rows: the tile is not there. */
export interface PrivacyView {
  rows: InUseRow[];
}

export interface PrivacyCore {
  read: () => Promise<PrivacyView | null>;
  listen: (hear: (view: PrivacyView) => void) => Promise<() => void>;
  /** The pointer rested on the dots: "In use now" beside them (`anchor`, physical px). */
  showFlyout: (anchor: PxRect) => Promise<void>;
  /** A click on the dots: Windows' own privacy settings. */
  openSettings: () => Promise<void>;
}

const NOTHING: PrivacyView = { rows: [] };

/** As the flyout and screen readers name them. */
export const SENSOR_NAME: Record<Sensor, string> = {
  camera: "Camera",
  microphone: "Microphone",
  location: "Location",
};

/** The dots, read once and then heard. */
export function usePrivacy(core: PrivacyCore): PrivacyView {
  const [view, setView] = useState<PrivacyView>(NOTHING);
  useEffect(() => {
    let gone = false;
    let heard = false;
    let stop: (() => void) | undefined;
    void core
      .listen((next) => {
        heard = true;
        if (!gone) setView(next);
      })
      .then((unlisten) => {
        if (gone) unlisten();
        else stop = unlisten;
      });
    // What was heard meanwhile is newer than this answer.
    void core.read().then((first) => {
      if (first !== null && !gone && !heard) setView(first);
    });
    return () => {
      gone = true;
      stop?.();
    };
  }, [core]);
  return view;
}

/** "In use now: Camera, Google Meet. Microphone, Google Meet." */
export function inUseLabel(rows: readonly InUseRow[]): string {
  const lines = rows.map((row) => (row.apps ? `${SENSOR_NAME[row.sensor]}, ${row.apps}` : SENSOR_NAME[row.sensor]));
  return `In use now: ${lines.join(". ")}.`;
}
