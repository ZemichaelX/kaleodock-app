import { useCallback, useState } from "react";
import { Icon } from "../design/Icon";
import { takeFocus } from "../focus";
import type { LicenseView } from "../ipc/bindings";
import { useCoreValue } from "../ipc/useCoreValue";
import { NextEventRow } from "../island/NextEventRow";
import { useRelease } from "../license/useRelease";
import { clockFormatter } from "../tray/clock";
import { CalendarRow } from "../widgets/online/CalendarRow";
import {
  BUSY,
  NOT_RELEASED,
  OFFLINE,
  RELEASE,
  SUPPORT,
  UNREADABLE,
  daysLeft,
} from "../license/words";
import {
  Button,
  ChoiceRow,
  EdgeRow,
  PageHead,
  Private,
  Row,
  Rows,
  ToggleRow,
} from "./controls";
import type {
  CornersChoice,
  EdgeChoice,
  HideChoice,
  IslandChoice,
  SettingsCore,
  SettingsView,
  SizeChoice,
  UpdateView,
} from "./core";

export interface PageProps {
  core: SettingsCore;
  view: SettingsView;
}

export function GeneralPage({ core, view }: PageProps) {
  return (
    <>
      <PageHead title="General" text="How Kaleo Dock starts and quits, and the calendar it reads." />
      <Rows>
        <ToggleRow
          title="Start with Windows"
          text={
            view.startWithWindows
              ? "The dock takes the taskbar’s place when you sign in."
              : "Windows starts with its own taskbar. Open Kaleo Dock when you want it."
          }
          on={view.startWithWindows}
          onChange={(startWithWindows) => {
            core.change({ startWithWindows });
          }}
        />
        <Row
          title="Quit Kaleo Dock"
          text={
            view.startWithWindows
              ? "Windows’ taskbar comes back until you open Kaleo Dock or sign in again."
              : "Windows’ taskbar comes back until you open Kaleo Dock again."
          }
          control={({ describedby }) => (
            <Button describedby={describedby} label="Quit Kaleo Dock" onClick={core.quit}>
              Quit
            </Button>
          )}
        />
        <CalendarRow core={core.calendar} />
        <NextEventRow core={core.nextEvent} />
      </Rows>
    </>
  );
}

const HIDE: readonly { value: HideChoice; label: string }[] = [
  { value: "never", label: "Never" },
  { value: "always", label: "Always" },
  { value: "inTheWay", label: "When a window is in the way" },
];

const HIDE_TEXT: Record<HideChoice, string> = {
  never: "The dock stays on screen and keeps its space.",
  always:
    "The dock slides off its edge and windows get the whole screen. Rest the pointer on that edge or press the Windows key to bring it back.",
  inTheWay:
    "The dock stays until a window covers it, then slides off its edge. Windows get the whole screen while it’s away.",
};

const ISLAND: readonly { value: IslandChoice; label: string }[] = [
  { value: "automatic", label: "Automatic" },
  { value: "always", label: "Always" },
  { value: "off", label: "Off" },
];

const ISLAND_TEXT: Record<IslandChoice, string> = {
  automatic:
    "The Island steps aside while a window is under it. It shows for a few seconds when a song or a timer starts. Rest the pointer at the top edge of the screen to bring it back.",
  always: "The Island stays on top of every window while something is live.",
  off: "The Island never shows. A timer that ends still tells you.",
};

const EDGES: readonly { value: EdgeChoice; label: string }[] = [
  { value: "bottom", label: "Bottom" },
  { value: "top", label: "Top" },
  { value: "left", label: "Left" },
  { value: "right", label: "Right" },
];

const SIDE =
  "Every widget becomes a small tile. Panels open toward the screen.";
/** Figma 475:30120. */
const EDGE_TEXT: Record<EdgeChoice, string> = {
  bottom: "The default. Every tile at full size.",
  top: "Panels open downward. The Island moves under the dock.",
  left: SIDE,
  right: SIDE,
};

