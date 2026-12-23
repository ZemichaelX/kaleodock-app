import type { ReactNode, SyntheticEvent } from "react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { Icon } from "../design/Icon";
import type {
  ActivateOutcome,
  LicenseDevices,
  LicenseLink,
  LicenseView,
} from "../ipc/bindings";
import { useCoreValue } from "../ipc/useCoreValue";
import fan from "./fan.svg";
import "./license.css";

/** The launch price, as docs/decisions.md has it. */

export interface LicenseCore {
  read: () => Promise<LicenseView>;
  listen: (next: (view: LicenseView) => void) => Promise<() => void>;
  activate: (key: string) => Promise<ActivateOutcome>;
  free: () => Promise<boolean>;
  size: (height: number) => void;
  close: () => void;
  startDock: () => void;
  open: (link: LicenseLink) => void;
}

type Problem = Exclude<ActivateOutcome, "done">;

/** What the note under the key field says. */
type Notice = Problem | "misread";

/** Shown as soon as a key has a character no key ever uses. */
export const MISREAD = "Keys never use 0, 1, I, L, O or U.";

const PROBLEMS: Record<
  Notice,
  {
    icon: "close-circle" | "alert-triangle";
    text: (devices: LicenseDevices | null) => string;
  }
> = {
  wrongKey: {
    icon: "close-circle",
    text: () =>
      "That key didn’t work. Check it against your email and try again.",
  },
  deviceLimit: {
    icon: "close-circle",
    text: (devices) =>
      `This key is already active on ${devices ? pcs(devices) : "3 PCs"}. Remove a PC in Kaleo Dock settings on one of them, or contact support.`,
  },
  offline: {
    icon: "alert-triangle",
    text: () =>
      "Can’t reach the license server. Check your connection and try again. Your key stays here.",
  },
  misread: {
    icon: "close-circle",
    text: () => MISREAD,
  },
};

/** "2 of 3 PCs". */
export function pcs({ used, max }: LicenseDevices): string {
  return `${String(used)} of ${String(max)} PCs`;
}

/**
 * Whether typed or pasted text has a character no key uses: 0, 1, I, L, O
 * or U, in either case. The "KD" prefix, dashes and spaces don't count.
 */
export function misreadKey(text: string): boolean {
  const chars = text.toUpperCase().replace(/[\s\u2010-\u2015\u2212-]/g, "");
  const body = chars.startsWith("KD") ? chars.slice(2) : chars;
  return /[01ILOU]/.test(body);
}

function Head({ onClose }: { onClose: () => void }) {
  return (
    <div className="kd-lic-head">
      <img className="kd-lic-logo" src={fan} alt="" width={24} height={24} />
      <p className="kd-lic-name">Kaleo Dock</p>
      <button
        type="button"
        className="kd-lic-close"
        aria-label="Close"
        onClick={onClose}
      >
        <Icon name="close" size={16} />
      </button>
    </div>
  );
}

function Foot({ left, right }: { left: ReactNode; right: ReactNode }) {
  return (
    <div className="kd-lic-foot">
      {left}
      {right}
    </div>
  );
}

function LinkButton({
  children,
  onClick,
}: {
  children: ReactNode;
  onClick: () => void;
}) {
  return (
    <button type="button" className="kd-lic-link" onClick={onClick}>
      {children}
    </button>
  );
}

function Note({
  problem,
  devices = null,
}: {
  problem: Notice;
  devices?: LicenseDevices | null;
}) {
  const { icon, text } = PROBLEMS[problem];
  return (
    <p className="kd-lic-note" role="alert" data-problem={problem}>
      <Icon
        name={icon}
        size={16}
        tone={problem === "offline" ? "warn" : "down"}
      />
      <span>{text(devices)}</span>
    </p>
  );
}

