import type { ReactNode, RefObject, SyntheticEvent } from "react";
import {
  createContext,
  use,
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { createPortal } from "react-dom";
import { Icon } from "../design/Icon";
import { off, takeFocus } from "../focus";
import type {
  ActivateOutcome,
  FreeOutcome,
  LicenseDevices,
  LicenseLink,
  LicenseTrouble,
  LicenseView,
} from "../ipc/bindings";
import { useCoreValue } from "../ipc/useCoreValue";
import fan from "./fan.svg";
import { useRelease } from "./useRelease";
import {
  BUSY,
  NOT_RELEASED,
  OFFLINE,
  RELEASE,
  SUPPORT,
  UNREADABLE,
  daysLeft,
} from "./words";
import "./license.css";

export interface LicenseCore {
  read: () => Promise<LicenseView>;
  listen: (next: (view: LicenseView) => void) => Promise<() => void>;
  activate: (key: string) => Promise<ActivateOutcome>;
  /** Checks the saved key with the site now ("Try again"). */
  check: () => Promise<unknown>;
  free: () => Promise<FreeOutcome>;
  size: (height: number) => void;
  close: () => void;
  startDock: () => void;
  open: (link: LicenseLink) => void;
  /** Kaleo Dock was started a second time: the window came to the front. */
  onStartedAgain: (listener: () => void) => Promise<() => void>;
}

type Problem = Exclude<ActivateOutcome, "done">;

/** What the note under the key field says. */
type Notice = Problem | LicenseTrouble | "misread" | "notReleased";

/** Shown as soon as a key has a character no key ever uses. */
export const MISREAD = "Keys never use 0, 1, I, L, O or U.";

/**
 * With a key to check and the dock still on, held back by a full-screen app
 * (KD-282): nothing "starts by itself" then.
 */
const STILL_ON =
  "The dock stays until no app has the whole screen. If your key isn’t checked by then, your Windows taskbar comes back until it is.";

/** The same words as the window's title and text, and as a note. */
const CLOCK_WRONG = {
  title: "This PC’s clock is wrong",
  text: "Set the date and time, then Kaleo Dock starts by itself.",
  /** With the dock on: the key is checked again once an hour. */
  running:
    "Set the date and time, and Kaleo Dock activates your key within an hour. Your trial goes on until then.",
};
const NOT_SAVED = {
  title: "Kaleo Dock can’t save your license",
  text: "Check that the disk isn’t full.",
};
const TAKEN_OFF = {
  title: "This PC was taken off your license",
  text: "Enter your license key to use Kaleo Dock here again.",
};
/** The site doesn't know a key that worked here: our fault, not the user's. */
const UNCONFIRMED = {
  title: "We couldn’t confirm your key",
  text: "Your key is still saved on this PC. Kaleo Dock keeps asking the license server and starts by itself once it’s confirmed.",
  /** With the dock on: the key is checked again once an hour. */
  running: "It’s still saved on this PC, and Kaleo Dock asks again by itself.",
};
/**
 * The site turned the key off. That can be a payment that was disputed too,
 * so a refund is only named where the site names it.
 */
const REVOKED = {
  title: "This key is no longer active",
  text: `If you think that is wrong, write to us: ${SUPPORT}`,
  /** The key stays here and is asked about again. */
  back: "Once it is active again, Kaleo Dock starts by itself.",
  /** With the dock still on, as in STILL_ON. */
  held: "The dock stays until no app has the whole screen. Then your Windows taskbar comes back until the key is active again.",
};
const REFUNDED = {
  title: "Your license was refunded",
  text: "Its key no longer works. Enter another key to use Kaleo Dock here.",
};
/** Every spot of the key is taken. */
const RELEASE_ONE = "Release a PC in its Kaleo Dock Settings";
const PC_GONE = "If you don’t have that PC any more, write to us:";
const RELEASED = {
  title: "You released this PC",
  text: "Its spot on your key is free. Enter a license key to use Kaleo Dock here again.",
};
/** Why the key that was here is gone, by what the core says. */
const GONE = {
  takenOff: TAKEN_OFF,
  revoked: REVOKED,
  refunded: REFUNDED,
  released: RELEASED,
};
function isGone(what: Notice | null | undefined): what is keyof typeof GONE {
  return !!what && what in GONE;
}

const PROBLEMS: Record<
  Notice,
  {
    icon: "close-circle" | "alert-triangle";
    text: (devices: LicenseDevices | null, gated: boolean) => string;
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
      `This key is already active on ${String(devices?.max ?? 3)} PCs. ${RELEASE_ONE}, then try again. ${PC_GONE} ${SUPPORT}`,
  },
  offline: {
    icon: "alert-triangle",
    text: () => OFFLINE,
  },
  busy: {
    icon: "alert-triangle",
    text: () => BUSY,
  },
  clockWrong: {
    icon: "alert-triangle",
    text: (_, gated) =>
      `${CLOCK_WRONG.title}. ${gated ? CLOCK_WRONG.text : CLOCK_WRONG.running}`,
  },
  notSaved: {
    icon: "alert-triangle",
    text: () => `${NOT_SAVED.title}. ${NOT_SAVED.text}`,
  },
  notReleased: {
    icon: "alert-triangle",
    text: () => `${NOT_RELEASED} Your key stays here.`,
  },
  unconfirmed: {
    icon: "alert-triangle",
    text: () => `${UNCONFIRMED.title}. ${UNCONFIRMED.running}`,
  },
  takenOff: {
    icon: "alert-triangle",
    text: () => `${TAKEN_OFF.title}. ${TAKEN_OFF.text}`,
  },
  revoked: {
    icon: "close-circle",
    text: () => `${REVOKED.title}. ${REVOKED.text}`,
  },
  refunded: {
    icon: "close-circle",
    text: () => "This key was refunded, so it no longer works.",
  },
  released: {
    icon: "alert-triangle",
    text: () => `${RELEASED.title}. ${RELEASED.text}`,
  },
  unreadable: {
    icon: "alert-triangle",
    text: () => `${UNREADABLE.title}. ${UNREADABLE.text}`,
  },
  misread: {
    icon: "close-circle",
    text: () => MISREAD,
  },
};

