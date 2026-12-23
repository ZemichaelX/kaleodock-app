import type { CSSProperties } from "react";
import { useEffect, useState } from "react";
import { Icon } from "../design/Icon";
import type {
  FolderEvery,
  LibraryWallpaper,
  ScenePick_Serialize as ScenePick,
  WallpaperFailure,
  WallpaperFolder_Serialize as WallpaperFolder,
  WallpaperScene,
  WallpaperSet,
} from "../ipc/bindings";
import { useCoreValue } from "../ipc/useCoreValue";
import {
  Button,
  ChoiceRow,
  PageHead,
  Row,
  Rows,
  Segments,
  ToggleRow,
} from "../settings/controls";
import type { WallpapersCore, WallpapersView } from "./core";
import "./wallpapers.css";

const SCENES: readonly { value: WallpaperScene; label: string }[] = [
  { value: "desktop", label: "Desktop" },
  { value: "focus", label: "Focus" },
  { value: "game", label: "Game" },
  { value: "stream", label: "Stream" },
  { value: "chill", label: "Chill" },
  { value: "night", label: "Night" },
  { value: "code", label: "Code" },
  { value: "create", label: "Create" },
];

/** The sets in the list, in the site's order. */
const SETS: readonly { set: WallpaperSet; label: string }[] = [
  ...SCENES.map(({ value, label }) => ({ set: value, label })),
  { set: "abstract", label: "Abstract" },
  { set: "glass", label: "Studio glass" },
  { set: "nature", label: "Nature" },
  { set: "cities", label: "Cities" },
  { set: "space", label: "Space" },
  { set: "minimal", label: "Minimal" },
  { set: "classics", label: "Windows classics" },
];

const SOURCES = [
  { value: "library", label: "Library" },
  { value: "folder", label: "My folder" },
] as const;

const EVERY: readonly { value: FolderEvery; label: string }[] = [
  { value: "never", label: "Never" },
  { value: "halfHour", label: "30 min" },
  { value: "hour", label: "1 hour" },
  { value: "day", label: "1 day" },
];

const EVERY_TEXT: Record<FolderEvery, string> = {
  never: "The same picture stays up.",
  halfHour: "A new one comes up every half hour.",
  hour: "A new one comes up every hour.",
  day: "A new one comes up every day.",
};

const WHY: Record<WallpaperFailure, string> = {
  offline: "GitHub can’t be reached.",
  busy: "GitHub is busy.",
  wrong: "The file wasn’t the right one, so it was deleted.",
  disk: "It couldn’t be saved on this PC.",
};

/** The desktop with no Scene on is not a Scene's name in a sentence. */
function nameOf(scene: WallpaperScene): string {
  if (scene === "desktop") return "Your desktop";
  return SCENES.find((one) => one.value === scene)?.label ?? "";
}

/** 4.2 MB, as the PC writes numbers. */
function size(bytes: number): string {
  const mb = Math.max(bytes / 1_000_000, 0.1);
  return `${mb.toLocaleString(undefined, { maximumFractionDigits: 1 })} MB`;
}

/** A small picture, asked for again when `up` is another one. */
function Picture({
  core,
  id,
  up = null,
}: {
  core: WallpapersCore;
  id: string | null;
  up?: string | null;
}) {
  const [url, setUrl] = useState<string | null>(null);
  useEffect(() => {
    let active = true;
    void core.picture(id).then((next) => {
      if (active) setUrl(next);
    });
    return () => {
      active = false;
    };
  }, [core, id, up]);
  return (
    <span className="kd-wall-picture">
      {url && <img src={url} alt="" draggable={false} />}
    </span>
  );
}

/** What a wallpaper that isn't on the PC says over its picture. */
function Badge({ one }: { one: LibraryWallpaper }) {
  const { state } = one;
  if (state === "onPc") return null;
  if (state === "away")
    return (
      <span className="kd-set-chip kd-wall-badge">
        <Icon name="download" size={12} />
        {size(one.bytes)}
      </span>
    );
  if (state.failed !== undefined)
    return (
      <span className="kd-set-chip kd-wall-badge" data-failed>
        Didn’t download
      </span>
    );
  return (
    <span className="kd-set-chip kd-wall-badge">
      <span
        className="kd-wall-ring"
        style={
          { "--kd-wall-share": `${String(state.coming)}%` } as CSSProperties
        }
      />
      {state.coming}%
    </span>
  );
}

