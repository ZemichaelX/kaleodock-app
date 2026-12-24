import { useEffect, useState } from "react";
import { shortTimeFormatter } from "../tray/clock";
import { ChoiceRow, Row, ToggleRow } from "../settings/controls";
import { TimeRow } from "../settings/TimeRow";
import type { SceneApp, SceneInfo, ScenesCore, ScenesView, SceneWhen } from "./core";
import { SCENES } from "./core";

type Mode = "never" | "app" | "time";

const MODES: readonly { value: Mode; label: string }[] = [
  { value: "never", label: "Never" },
  { value: "app", label: "With an app" },
  { value: "time", label: "At a time" },
];

/** Windows' regional format, and whether its clock is a 12 hour one. */
export interface Region {
  locale: string;
  hour12: boolean;
}

/** "22:00", or "10:00 PM": as the clock tile writes the time (KD-173). */
const spoken = (minutes: number, { locale, hour12 }: Region) =>
  shortTimeFormatter({ locale, hour12, seconds: false })(new Date(2000, 0, 1, 0, minutes));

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
export function WhenRows({ core, view, scene, region }: { core: ScenesCore; view: ScenesView; scene: SceneInfo; region: Region }) {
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
              className="kd-set-field"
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
        <TimeRow
          text={(nextDay) => `${name} turns on at the first and off at the second${nextDay}.`}
          labels={["From", "To"]}
          from={when.from}
          to={when.to}
          clock={{ words: (minutes) => spoken(minutes, region), hour12: region.hour12 }}
          onChange={(from, to) => {
            setWhen({ ...when, from, to });
          }}
        />
      )}
    </>
  );
}