/** Notes about the key itself; the others say nothing against it. */
const KEY_PROBLEMS: readonly Notice[] = [
  "wrongKey",
  "revoked",
  "refunded",
  "deviceLimit",
  "misread",
];

/** "2 of 3 PCs". */
export function pcs({ used, max }: LicenseDevices): string {
  return `${String(used)} of ${String(max)} PCs`;
}

/**
 * Whether typed or pasted text has a character no key uses: 0, 1, I, L, O
 * or U, in either case and in full width too. The "KD" prefix, dashes, spaces
 * and marks nobody sees don't count; the core leaves those out as well.
 */
export function misreadKey(text: string): boolean {
  const chars = text
    .normalize("NFKC")
    .toUpperCase()
    .replace(/[^0-9A-Z]/g, "");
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

/** Where [`Actions`] puts its buttons. */
const ActionsSlot = createContext<HTMLElement | null>(null);

/**
 * What a state asks the user to press. It stands under the part of the card
 * that scrolls on a screen too small for all of it, so it is always in view.
 */
function Actions({ children }: { children: ReactNode }) {
  const slot = use(ActionsSlot);
  return slot && createPortal(children, slot);
}

/** A note that comes is seen, also where the middle scrolls. */
function inView(note: HTMLElement | null) {
  note?.scrollIntoView({ block: "nearest" });
}

function Note({
  problem,
  about = "typed",
  devices = null,
  gated = false,
}: {
  problem: Notice;
  /** The key that was typed, or the one that is or was here. */
  about?: "typed" | "saved";
  devices?: LicenseDevices | null;
  gated?: boolean;
}) {
  const { icon, text } = PROBLEMS[problem];
  const gone = about === "saved" && isGone(problem) ? GONE[problem] : null;
  const wrong = !gone && KEY_PROBLEMS.includes(problem);
  return (
    <p className="kd-lic-note" role="alert" data-problem={problem} ref={inView}>
      <Icon
        name={gone ? "alert-triangle" : icon}
        size={16}
        tone={wrong ? "down" : "warn"}
      />
      <span>{gone ? `${gone.title}. ${gone.text}` : text(devices, gated)}</span>
    </p>
  );
}

/** The key field and Activate, with the last activation's problem. */
function KeyForm({
  core,
  label,
  problem,
  trouble = null,
  devices,
  gated,
  onProblem,
  onDone,
}: {
  core: LicenseCore;
  label: ReactNode;
  problem: Problem | null;
  /** What is in the way of the key already here, until one is typed. */
  trouble?: LicenseTrouble | null;
  devices: LicenseDevices | null;
  /** The dock is off until a key works. */
  gated: boolean;
  onProblem: (problem: Problem | null) => void;
  onDone: () => void;
}) {
  const [key, setKey] = useState("");
  const [busy, setBusy] = useState(false);
  const field = useRef<HTMLInputElement>(null);
  const action = useRef<HTMLButtonElement>(null);
  const misread = misreadKey(key);
  const notice: Notice | null = misread ? "misread" : (problem ?? trouble);
  const saved = !misread && !problem && isGone(notice);
  const invalid = !saved && notice !== null && KEY_PROBLEMS.includes(notice);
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
        else {
          onProblem(outcome);
          // Back to what has to be put right, unless the user went elsewhere.
          if (document.activeElement === action.current)
            field.current?.focus({ preventScroll: true });
        }
      });
  };
  return (
    <form className="kd-lic-form" id="kd-lic-form" onSubmit={submit}>
      <label className="kd-lic-field-label" htmlFor="kd-lic-key">
        {label}
      </label>
      <div className="kd-lic-field" data-error={invalid}>
        <Icon name="key" size={16} />
        <input
          ref={field}
          id="kd-lic-key"
          className="kd-lic-input"
          value={key}
          placeholder="KD-XXXX-XXXX-XXXX-XXXX"
          autoComplete="off"
          spellCheck={false}
          // A key has 22 characters. Pasted, it can have as many invisible
          // ones, which must not push its end out.
          maxLength={120}
          // The box is what this window is opened for: a key typed or
          // pasted right away goes in, with no click first.
          autoFocus
          aria-invalid={invalid}
          onChange={(event) => {
            setKey(event.target.value);
          }}
        />
      </div>
      {notice && (
        <Note
          problem={notice}
          about={saved ? "saved" : "typed"}
          devices={devices}
          gated={gated}
        />
      )}
      {!notice && devices && (
        <p className="kd-lic-devices">Your key is on {pcs(devices)}.</p>
      )}
      <Actions>
        <button
          ref={action}
          type="submit"
          form="kd-lic-form"
          className="kd-lic-action"
          disabled={misread || key.trim() === ""}
          {...off(busy)}
        >
          {busy ? "Activating" : "Activate"}
        </button>
      </Actions>
    </form>
  );
}