/** The key field and Activate, with the last activation's problem. */
function KeyForm({
  core,
  label,
  problem,
  devices,
  onProblem,
  onDone,
}: {
  core: LicenseCore;
  label: ReactNode;
  problem: Problem | null;
  devices: LicenseDevices | null;
  onProblem: (problem: Problem | null) => void;
  onDone: () => void;
}) {
  const [key, setKey] = useState("");
  const [busy, setBusy] = useState(false);
  const misread = misreadKey(key);
  const notice: Notice | null = misread ? "misread" : problem;
  const invalid = notice !== null && notice !== "offline";
  const submit = (event: SyntheticEvent) => {
    event.preventDefault();
    if (busy || misread) return;
    setBusy(true);
    onProblem(null);
    void core
      .activate(key)
      .catch((): ActivateOutcome => "offline")
      .then((outcome) => {
        setBusy(false);
        if (outcome === "done") onDone();
        else onProblem(outcome);
      });
  };
  return (
    <form className="kd-lic-form" onSubmit={submit}>
      <label className="kd-lic-field-label" htmlFor="kd-lic-key">
        {label}
      </label>
      <div className="kd-lic-field" data-error={invalid}>
        <Icon name="key" size={16} />
        <input
          id="kd-lic-key"
          className="kd-lic-input"
          value={key}
          placeholder="KD-XXXX-XXXX-XXXX-XXXX"
          autoComplete="off"
          spellCheck={false}
          maxLength={40}
          // The box is what this window is opened for: a key typed or
          // pasted right away goes in, with no click first.
          autoFocus
          aria-invalid={invalid}
          onChange={(event) => {
            setKey(event.target.value);
          }}
        />
      </div>
      {notice && <Note problem={notice} devices={devices} />}
      {!notice && devices && (
        <p className="kd-lic-devices">Your key is on {pcs(devices)}.</p>
      )}
      <button
        type="submit"
        className="kd-lic-action"
        disabled={busy || misread || key.trim() === ""}
      >
        {busy ? "Activating" : "Activate"}
      </button>
    </form>
  );
}

function Success({
  core,
  max,
  devices,
}: {
  core: LicenseCore;
  max: number;
  devices: LicenseDevices | null;
}) {
  return (
    <>
      <span className="kd-lic-mark">
        <Icon name="check-circle" size={24} />
      </span>
      <h1 className="kd-lic-title">You’re all set</h1>
      <p className="kd-lic-body">
        Kaleo Dock is active on this PC. When the dock starts, your taskbar
        tucks away. Close Kaleo Dock and it comes back.
      </p>
      <button
        type="button"
        className="kd-lic-mark-button"
        onClick={core.startDock}
      >
        Start Kaleo Dock
      </button>
      {devices ? (
        <p className="kd-lic-body kd-lic-centre">
          Your key is on {pcs(devices)}.
        </p>
      ) : (
        max > 0 && (
          <p className="kd-lic-body kd-lic-centre">
            Your key works on up to {max} PCs.
          </p>
        )
      )}
    </>
  );
}

function Licensed({ core, view }: { core: LicenseCore; view: LicenseView }) {
  const [busy, setBusy] = useState(false);
  const [offline, setOffline] = useState(false);
  const free = () => {
    setBusy(true);
    setOffline(false);
    void core
      .free()
      .catch(() => false)
      .then((freed) => {
        setBusy(false);
        setOffline(!freed);
      });
  };
  return (
    <>
      <h1 className="kd-lic-title">License</h1>
      <p className="kd-lic-body">
        Your key works on up to {view.max} PCs, with every future update.
      </p>
      <div className="kd-lic-well">
        <span className="kd-lic-chip">
          <span className="kd-lic-dot" aria-hidden="true" />
          Licensed
        </span>
        <p className="kd-lic-key-hint">{view.keyHint}</p>
        {view.devices && (
          <p className="kd-lic-devices">On {pcs(view.devices)}</p>
        )}
        <div>
          <button
            type="button"
            className="kd-lic-secondary"
            disabled={busy}
            onClick={free}
          >
            Free this PC
          </button>
        </div>
      </div>
      {offline && <Note problem="offline" />}
      <p className="kd-lic-privacy">
        <Icon name="lock" size={16} />
        <span>
          The license check sends only your key and an anonymous device ID.
        </span>
      </p>
    </>
  );
}

function days(left: number): string {
  if (left === 0) return "Free trial: last day";
  return `Free trial: ${String(left)} ${left === 1 ? "day" : "days"} left`;
}

/**
 * The license window (Figma 640:46671 and 687:63742): the trial's days and
 * the key field while the trial runs, "Your 7 days are up" once it ended
 * with no key, "You’re all set" after activation, and the key with "Free
 * this PC" once licensed. It tells the window its height so the window
 * fits the card.
 */