const SIZES: readonly { value: SizeChoice; label: string }[] = [
  { value: "s", label: "S" },
  { value: "m", label: "M" },
  { value: "l", label: "L" },
];

/** On the left and right the size is how wide the dock is (KD-134). */
function sizeText({ size, edge }: SettingsView): string {
  const across = edge === "left" || edge === "right" ? "wide" : "tall";
  const text: Record<SizeChoice, string> = {
    s: `Small: 48 px ${across}, for a laptop screen.`,
    m: `Medium: 62 px ${across}.`,
    l: `Large: 76 px ${across}, for a big or distant screen.`,
  };
  return text[size];
}

const CORNERS: readonly { value: CornersChoice; label: string }[] = [
  { value: "slight", label: "Slight" },
  { value: "rounded", label: "Rounded" },
  { value: "pill", label: "Pill" },
];

const CORNERS_TEXT: Record<CornersChoice, string> = {
  slight: "Nearly square. The tiles in the dock go with it.",
  rounded: "The default.",
  pill: "The dock’s ends are half circles.",
};

/** What "Keep windows clear" does now; a dock that hides keeps no space. */
function reserveText({ hide, reserve }: SettingsView): string {
  if (hide !== "never")
    return "A dock that hides keeps no space, so this has no effect now.";
  return reserve
    ? "A maximised window stops at the dock."
    : "A maximised window runs behind the dock.";
}

export function DockPage({ core, view }: PageProps) {
  return (
    <>
      <PageHead
        title="Dock"
        text="Where the dock is, how big, and when it gets out of the way."
      />
      <Rows>
        <EdgeRow
          title="Position"
          text={EDGE_TEXT[view.edge]}
          options={EDGES}
          value={view.edge}
          onChange={(edge) => {
            core.change({ edge });
          }}
        />
        <ChoiceRow
          title="Size"
          text={sizeText(view)}
          options={SIZES}
          value={view.size}
          onChange={(size) => {
            core.change({ size });
          }}
        />
        <ChoiceRow
          title="Corners"
          text={CORNERS_TEXT[view.corners]}
          options={CORNERS}
          value={view.corners}
          onChange={(corners) => {
            core.change({ corners });
          }}
        />
        <ChoiceRow
          title="Hide the dock"
          text={HIDE_TEXT[view.hide]}
          options={HIDE}
          value={view.hide}
          onChange={(hide) => {
            core.change({ hide });
          }}
        />
        <ChoiceRow
          title="Island"
          text={ISLAND_TEXT[view.island]}
          options={ISLAND}
          value={view.island}
          onChange={(island) => {
            core.change({ island });
          }}
        />
        <ToggleRow
          title="Keep windows clear of the dock"
          text={reserveText(view)}
          on={view.reserve}
          onChange={(reserve) => {
            core.change({ reserve });
          }}
        />
        <ToggleRow
          title="Show seconds on the clock"
          text={
            view.seconds
              ? `The clock tile shows ${clockWithSeconds(view)} and gets a little wider.`
              : "The clock tile shows hours and minutes."
          }
          on={view.seconds}
          onChange={(seconds) => {
            core.change({ seconds });
          }}
        />
      </Rows>
    </>
  );
}

/** 21:27:08 as the clock tile writes it on this PC: "9:27:08 PM" for some. */
function clockWithSeconds({ locale, hour12 }: SettingsView): string {
  const at = clockFormatter({ locale, hour12, seconds: true });
  return at(new Date(2026, 0, 1, 21, 27, 8)).time;
}

