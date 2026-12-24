import { useEffect, useState } from "react";
import type { WidgetSize } from "../../ipc/bindings";
import type { AppName, LocalCore } from "./core";
import { AppIcon } from "./AppIcon";
import { Finder } from "./FoundList";
import type { FixedApps, Launch } from "./launcher";
import { MOST, launchStore, shortName, shownApps, turned, useApps } from "./launcher";
import { ChipButton, Head, TextButton } from "./parts";
import { useStore } from "./store";
import { Ticks } from "./Ticks";

interface LauncherWidgetProps {
  id: number;
  size: WidgetSize;
  core: Pick<LocalCore, "apps" | "readUsage" | "find" | "takeKeyboard">;
  /** For tests and the design shots. */
  apps?: FixedApps;
  launch?: Launch;
  choosing?: boolean;
  now?: number;
}

/** How long a start is shown for. */
const OPENING = 3_000;

/**
 * Quick launcher (Figma 213:1564): the apps added by hand, then the most
 * used ones, then the dock's. A press opens one or brings it to the front.
 */
export function LauncherWidget({ id, size, core, apps: fixed, launch: fixedLaunch, choosing: chosen, now: fixedNow }: LauncherWidgetProps) {
  const { list, usage, now } = useApps(core, fixed, fixedNow);
  const [launch, change] = useStore(launchStore, id, fixedLaunch);
  const [choosing, setChoosing] = useState(chosen ?? false);
  const [opening, setOpening] = useState<string | null>(null);
  useEffect(() => {
    if (opening === null) return undefined;
    const timer = window.setTimeout(() => {
      setOpening(null);
    }, OPENING);
    return () => {
      window.clearTimeout(timer);
    };
  }, [opening]);
  const title = size === "S" ? "Launcher" : "Quick launcher";
  const shown = shownApps(launch, list ?? [], usage, now);

  if (choosing) {
    const on = new Set(shown.map((app) => app.id));
    const names = new Map([...(list ?? []), ...shown].map((app) => [app.id, app]));
    const rows = [...names.values()].sort((a, b) => a.name.localeCompare(b.name));
    return (
      <div className="kl" data-size={size}>
        <Ticks
          key={list ? "read" : "reading"}
          icon="apps"
          title="Choose apps"
          find="Find an app"
          empty="Reading your apps"
          rows={rows.map((app) => ({ key: app.id, name: app.name, on: on.has(app.id), full: launch.added.length >= MOST, picture: <AppIcon core={core} app={app} px={16} /> }))}
          takeKeyboard={core.takeKeyboard}
          onPress={(key, was) => {
            change((had) => turned(had, key, was));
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
  const press = (app: AppName) => {
    core.apps?.open(app.id);
    setOpening(app.id);
  };
  const tile = (app: AppName) => (
    <button key={app.id} type="button" className="kl-plain kl-launch kl-launch-app" data-busy={opening === app.id ? "" : undefined} aria-label={`Open ${app.name}`} title={app.name} onClick={() => { press(app); }}>
      <span className="kl-launch-tile">
        <AppIcon core={core} app={app} px={size === "S" ? 26 : size === "M" ? 24 : 30} />
      </span>
      {size === "L" ? <span className="kd-w-caption kl-cut">{opening === app.id ? "Opening" : shortName(app.name)}</span> : null}
    </button>
  );
  const none = shown.length === 0 && list !== null;
  const grid = none ? <span className="kd-w-label kl-say">Add the apps you open most.</span> : <span className="kl-launches">{shown.slice(0, size === "S" ? 4 : MOST).map(tile)}</span>;

  if (size !== "L") {
    return (
      <div className="kl" data-size={size}>
        <Head icon="apps" title={title}>
          <ChipButton icon="add" label="Choose apps" onClick={choose} />
        </Head>
        {grid}
      </div>
    );
  }
  return (
    <div className="kl kl-launcher-l" data-size="L">
      <Head icon="apps" title={title} />
      <Finder
        core={core}
        room="all"
        placeholder="Type to open an app or file"
        engine="google"
        onOpened={() => undefined}
      >
        {grid}
        <span className="kl-foot">
          <TextButton icon="add" wide onClick={choose}>
            Add an app
          </TextButton>
        </span>
      </Finder>
    </div>
  );
}