function Success({
  core,
  max,
  devices,
  gated,
}: {
  core: LicenseCore;
  max: number;
  devices: LicenseDevices | null;
  /** The dock is off, and starts from here. */
  gated: boolean;
}) {
  return (
    <>
      <span className="kd-lic-mark">
        <Icon name="check-circle" size={24} />
      </span>
      <h1 className="kd-lic-title" id="kd-lic-set">
        You’re all set
      </h1>
      <p className="kd-lic-body" id="kd-lic-set-text">
        Kaleo Dock is active on this PC.
        {gated &&
          " When the dock starts, your taskbar tucks away. Quit Kaleo Dock and it comes back."}
      </p>
      <Actions>
        {/* The keyboard goes on to it, and Narrator reads the news with it. */}
        <button
          ref={takeFocus}
          type="button"
          className="kd-lic-mark-button"
          aria-describedby="kd-lic-set kd-lic-set-text"
          onClick={gated ? core.startDock : core.close}
        >
          {gated ? "Start Kaleo Dock" : "Done"}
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
      </Actions>
    </>
  );
}

function Licensed({ core, view }: { core: LicenseCore; view: LicenseView }) {
  const { asking, busy, failed, focusAsk, focusKeep, ask, keep, release } =
    useRelease(core.free);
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
        {asking ? (
          <div
            className="kd-lic-release"
            role="group"
            aria-labelledby="kd-lic-release"
            aria-describedby="kd-lic-release-text"
          >
            <p className="kd-lic-key-hint" id="kd-lic-release">
              {RELEASE.title}
            </p>
            <p className="kd-lic-body" id="kd-lic-release-text">
              {RELEASE.text}
            </p>
            <div className="kd-lic-answers">
              <button
                type="button"
                className="kd-lic-secondary"
                {...off(busy, release)}
              >
                Release
              </button>
              <button
                ref={focusKeep}
                type="button"
                className="kd-lic-secondary"
                {...off(busy, keep)}
              >
                Keep
              </button>
            </div>
          </div>
        ) : (
          <div>
            <button
              ref={focusAsk}
              type="button"
              className="kd-lic-secondary"
              onClick={ask}
            >
              Release this PC
            </button>
          </div>
        )}
      </div>
      {failed && (
        <Note problem={failed === "unconfirmed" ? "notReleased" : failed} />
      )}
      <p className="kd-lic-privacy">
        <Icon name="lock" size={16} />
        <span>
          The license check sends only your key and an anonymous device ID.
        </span>
      </p>
    </>
  );
}