export function LicenseWindow({
  core,
  view: fixed,
}: {
  core: LicenseCore;
  view?: LicenseView;
}) {
  const heard = useCoreValue(core.read, core.listen);
  const view = fixed ?? heard;
  const [entering, setEntering] = useState(false);
  const [problem, setProblem] = useState<Problem | null>(null);
  const [activated, setActivated] = useState(false);
  const card = useRef<HTMLDivElement>(null);

  useLayoutEffect(() => {
    const node = card.current;
    if (!node || !view) return;
    const tell = () => {
      core.size(Math.ceil(node.getBoundingClientRect().height));
    };
    tell();
    if (typeof ResizeObserver === "undefined") return;
    const watch = new ResizeObserver(tell);
    watch.observe(node);
    return () => {
      watch.disconnect();
    };
  }, [core, view]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") core.close();
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, [core]);

  if (!view) return null;
  const done = () => {
    setActivated(true);
  };
  const buy = () => {
    core.open("buy");
  };
  const support = () => {
    core.open("support");
  };

  let content: ReactNode;
  let foot: ReactNode = (
    <Foot
      left={<LinkButton onClick={buy}>Buy a license</LinkButton>}
      right={<LinkButton onClick={support}>Contact support</LinkButton>}
    />
  );
  let state: string;
  if (activated) {
    state = "success";
    foot = null;
    content = (
      <Success core={core} max={view.max} devices={view.devices ?? null} />
    );
  } else if (view.standing === "licensed") {
    state = "licensed";
    foot = null;
    content = <Licensed core={core} view={view} />;
  } else if (view.standing === "check") {
    // A saved key whose token ran out: never "the trial is over", no Buy,
    // no retyping. The app checks the key and starts the dock by itself.
    state = "check";
    content = (
      <>
        <h1 className="kd-lic-title">
          {view.unreached ? "Connect once to check your license" : "Checking your license"}
        </h1>
        <p className="kd-lic-body">
          {view.unreached
            ? "Kaleo Dock hasn’t been online for a while. Connect this PC to the internet once so it can check your key. The dock starts by itself when it’s done."
            : "Kaleo Dock is checking your key with the license server. The dock starts by itself when it’s done."}
        </p>
        {view.keyHint ? (
          <p className="kd-lic-field-label">Key {view.keyHint}</p>
        ) : null}
      </>
    );
    foot = (
      <Foot
        left={null}
        right={<LinkButton onClick={support}>Contact support</LinkButton>}
      />
    );
  } else if (view.standing === "ended" && !entering) {
    state = "ended";
    content = (
      <>
        <h1 className="kd-lic-title">Your 7 days are up</h1>
        <p className="kd-lic-body">
          Your Windows taskbar is already back. Buy a license, or enter the key
          you have, and the dock returns just as you left it.
        </p>
        <div className="kd-lic-pair">
          <button type="button" className="kd-lic-mark-button" onClick={buy}>
            Buy a license
          </button>
          <button
            type="button"
            className="kd-lic-secondary kd-lic-tall"
            onClick={() => {
              setEntering(true);
            }}
          >
            Enter key
          </button>
        </div>
      </>
    );
    foot = (
      <Foot
        left={
          <LinkButton onClick={buy}>14-day refund after you buy</LinkButton>
        }
        right={<LinkButton onClick={support}>Contact support</LinkButton>}
      />
    );
  } else if (view.standing === "trial" && !entering) {
    state = "trial";
    content = (
      <>
        <h1 className="kd-lic-title">{days(view.daysLeft)}</h1>
        <p className="kd-lic-body">
          Every feature works until the end of day 7. Enter a key any time to
          keep going, nothing to reinstall.
        </p>
        <div className="kd-lic-meter-block">
          <p className="kd-lic-field-label">Day {view.day} of 7</p>
          <div
            className="kd-lic-meter"
            role="meter"
            aria-label="Free trial"
            aria-valuemin={0}
            aria-valuemax={7}
            aria-valuenow={view.day}
          >
            <span
              style={{
                transform: `scaleX(${String(Math.min(view.day, 7) / 7)})`,
              }}
            />
          </div>
        </div>
        <KeyForm
          core={core}
          label="License key"
          problem={problem}
          devices={view.devices ?? null}
          onProblem={setProblem}
          onDone={done}
        />
      </>
    );
    foot = (
      <Foot
        left={<LinkButton onClick={buy}>Buy a license</LinkButton>}
        right={<LinkButton onClick={support}>Contact support</LinkButton>}
      />
    );
  } else {
    state = problem ?? "key";
    content = (
      <>
        <h1 className="kd-lic-title">Enter your license key</h1>
        <p className="kd-lic-body">
          Find your key in the email from Kaleo Dock, or on the page after
          checkout. Your taskbar stays as it is until you activate.
        </p>
        <KeyForm
          core={core}
          label="License key"
          problem={problem}
          devices={view.devices ?? null}
          onProblem={setProblem}
          onDone={done}
        />
      </>
    );
  }

  return (
    <div className="kd-lic" ref={card} data-state={state}>
      <div className="kd-lic-main" data-success={state === "success"}>
        <Head onClose={core.close} />
        {content}
      </div>
      {foot}
    </div>
  );
}
