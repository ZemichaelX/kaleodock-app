import { useEffect, useState } from "react";
import { shortTimeFormatter } from "../tray/clock";
import { ChoiceRow, Row, ToggleRow } from "../settings/controls";
import type { SceneApp, SceneInfo, ScenesCore, ScenesView, SceneWhen } from "./core";
import { SCENES } from "./core";

type Mode = "never" | "app" | "time";

const MODES: readonly { value: Mode; label: string }[] = [
  { value: "never", label: "Never" },
  { value: "app", label: "With an app" },
  { value: "time", label: "At a time" },
];

const clock = (minutes: number) =>
  [Math.floor(minutes / 60), minutes % 60].map((part) => String(part).padStart(2, "0")).join(":");

/** Windows' regional format, and whether its clock is a 12 hour one. */
export interface Region {
  locale: string;
  hour12: boolean;
}

/** "22:00", or "10:00 PM": as the clock tile writes the time (KD-173). */
const spoken = (minutes: number, { locale, hour12 }: Region) =>
  shortTimeFormatter({ locale, hour12, seconds: false })(new Date(2000, 0, 1, 0, minutes));

/** Null for a time that isn't whole. */
function minutesOf(text: string): number | null {
  const parts = /^(\d{2}):(\d{2})/.exec(text);
  return parts ? Number(parts[1]) * 60 + Number(parts[2]) : null;
}

/** When a Scene turns on by itself, in a few words; null for never. */
export function whenText({ id, when }: SceneInfo, games: boolean, region: Region): string | null {
  const own =
    when?.kind === "app"
      ? `On with ${when.name}.`
      : when?.kind === "time"
        ? `On from ${spoken(when.from, region)} to ${spoken(when.to, region)}.`
        : null;
  const game = id === "game" && games ? "On with full-screen games." : null;
  return [game, own].filter(Boolean).join(" ") || null;
}

/**
 * What is typed stays in the field and is saved on Enter or when it is left:
 * each key makes another whole time ("11" is 1 AM on its way), and one saved
 * and shown again takes the place of what is being typed.
 */
function TimeField({ label, value, onSave }: { label: string; value: number; onSave: (value: number) => void }) {
  const [typed, setTyped] = useState<string | null>(null);
  const save = () => {
    const next = typed === null ? null : minutesOf(typed);
    // A time that isn't whole goes back to the one that is saved.
    setTyped(null);
    if (next !== null && next !== value) onSave(next);
  };
  return (
    <input
      type="time"
      className="kd-scene-field"
      aria-label={label}
      value={typed ?? clock(value)}
      onChange={(event) => {
        setTyped(event.currentTarget.value);
      }}
      onBlur={save}
      onKeyDown={(event) => {
        if (event.key === "Enter") save();
      }}
    />
  );
}

/** The apps in the dock, without those another Scene turns on with. */
function useApps(core: ScenesCore, view: ScenesView, scene: SceneInfo, wanted: boolean): readonly SceneApp[] {
  const [apps, setApps] = useState<readonly SceneApp[]>([]);
  useEffect(() => {
    if (!wanted) return;
    let here = true;
    void core.apps().then((found) => {
      if (here) setApps(found);
    });
    return () => {
      here = false;
    };
  }, [core, wanted]);
  const taken = new Set(
    view.scenes.flatMap(({ id, when }) => (id !== scene.id && when?.kind === "app" ? [when.key] : [])),
  );
  const free = apps.filter(({ key }) => !taken.has(key));
  const own = scene.when?.kind === "app" ? scene.when : null;
  // Its own app may be closed and not pinned now.
  return own && !free.some(({ key }) => key === own.key) ? [own, ...free] : free;
}

/** When a Scene turns on by itself, in its options. */
export function WhenRows({ core, view, scene }: { core: ScenesCore; view: ScenesView; scene: SceneInfo }) {
  const { id } = scene;
  const { name } = SCENES[id];
  // What was asked for holds until the core answers, saved or not: "to",
  // typed right after "from", must not take the old "from" with it.
  const [asked, setAsked] = useState<{ when: SceneWhen | null; view: ScenesView } | null>(null);
  const when = asked?.view === view ? asked.when : (scene.when ?? null);
  // "With an app" is only saved once there is one.
  const [asking, setAsking] = useState(false);
  const mode: Mode = asking ? "app" : (when?.kind ?? "never");
  const apps = useApps(core, view, scene, mode === "app");
  const setWhen = (next: SceneWhen | null) => {
    setAsked({ when: next, view });
    core.setWhen(id, next);
  };
  return (
    <>
      {id === "game" && (
        <ToggleRow
          title="Full-screen games"
          text={
            view.games
              ? "Game turns on when a game fills the screen, and off when you close the game."
              : "A full-screen game leaves the Scene as it is."
          }
          on={view.games}
          onChange={core.setGames}
        />
      )}
      <ChoiceRow
        title="Turn on by itself"
        text={
          mode === "never"
            ? id === "game" && view.games
              ? "Only a full-screen game turns it on."
              : `${name} waits for you.`
            : "What was on before comes back after it."
        }
        options={MODES}
        value={mode}
        onChange={(next) => {
          setAsking(next === "app" && when?.kind !== "app");
          if (next === "never") setWhen(null);
          if (next === "time") setWhen(id === "night" ? { kind: "time", from: 1320, to: 420 } : { kind: "time", from: 540, to: 1020 });
        }}
      />
      {mode === "app" && (
        <Row
          title="App"
          text={`${name} is on while it is open. The list has the apps in your dock now, pinned or open.`}
          control={({ labelledby, describedby }) => (
            <select
              className="kd-scene-field"
              aria-labelledby={labelledby}
              aria-describedby={describedby}
              value={when?.kind === "app" ? when.key : ""}
              onChange={(event) => {
                const app = apps.find(({ key }) => key === event.currentTarget.value);
                if (!app) return;
                setAsking(false);
                setWhen({ kind: "app", key: app.key, name: app.name });
              }}
            >
              {when?.kind !== "app" && (
                <option value="" disabled>
                  Choose an app
                </option>
              )}
              {apps.map((app) => (
                <option key={app.key} value={app.key}>
                  {app.name}
                </option>
              ))}
            </select>
          )}
        />
      )}
      {mode === "time" && when?.kind === "time" && (
        <Row
          title="Time"
          text={
            when.from === when.to
              ? "Pick two different times."
              : `${name} turns on at the first and off at the second${when.to < when.from ? ", the next day" : ""}.`
          }
          control={() => (
            <span className="kd-scene-times">
              <TimeField
                label="From"
                value={when.from}
                onSave={(from) => {
                  setWhen({ ...when, from });
                }}
              />
              <span aria-hidden="true">to</span>
              <TimeField
                label="To"
                value={when.to}
                onSave={(to) => {
                  setWhen({ ...when, to });
                }}
              />
            </span>
          )}
        />
      )}
    </>
  );
}