/** A state the user can only wait out or put right outside Kaleo. */
function Waiting({
  title,
  text,
  keyHint,
}: {
  title: string;
  text: string;
  keyHint: string | null;
}) {
  return (
    <>
      <h1 className="kd-lic-title">{title}</h1>
      <p className="kd-lic-body">{text}</p>
      {keyHint ? <p className="kd-lic-field-label">Key {keyHint}</p> : null}
    </>
  );
}

/** "Try again": the saved key is checked with the site now. */
function TryAgain({ core }: { core: LicenseCore }) {
  const [busy, setBusy] = useState(false);
  return (
    <Actions>
      <button
        type="button"
        className="kd-lic-secondary kd-lic-tall"
        {...off(busy, () => {
          setBusy(true);
          void core
            .check()
            .catch(() => undefined)
            .then(() => {
              setBusy(false);
            });
        })}
      >
        {busy ? "Trying" : "Try again"}
      </button>
    </Actions>
  );
}

/**
 * What the window says changed, and the button that had the focus went with
 * it: the new title gets it, so it is read. A key field takes it by itself.
 */
function FocusOnNews({
  state,
  card,
}: {
  state: string;
  card: RefObject<HTMLElement | null>;
}) {
  const was = useRef(state);
  useEffect(() => {
    if (was.current === state) return;
    was.current = state;
    const title = card.current?.querySelector<HTMLElement>(".kd-lic-title");
    title?.setAttribute("tabindex", "-1");
    takeFocus(title ?? null);
  }, [state, card]);
  return null;
}

function trialLeft(view: LicenseView): string {
  return `Free trial: ${view.ends ? `ends ${view.ends}` : daysLeft(view.daysLeft)}`;
}