const SHORTCUTS: readonly { keys: string; does: string }[] = [
  {
    keys: "Ctrl+Win+Alt+D",
    does: "Go to the dock. Win+Alt+D too, where Windows leaves it free.",
  },
  { keys: "Win+1 to Win+0", does: "Open or switch to that app in the dock." },
  { keys: "Alt+1 to Alt+7", does: "Turn a Scene on. Alt+0 goes back to Desktop. Settings, Scenes switches them off." },
  { keys: "Win+T", does: "Go to the apps in the dock." },
  { keys: "Win+B", does: "Go to the tiles beside the clock." },
  { keys: "F6", does: "From the dock, go on to the Island and each desktop widget. Shift+F6 goes back." },
  { keys: "Ctrl+Alt+M", does: "Measure with the Ruler widget. Off until you switch it on there." },
  { keys: "Ctrl+Alt+R", does: "Show or hide the Reference image. Off until you switch it on in its widget." },
];

export function KeyboardPage({ core, view }: PageProps) {
  return (
    <>
      <PageHead
        title="Keyboard"
        text="The shortcuts the dock answers. Quit, and Windows has them back."
      />
      <Rows>
        <ToggleRow
          title="Use Kaleo Dock’s Alt+Tab"
          text={
            view.altTab
              ? "Hold Alt and press Tab to move on, Shift+Tab to go back. The arrows and the mouse work too. Type to filter, Esc to stay."
              : "Alt+Tab is Windows’ own."
          }
          on={view.altTab}
          onChange={(altTab) => {
            core.change({ altTab });
          }}
        />
      </Rows>
      <dl className="kd-set-keys">
        {SHORTCUTS.map(({ keys, does }) => (
          <div key={keys}>
            <dt>{keys}</dt>
            <dd>{does}</dd>
          </div>
        ))}
      </dl>
    </>
  );
}

function Trial({
  core,
  license,
  released,
}: {
  core: SettingsCore;
  license: LicenseView;
  /** This PC was released on this page a moment ago. */
  released: boolean;
}) {
  // The button that did it is gone; the keyboard goes on to the way back.
  const focusKey = useCallback(
    (button: HTMLButtonElement | null) => {
      if (released) takeFocus(button);
    },
    [released],
  );
  const over = license.standing === "ended";
  return (
    <>
      <PageHead
        title="License"
        text="Kaleo Dock is free for 7 days. One key keeps it for good, on up to 3 PCs."
      />
      <section className="kd-set-well">
        <div className="kd-set-well-head">
          <span className="kd-set-chip" data-accent="true">
            <span className="kd-set-dot" aria-hidden="true" />
            Free trial
          </span>
          <p className="kd-set-row-title">
            {over
              ? "The trial is over"
              : license.ends
                ? `Ends ${license.ends}`
                : daysLeft(license.daysLeft)}
          </p>
        </div>
        <div className="kd-set-meter-block">
          <p className="kd-set-caption">Day {license.day} of 7</p>
          <div
            className="kd-set-meter"
            role="meter"
            aria-label="Free trial"
            aria-valuemin={0}
            aria-valuemax={7}
            aria-valuenow={license.day}
            aria-valuetext={`Day ${String(license.day)} of 7`}
          >
            <span
              style={{
                transform: `scaleX(${String(Math.min(license.day, 7) / 7)})`,
              }}
            />
          </div>
        </div>
        <p className="kd-set-body">
          Every feature works until it ends. Then the dock stops and your
          Windows taskbar comes back.{" "}
          {license.paid ? "Entering a key" : "Buying or entering a key"} keeps
          everything as it is.
        </p>
        <div className="kd-set-actions">
          {!license.paid && (
            <Button
              primary
              icon="cart"
              onClick={() => {
                core.license.open("buy");
              }}
            >
              Buy a license
            </Button>
          )}
          <Button
            ref={focusKey}
            primary={license.paid}
            icon="key"
            onClick={core.license.enterKey}
          >
            Enter license key
          </Button>
        </div>
      </section>
      <Private>The trial stays on this PC.</Private>
    </>
  );
}

