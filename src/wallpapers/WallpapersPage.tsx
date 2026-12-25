import type { CSSProperties } from "react";
import { createContext, useContext, useEffect, useRef, useState } from "react";
import { Icon } from "../design/Icon";
import { focusPast } from "../focus";
import type {
  FolderEvery,
  LibraryWallpaper,
  ScenePick_Serialize as ScenePick,
  WallpaperFailure,
  WallpaperFolder_Serialize as WallpaperFolder,
  WallpaperScene,
  WallpaperTrouble,
} from "../ipc/bindings";
import { useCoreValue } from "../ipc/useCoreValue";
import { localesOf } from "../tray/clock";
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

const ASKS: Record<WallpaperTrouble, string> = {
  spotlight:
    "Windows Spotlight changes your wallpaper now, and only you can turn it on again. After a Scene, Kaleo Dock puts the last Spotlight picture back.",
  fileGone:
    "The file of your wallpaper isn’t on this PC any more, so Kaleo Dock can’t put it back after a Scene.",
};

/** The format Windows is set to, for the sizes on the cards. */
const Format = createContext<string | undefined>(undefined);

/** 4.2 MB, as Windows is set to write numbers, whatever language it is in. */
function size(bytes: number, locale: string | undefined): string {
  const mb = Math.max(bytes / 1_000_000, 0.1);
  return `${mb.toLocaleString(locale === undefined ? undefined : localesOf(locale), { maximumFractionDigits: 1 })} MB`;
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
  const locale = useContext(Format);
  const { state } = one;
  if (state === "onPc") return null;
  if (state === "away")
    return (
      <span className="kd-set-chip kd-wall-badge">
        <Icon name="download" size={12} />
        {size(one.bytes, locale)}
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

/** What a wallpaper is called when it is read out: its name first. */
function spoken({ name, state, bytes }: LibraryWallpaper, locale: string | undefined): string {
  if (state === "onPc") return name;
  if (state === "away") return `${name}, download, ${size(bytes, locale)}`;
  if (state.failed !== undefined) return `${name}, didn’t download`;
  return `${name}, downloading, ${String(state.coming)}%`;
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
  const locale = useContext(Format);
  // The Scene's own set first: the one it came with is in there.
  const sets = [...view.library].sort(
    (a, b) => Number(b.id === now.scene) - Number(a.id === now.scene),
  );
  const wallpapers = view.library.flatMap((set) => set.wallpapers);
  return (
    <>
      <div role="status" className="kd-wall-problems">
        {wallpapers.map(({ id, name, state }) =>
          typeof state === "object" && state.failed !== undefined ? (
            <p key={id} className="kd-set-caption">
              {name} didn’t download. {WHY[state.failed]} Pick it again to
              retry.
            </p>
          ) : null,
        )}
      </div>
      {sets.map((set) => (
        <section key={set.id} className="kd-wall-set" aria-label={set.name}>
          <h2 className="kd-set-row-title">{set.name}</h2>
          <div className="kd-wall-grid">
            {set.wallpapers.map((one) => (
              <button
                key={one.id}
                type="button"
                className="kd-wall-tile"
                aria-label={spoken(one, locale)}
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
      ))}
    </>
  );
}

function folderText({ state }: WallpaperFolder, scene: WallpaperScene): string {
  if (state === "reading") return "Reading the folder.";
  const until =
    scene === "desktop"
      ? "The picture that’s up stays"
      : `${nameOf(scene)} shows its own wallpaper`;
  if (state === "gone")
    return `This folder isn’t there now. ${until} until it’s back.`;
  const { count, online } = state.pictures;
  const cloud =
    online > 0
      ? ` ${String(online)} more ${online === 1 ? "is" : "are"} only in the cloud, so left out.`
      : "";
  if (count === 0)
    return `No JPG, PNG or BMP pictures here. ${until}.${cloud}`;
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
 * What the user is asked once, before the first Scene that changes a
 * wallpaper Kaleo can't put back as it was. Nothing without a question, so
 * the Scenes' own page can have it too.
 */
export function WallpaperQuestion({
  asks,
  core,
}: {
  asks: WallpaperTrouble | null;
  core: Pick<WallpapersCore, "change">;
}) {
  const question = useRef<HTMLElement>(null);
  if (!asks) return null;
  const answer = (inScenes: boolean) => {
    // The question goes with its answer; the keyboard goes on past it.
    focusPast(question.current);
    core.change({ inScenes });
  };
  return (
    <section ref={question} className="kd-wall-asks" aria-labelledby="kd-wall-asks">
      <h2 className="kd-set-row-title" id="kd-wall-asks">
        Let Scenes change your wallpaper?
      </h2>
      <p className="kd-set-caption">{ASKS[asks]}</p>
      <div>
        <Button
          primary
          onClick={() => {
            answer(false);
          }}
        >
          Keep mine
        </Button>
        <Button
          onClick={() => {
            answer(true);
          }}
        >
          Let Scenes change it
        </Button>
      </div>
    </section>
  );
}

/** The Scene whose wallpaper is behind the windows now. */
function upNow(view: WallpapersView): WallpaperScene {
  return view.inScenes ? view.on : "desktop";
}

function aboutPick(scene: WallpaperScene, view: WallpapersView): string {
  const now = view.scenes.find((one) => one.scene === scene);
  if (scene !== "desktop") {
    // A build without wallpapers, and no folder picked.
    if (now?.id == null && !now?.folder) return "Your own wallpaper stays up.";
    if (!view.inScenes) return "Your own wallpaper stays up in every Scene.";
    return scene === view.on
      ? "Yours comes back when the Scene ends or Kaleo Dock quits."
      : `You’ll see it while ${nameOf(scene)} is on. Yours comes back when the Scene ends or Kaleo Dock quits.`;
  }
  const up = upNow(view);
  const kept = aboutDesktop(now);
  return up === "desktop" ? kept : `${nameOf(up)} is on, so you’ll see this once it ends. ${kept}`;
}

function aboutDesktop(now: WallpapersView["scenes"][number] | undefined): string {
  if (now?.folder) return "It changes Windows’ wallpaper, and stays after Kaleo Dock quits.";
  if (now?.id == null) return "Your desktop has what you chose in Windows.";
  return "Kaleo Dock keeps a copy in Pictures\\Kaleo Dock, so it stays if you remove the app.";
}

/**
 * The Wallpapers page of the Settings window: what each Scene shows, from
 * the library or the user's own folder. Figma has only its place in the
 * sidebar; the parts are the other pages'.
 */
export function WallpapersPage({ core, locale }: { core: WallpapersCore; locale?: string }) {
  const view = useCoreValue(core.read, core.listen);
  // Until one is chosen: the one that is up, so a pick shows at once.
  const [chosen, setChosen] = useState<WallpaperScene | null>(null);
  const scene = chosen ?? (view ? upNow(view) : "desktop");
  const now = view?.scenes.find((one) => one.scene === scene);
  if (!view || !now) return null;
  const { folder } = view;
  const showsFolder = now.folder;
  const none = view.library.length === 0;
  const pickSource = (source: "library" | "folder") => {
    if (source === "folder") {
      if (folder) core.change({ folder: scene });
      else core.chooseFolder(scene);
    } else if (now.own !== null) {
      core.change({ pick: { scene, id: now.own } });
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
          onChange={setChosen}
        />
        {/* With no library there is one place to pick from. */}
        {!none && (
          <Segments
            label={`Where ${nameOf(scene)}’s wallpaper comes from`}
            options={SOURCES}
            value={showsFolder ? "folder" : "library"}
            onChange={pickSource}
          />
        )}
      </div>
      <WallpaperQuestion asks={view.asks} core={core} />
      <p className="kd-set-caption">{aboutPick(scene, view)}</p>
      <p className="kd-set-caption" role="alert">
        {view.refused &&
          "Windows didn’t take the last wallpaper. If this is a work PC, your organisation may choose it."}
      </p>
      {scene !== "desktop" && (
        <Rows>
          <ToggleRow
            title="Scenes change the wallpaper"
            text="Off, your own stays up in all of them."
            on={view.inScenes}
            onChange={(inScenes) => {
              setChosen(scene);
              core.change({ inScenes });
            }}
          />
        </Rows>
      )}
      <p className="kd-set-private">
        <Icon name="lock" size={16} />
        <span>
          {showsFolder || none
            ? "Your pictures stay in their folder. Nothing goes online."
            : "Kaleo Dock downloads a wallpaper from GitHub the first time you pick it. GitHub sees what any download shows it, like your IP address."}
        </span>
      </p>
      {showsFolder && folder ? (
        <Folder core={core} view={view} folder={folder} scene={scene} />
      ) : none ? (
        <Rows>
          <Row
            title="No wallpapers to pick from"
            text={`${nameOf(scene)} can show pictures from a folder of yours.`}
            control={({ describedby }) => (
              <Button
                describedby={describedby}
                onClick={() => {
                  pickSource("folder");
                }}
              >
                {folder ? `Use ${lastPart(folder.path)}` : "Choose a folder"}
              </Button>
            )}
          />
        </Rows>
      ) : (
        <Format value={locale}>
          <Library core={core} view={view} now={now} />
        </Format>
      )}
    </>
  );
}