/**
 * The license window (Figma 640:46671 and 687:63742): the trial's days and
 * the key field while the trial runs, "Your 7 days are up" once it ended
 * with no key, "You’re all set" after activation, and the key with "Release
 * this PC" once licensed. What is in the way of a saved key (no
 * connection, a wrong clock, a full disk, too many PCs, or a site that
 * doesn't know it) and why a key is gone (this PC taken off it or released,
 * or a refund) have their own words, never "the trial is over", and nothing
 * there offers to buy one. It tells the window its height so the window fits
 * the card. Where the screen has less than that (Windows' text size makes it
 * up to 2.25 times as large), the middle scrolls: the close button, what
 * there is to press and the links stay in view.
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
  const all = useRef<HTMLDivElement>(null);
  const [slot, setSlot] = useState<HTMLElement | null>(null);

  useLayoutEffect(() => {
    const node = card.current;
    const inner = all.current;
    const scroller = inner?.parentElement;
    if (!node || !inner || !scroller || !view) return;
    // The card with all of its middle, however much of it shows now.
    const tell = () => {
      const height = (element: Element) =>
        element.getBoundingClientRect().height;
      core.size(Math.ceil(height(node) - height(scroller) + height(inner)));
      // The key field takes the keyboard as it comes: it is seen then, and
      // so is what is said about the key under it.
      const field = document.activeElement;
      if (field instanceof HTMLInputElement && inner.contains(field)) {
        field.parentElement?.scrollIntoView({ block: "nearest" });
        inView(inner.querySelector(".kd-lic-note"));
      }
    };
    tell();
    if (typeof ResizeObserver === "undefined") return;
    const watch = new ResizeObserver(tell);
    watch.observe(node);
    watch.observe(scroller);
    watch.observe(inner);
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

  // To the key box. "Your 7 days are up" has none until it is asked for;
  // the box takes the cursor by itself as it comes.
  const toKey = useCallback(() => {
    if (card.current?.dataset.state === "ended") setEntering(true);
    else
      card.current
        ?.querySelector<HTMLInputElement>(".kd-lic-input")
        ?.focus({ preventScroll: true });
  }, []);

  useEffect(() => {
    let stop: (() => void) | null = null;
    let gone = false;
    void core.onStartedAgain(toKey).then((unlisten) => {
      if (gone) unlisten();
      else stop = unlisten;
    });
    return () => {
      gone = true;
      stop?.();
    };
  }, [core, toKey]);

  // A press on the bare card, as the one that brings the window forward from
  // behind another, leaves the cursor in the key box: a key can be pasted.
  // The support address stays a text to select, the scroll bar a bar.
  useEffect(() => {
    const onPress = (event: MouseEvent) => {
      const at = event.target;
      if (!(at instanceof Element) || at.matches(".kd-lic-scroll")) return;
      if (!at.closest("button, input, label, .kd-lic-address"))
        event.preventDefault();
    };
    window.addEventListener("mousedown", onPress);
    return () => {
      window.removeEventListener("mousedown", onPress);
    };
  }, []);

  if (!view) return null;
  const done = () => {
    setActivated(true);
  };
  // The browser comes over the window. Whoever comes back has a key.
  const buy = () => {
    core.open("buy");
    toKey();
  };
  const support = () => {
    core.open("support");
  };

  let content: ReactNode;
  // Nothing is sold to a PC that holds or held a paid license.
  const buyOr = (words: string) =>
    view.paid ? null : <LinkButton onClick={buy}>{words}</LinkButton>;
  let foot: ReactNode = (
    <Foot
      left={buyOr("Buy a license")}
      right={<LinkButton onClick={support}>Contact support</LinkButton>}
    />
  );
  const supportOnly = (
    <Foot
      left={null}
      right={<LinkButton onClick={support}>Contact support</LinkButton>}
    />
  );
  const gone = isGone(view.trouble) ? GONE[view.trouble] : null;
  let state: string;
  if (activated) {
    state = "success";
    foot = null;
    content = (
      <Success
        core={core}
        max={view.max}
        devices={view.devices ?? null}
        gated={view.gated}
      />
    );
  } else if (view.trouble === "unreadable") {
    // Perhaps a paid key, and nobody can tell: no trial days, no "your 7
    // days are up", with the dock on or off.
    state = "unreadable";
    content = (
      <>
        <h1 className="kd-lic-title">{UNREADABLE.title}</h1>
        <p className="kd-lic-body">{UNREADABLE.text}</p>
        <KeyForm
          core={core}
          label="License key"
          problem={problem}
          devices={null}
          gated={view.gated}
          onProblem={setProblem}
          onDone={done}
        />
      </>
    );
  } else if (view.gated && view.trouble === "notSaved") {
    // Activated, but a new copy of the app wouldn't find the key yet. It is
    // saved again by itself, and then the dock starts.
    state = "waiting";
    content = <Waiting {...NOT_SAVED} keyHint={view.keyHint ?? null} />;
    foot = supportOnly;
  } else if (view.standing === "licensed") {
    state = "licensed";
    foot = null;
    content = <Licensed core={core} view={view} />;
  } else if (view.standing === "check" && view.trouble === "deviceLimit") {
    // Other PCs took every spot: free one there, or type another key.
    state = "full";
    content = (
      <>
        <h1 className="kd-lic-title">
          Your key is on {view.devices?.used ?? 3} other PCs
        </h1>
        <p className="kd-lic-body">
          {RELEASE_ONE}, then try again. Or enter another key.
        </p>
        <p className="kd-lic-body">
          {PC_GONE} <span className="kd-lic-address">{SUPPORT}</span>
        </p>
        <KeyForm
          core={core}
          label="License key"
          problem={problem}
          devices={null}
          gated={view.gated}
          onProblem={setProblem}
          onDone={done}
        />
        <TryAgain core={core} />
      </>
    );
  } else if (
    (view.standing === "check" && view.trouble === "unconfirmed") ||
    (view.standing === "ended" && view.trouble === "revoked" && view.keyHint)
  ) {
    // The key worked here, and now the site doesn't know it or turned it off.
    // It is asked for again by itself; another key can be typed too.
    const off = view.trouble === "revoked";
    state = off ? "off" : "unconfirmed";
    content = (
      <>
        <Waiting
          title={off ? REVOKED.title : UNCONFIRMED.title}
          text={
            view.gated
              ? off
                ? REVOKED.back
                : UNCONFIRMED.text
              : off
                ? REVOKED.held
                : `Your key is still saved on this PC, and Kaleo Dock keeps asking the license server. ${STILL_ON}`
          }
          keyHint={view.keyHint ?? null}
        />
        <p className="kd-lic-body">
          {off
            ? "If you think that is wrong, write to us: "
            : "If this goes on, write to "}
          <span className="kd-lic-address">{SUPPORT}</span>
          {off ? null : "."}
        </p>
        {entering && (
          <KeyForm
            core={core}
            label="License key"
            problem={problem}
            devices={null}
            gated={view.gated}
            onProblem={setProblem}
            onDone={done}
          />
        )}
        <TryAgain core={core} />
      </>
    );
    foot = (
      <Foot
        left={
          entering ? null : (
            <LinkButton
              onClick={() => {
                setEntering(true);
              }}
            >
              Enter another key
            </LinkButton>
          )
        }
        right={<LinkButton onClick={support}>Contact support</LinkButton>}
      />
    );
  } else if (view.standing === "check") {
    // A saved key whose token can't be used: never "the trial is over", no
    // Buy, no retyping. The app checks the key and starts the dock by itself.
    state = "check";
    const then = view.gated
      ? "The dock starts by itself when it’s done."
      : STILL_ON;
    content =
      view.trouble === "clockWrong" ? (
        <Waiting
          title={CLOCK_WRONG.title}
          text={
            view.gated
              ? CLOCK_WRONG.text
              : `Set the date and time, so Kaleo Dock can check your key. ${STILL_ON}`
          }
          keyHint={view.keyHint ?? null}
        />
      ) : view.trouble === "offline" ? (
        <Waiting
          title="Connect once to check your license"
          text={`Kaleo Dock hasn’t been online for a while. Connect to the internet once and check this PC’s date, so Kaleo Dock can check your key. ${then}`}
          keyHint={view.keyHint ?? null}
        />
      ) : (
        <Waiting
          title="Checking your license"
          text={`Kaleo Dock is checking your key with the license server. ${then}`}
          keyHint={view.keyHint ?? null}
        />
      );
    foot = supportOnly;
  } else if (view.standing === "ended" && gone) {
    state = "key";
    content = (
      <>
        <h1 className="kd-lic-title">{gone.title}</h1>
        <p className="kd-lic-body">{gone.text}</p>
        <KeyForm
          core={core}
          label="License key"
          problem={problem}
          devices={view.devices ?? null}
          gated={view.gated}
          onProblem={setProblem}
          onDone={done}
        />
      </>
    );
  } else if (view.standing === "ended" && !entering) {
    state = "ended";
    content = (
      <>
        <h1 className="kd-lic-title">Your 7 days are up</h1>
        <p className="kd-lic-body">
          {view.gated
            ? "Your Windows taskbar is already back. Buy a license, or enter the key you have, and the dock returns just as you left it."
            : "Your Windows taskbar comes back once no app has the whole screen. Buy a license, or enter the key you have, and the dock stays."}
        </p>
        {view.clockJumped && (
          <p className="kd-lic-body">If that’s too early, write to us.</p>
        )}
        <Actions>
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
              Enter license key
            </button>
          </div>
        </Actions>
      </>
    );
    foot = (
      <Foot
        left={buyOr("14-day refund after you buy")}
        right={<LinkButton onClick={support}>Contact support</LinkButton>}
      />
    );
  } else if (view.standing === "trial" && !entering) {
    state = "trial";
    content = (
      <>
        <h1 className="kd-lic-title">{trialLeft(view)}</h1>
        <p className="kd-lic-body">
          Every feature works until it ends. Enter a key any time to keep going,
          nothing to reinstall.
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
            aria-valuetext={`Day ${String(view.day)} of 7`}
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
          trouble={view.trouble === "offline" ? null : (view.trouble ?? null)}
          devices={view.devices ?? null}
          gated={view.gated}
          onProblem={setProblem}
          onDone={done}
        />
      </>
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
          gated={view.gated}
          onProblem={setProblem}
          onDone={done}
        />
      </>
    );
  }

  return (
    <div className="kd-lic" ref={card} data-state={state}>
      <FocusOnNews state={state} card={card} />
      <Head onClose={core.close} />
      <div className="kd-lic-scroll">
        <div className="kd-lic-main" ref={all}>
          <ActionsSlot value={slot}>{content}</ActionsSlot>
        </div>
      </div>
      <div className="kd-lic-actions" ref={setSlot} />
      {foot}
    </div>
  );
}