/** Perhaps a paid key, and nobody can tell: no trial days, and not over. */
function Unreadable({ core }: { core: SettingsCore }) {
  return (
    <>
      <PageHead
        title="License"
        text="One key keeps Kaleo Dock for good, on up to 3 PCs."
      />
      <section className="kd-set-well">
        <p className="kd-set-row-title">{UNREADABLE.title}</p>
        <p className="kd-set-body">{UNREADABLE.text}</p>
        <div className="kd-set-actions">
          <Button primary icon="key" onClick={core.license.enterKey}>
            Enter license key
          </Button>
        </div>
      </section>
    </>
  );
}

/** Why this PC wasn't released. */
const FAILED = {
  offline: OFFLINE,
  busy: BUSY,
  unconfirmed: NOT_RELEASED,
} as const;

function Licensed({
  core,
  license,
  onReleased,
}: {
  core: SettingsCore;
  license: LicenseView;
  onReleased: () => void;
}) {
  const { asking, busy, failed, focusAsk, focusKeep, ask, keep, release } =
    useRelease(core.license.free, onReleased);
  return (
    <>
      <PageHead
        title="License"
        text={`Your key works on up to ${String(license.max)} PCs, with every future update.`}
      />
      <section className="kd-set-well">
        <span className="kd-set-chip" data-up="true">
          <span className="kd-set-dot" aria-hidden="true" />
          Licensed
        </span>
        <p className="kd-set-row-title">{license.keyHint}</p>
        {asking ? (
          <div
            className="kd-set-release"
            role="group"
            aria-labelledby="kd-set-release"
            aria-describedby="kd-set-release-text"
          >
            <p className="kd-set-row-title" id="kd-set-release">
              {RELEASE.title}
            </p>
            <p className="kd-set-body" id="kd-set-release-text">
              {RELEASE.text}
            </p>
            <div className="kd-set-actions">
              <Button off={busy} onClick={release}>
                Release
              </Button>
              <Button
                ref={focusKeep}
                primary
                off={busy}
                onClick={keep}
              >
                Keep
              </Button>
            </div>
          </div>
        ) : (
          <div className="kd-set-actions">
            <Button ref={focusAsk} onClick={ask}>
              Release this PC
            </Button>
          </div>
        )}
      </section>
      {failed && (
        <p className="kd-set-problem" role="alert">
          <Icon name="alert-triangle" size={16} tone="warn" />
          <span>
            {FAILED[failed]} This PC keeps its key.
          </span>
        </p>
      )}
      <Private>
        The license check sends only your key and an anonymous device ID.
      </Private>
    </>
  );
}

/** Settings > License (Figma 687:63765). */
export function LicensePage({ core }: PageProps) {
  const license = useCoreValue(core.license.read, core.license.listen);
  const [released, setReleased] = useState(false);
  if (!license) return null;
  if (license.trouble === "unreadable") return <Unreadable core={core} />;
  // A saved key being checked is the user's license, never a trial.
  return license.standing === "licensed" || license.standing === "check" ? (
    <Licensed
      core={core}
      license={license}
      onReleased={() => {
        setReleased(true);
      }}
    />
  ) : (
    <Trial core={core} license={license} released={released} />
  );
}

function updateText({ phase, version, refusal }: UpdateView): string {
  switch (phase) {
    case "looking":
      return "Looking for a newer version.";
    case "latest":
      return "This is the latest version.";
    case "ready":
      return `Version ${version ?? ""} is ready. The dock closes for a moment while it installs.`;
    case "unreachable":
      return "No answer. Check that this PC is online and try again.";
    case "refused":
      if (refusal?.kind === "noRoom") {
        return `There isn’t enough room on the disk for the update. It needs ${String(refusal.mb)} MB more.`;
      }
      return refusal?.kind === "held"
        ? "Another program is using Kaleo Dock’s files, maybe a virus scanner. Try again in a moment."
        : "The update couldn’t start. Nothing was changed.";
    case "waiting":
    case "off":
      return "Not checked since the dock started.";
  }
}