function Library({
  core,
  view,
  now,
}: {
  core: WallpapersCore;
  view: WallpapersView;
  now: ScenePick;
}) {
  // The Scene's own set first: its first one is what the Scene came with.
  const sets = [...SETS].sort(
    (a, b) => Number(b.set === now.scene) - Number(a.set === now.scene),
  );
  return (
    <>
      <div role="status" className="kd-wall-problems">
        {view.library.map(({ id, name, state }) =>
          typeof state === "object" && state.failed !== undefined ? (
            <p key={id} className="kd-set-caption">
              {name} didn’t download. {WHY[state.failed]} Pick it again to
              retry.
            </p>
          ) : null,
        )}
      </div>
      {sets.map(({ set, label }) => {
        const wallpapers = view.library.filter((one) => one.set === set);
        if (wallpapers.length === 0) return null;
        return (
          <section key={set} className="kd-wall-set" aria-label={label}>
            <h2 className="kd-set-row-title">{label}</h2>
            <div className="kd-wall-grid">
              {wallpapers.map((one) => (
                <button
                  key={one.id}
                  type="button"
                  className="kd-wall-tile"
                  aria-pressed={one.id === now.id}
                  onClick={() => {
                    core.change({ pick: { scene: now.scene, id: one.id } });
                  }}
                >
                  <Picture core={core} id={one.id} />
                  <Badge one={one} />
                  <span className="kd-wall-name">{one.name}</span>
                </button>
              ))}
            </div>
          </section>
        );
      })}
    </>
  );
}

function folderText({ state }: WallpaperFolder, scene: WallpaperScene): string {
  if (state === "reading") return "Reading the folder.";
  if (state === "gone")
    return `This folder isn’t there now. ${nameOf(scene)} shows its own wallpaper until it’s back.`;
  const { count, online } = state.pictures;
  const cloud =
    online > 0
      ? ` ${String(online)} more ${online === 1 ? "is" : "are"} only in the cloud, so left out.`
      : "";
  if (count === 0)
    return `No JPG, PNG or BMP pictures here. ${nameOf(scene)} shows its own wallpaper.${cloud}`;
  return `${count === 1 ? "1 picture" : `${String(count)} pictures`}.${cloud}`;
}

/** The last part of a path; a drive has only the one. */
function lastPart(path: string): string {
  return path.split(/[\\/]/).filter(Boolean).at(-1) ?? path;
}

function Folder({
  core,
  view,
  folder,
  scene,
}: {
  core: WallpapersCore;
  view: WallpapersView;
  folder: WallpaperFolder;
  scene: WallpaperScene;
}) {
  return (
    <>
      {folder.picture !== null && (
        <figure className="kd-wall-up">
          <Picture core={core} id={null} up={`${folder.path}/${folder.picture}`} />
          <figcaption className="kd-set-caption">{folder.picture}</figcaption>
        </figure>
      )}
      <Rows>
        <Row
          title={lastPart(folder.path)}
          text={folderText(folder, scene)}
          live
          control={({ describedby }) => (
            <Button
              describedby={describedby}
              onClick={() => {
                core.chooseFolder(scene);
              }}
            >
              Choose another
            </Button>
          )}
        />
        <ChoiceRow
          title="Next picture"
          text={EVERY_TEXT[view.every]}
          options={EVERY}
          value={view.every}
          onChange={(every) => {
            core.change({ every });
          }}
        />
        <ToggleRow
          title="Shuffle"
          text={
            view.shuffle
              ? "Pictures come up in a mixed order, each one once a round."
              : "Pictures come up in the folder’s order, by name."
          }
          on={view.shuffle}
          onChange={(shuffle) => {
            core.change({ shuffle });
          }}
        />
      </Rows>
    </>
  );
}

/**
 * The Wallpapers page of the Settings window: what each Scene shows, from
 * the library or the user's own folder. Figma has only its place in the
 * sidebar; the parts are the other pages'.
 */
export function WallpapersPage({ core }: { core: WallpapersCore }) {
  const view = useCoreValue(core.read, core.listen);
  const [scene, setScene] = useState<WallpaperScene>("desktop");
  const now = view?.scenes.find((one) => one.scene === scene);
  if (!view || !now) return null;
  const { folder } = view;
  const showsFolder = now.id === null;
  const own = view.library.find((one) => one.set === scene);
  const pickSource = (source: "library" | "folder") => {
    if (source === "folder") {
      if (folder) core.change({ folder: scene });
      else core.chooseFolder(scene);
    } else if (own) {
      core.change({ pick: { scene, id: own.id } });
    }
  };
  return (
    <>
      <PageHead
        title="Wallpapers"
        text="What’s behind your windows, one for each Scene."
      />
      <div className="kd-wall-choices">
        <Segments
          label="Scene"
          options={SCENES}
          value={scene}
          onChange={setScene}
        />
        <Segments
          label={`Where ${nameOf(scene)}’s wallpaper comes from`}
          options={SOURCES}
          value={showsFolder ? "folder" : "library"}
          onChange={pickSource}
        />
      </div>
      <p className="kd-set-private">
        <Icon name="lock" size={16} />
        <span>
          {showsFolder
            ? "Your pictures stay in their folder. Nothing goes online."
            : "Kaleo downloads a wallpaper from GitHub the first time you pick it. GitHub sees what any download shows it, like your IP address."}
        </span>
      </p>
      {showsFolder && folder ? (
        <Folder core={core} view={view} folder={folder} scene={scene} />
      ) : (
        <Library core={core} view={view} now={now} />
      )}
    </>
  );
}
