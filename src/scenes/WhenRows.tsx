import { useEffect, useState } from "react";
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

/** As the fields show it, with or without AM and PM. */
export const spoken = (minutes: number) =>
  new Date(2000, 0, 1, 0, minutes).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });

/** Null while the field is being typed in. */
function minutesOf(text: string): number | null {
  const parts = /^(\d{2}):(\d{2})/.exec(text);
  return parts ? Number(parts[1]) * 60 + Number(parts[2]) : null;
}

/** When a Scene turns on by itself, in a few words; null for never. */
export function whenText({ id, when }: SceneInfo, games: boolean): string | null {
  const own =
    when?.kind === "app"
      ? `On with ${when.name}.`
      : when?.kind === "time"
        ? `On from ${spoken(when.from)} to ${spoken(when.to)}.`
        : null;
  const game = id === "game" && games ? "On with full-screen games." : null;
  return [game, own].filter(Boolean).join(" ") || null;
}

function TimeField({ label, value, onChange }: { label: string; value: number; onChange: (value: number) => void }) {
  return (
    <input
      type="time"
      className="kd-scene-field"
      aria-label={label}
      value={clock(value)}
      onChange={(event) => {
        const next = minutesOf(event.currentTarget.value);
        if (next !== null) onChange(next);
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
  const { id, when } = scene;
  const { name } = SCENES[id];
  // "With an app" is only saved once there is one.
  const [asking, setAsking] = useState(false);
  const mode: Mode = asking ? "app" : (when?.kind ?? "never");
  const apps = useApps(core, view, scene, mode === "app");
  const setWhen = (next: SceneWhen | null) => {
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
                onChange={(from) => {
                  setWhen({ ...when, from });
                }}
              />
              <span aria-hidden="true">to</span>
              <TimeField
                label="To"
                value={when.to}
                onChange={(to) => {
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