/** The last try that failed comes first, until a newer version is ready. */
function updateRowText(update: UpdateView, current: string): string {
  const { phase, version, failed } = update;
  if (!failed || (version && version !== failed.version)) {
    return updateText(update);
  }
  if (!failed.installed) {
    return `Version ${failed.version} couldn’t be installed, so ${current} is back. ${updateText(update)}`;
  }
  const back = `Version ${failed.version} didn’t start, so ${current} is back.`;
  return phase === "looking" || phase === "unreachable"
    ? `${back} ${updateText(update)}`
    : `${back} You get the next version once it’s out.`;
}

function UpdateRows({ core, view, update }: PageProps & { update: UpdateView }) {
  return (
    <>
      <Row
        title="Updates"
        text={updateRowText(update, view.version)}
        live
        control={({ describedby }) =>
          update.version ? (
            <Button
              primary
              describedby={describedby}
              onClick={core.update.restart}
            >
              Restart to update
            </Button>
          ) : (
            <Button
              off={update.phase === "looking"}
              describedby={describedby}
              onClick={core.update.check}
            >
              Check now
            </Button>
          )
        }
      />
      <ToggleRow
        title="Check for updates"
        text="At most once a day. A new version downloads quietly and waits until you restart."
        on={view.checkForUpdates}
        onChange={(checkForUpdates) => {
          core.change({ checkForUpdates });
        }}
      />
    </>
  );
}

export function AboutPage({ core, view }: PageProps) {
  const [copied, setCopied] = useState(false);
  const [noMail, setNoMail] = useState(false);
  const [address, setAddress] = useState(false);
  const update = useCoreValue(core.update.read, core.update.listen);
  // A build the owner hasn't turned updates on for doesn't mention them.
  const updates = update !== null && update.phase !== "off";
  return (
    <>
      <PageHead title="About" text={`Kaleo Dock ${view.version}${view.commit ? ` (${view.commit})` : ""}`} />
      <Rows>
        {updates && <UpdateRows core={core} view={view} update={update} />}
        <Row
          title="Website"
          text="Every widget and Scene, and where to buy a key."
          control={({ describedby }) => (
            <Button
              describedby={describedby}
              onClick={() => {
                core.license.open("buy");
              }}
            >
              Open kaleodock.com
            </Button>
          )}
        />
        <Row
          title="Send feedback"
          text={`An email to ${SUPPORT}, with your Kaleo Dock and Windows versions in it.`}
          control={({ describedby }) => (
            <Button
              describedby={describedby}
              onClick={() => {
                setAddress(false);
                void core
                  .writeFeedback()
                  .catch(() => false)
                  .then((answered) => {
                    setNoMail(!answered);
                  });
              }}
            >
              Write an email
            </Button>
          )}
        />
        {noMail && (
          <Row
            title={SUPPORT}
            text="No mail app answered. Copy the address and write from anywhere."
            control={({ describedby }) => (
              <Button
                describedby={describedby}
                onClick={() => {
                  core.copyAddress();
                  setAddress(true);
                }}
              >
                {address ? "Copied" : "Copy"}
              </Button>
            )}
          />
        )}
        <Row
          title="Diagnostics"
          text="Your settings and the last log lines, to paste in that email. Nothing is sent by itself."
          control={({ describedby }) => (
            <Button
              describedby={describedby}
              onClick={() => {
                core.copyDiagnostics();
                setCopied(true);
              }}
            >
              {copied ? "Copied" : "Copy diagnostics"}
            </Button>
          )}
        />
      </Rows>
      <Private>
        {updates
          ? "No account and no telemetry. Only the license check, the update check, the widgets you turn on and wallpapers you pick go online."
          : "No account and no telemetry. Only the license check, the widgets you turn on and wallpapers you pick go online."}
      </Private>
    </>
  );
}
