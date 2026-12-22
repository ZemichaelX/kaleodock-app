// What the four OBS widgets share: the core they ask
// (src-tauri/src/online/obs.rs), setting OBS up, and the figures' words.
// All of it stays on this PC.
import type { ReactNode } from "react";
import { useCallback, useEffect, useRef, useState } from "react";
import { Icon } from "../../design/Icon";
import type { IconName } from "../../design/icons";
import type {
  CalendarView,
  ObsAccount_Serialize as ObsAccount,
  ObsAction,
  ObsStatus_Serialize as ObsStatus,
  ObsStream,
  WidgetSize,
} from "../../ipc/bindings";
import { useCoreValue } from "../../ipc/useCoreValue";
import { Connected } from "./Connect";
import type { ServiceLook } from "./Connect";
import { useOnline } from "./core";
import type { Reading } from "./core";

export type { ObsAccount, ObsStatus };

/** The OBS widgets' commands. Every function stays the same one, so hooks can depend on it. */
export interface ObsCore {
  account: () => Promise<ObsAccount>;
  onAccount: (listener: (account: ObsAccount) => void) => Promise<() => void>;
  connect: (port: number, password: string) => void;
  /** Forgets OBS and its password. */
  disconnect: () => void;
  status: () => Promise<Reading<ObsStatus>>;
  /** Presses a button in OBS; whether OBS did it. */
  act: (action: ObsAction) => Promise<boolean>;
}

export interface ObsWidgetProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  core: ObsCore;
  takeKeyboard: () => void;
  /** For tests and the design shots: the time now. */
  now?: number | undefined;
}

/** The port OBS suggests. */
const PORT = 4455;
/** OBS is on this PC: a look every two seconds while it is live is nothing. */
const SOONEST = 1_000;

/** OBS doesn't depend on the network, so it coming back changes nothing. */
const nothing = () => Promise.resolve();

export function useObs(core: ObsCore, on = true): Reading<ObsStatus> | null {
  return useOnline(on ? core.status : null, nothing, SOONEST);
}

const look = (icon: "broadcast" | "upload" | "alert-triangle" | "record"): ServiceLook => ({
  name: "OBS",
  logo: (size) => <Icon name={icon} size={size} />,
});

/** Each widget's look: its own icon, as its Connect card in Figma has. */
export const OBS = {
  timer: look("broadcast"),
  bitrate: look("upload"),
  dropped: look("alert-triangle"),
  recording: look("record"),
};

export interface SetUpWords {
  /** The heading at S, and at M and L. */
  head: [string, string];
  /** "Set up OBS to see your bitrate." */
  short: string;
}

const HOW = "In OBS, open Tools, then WebSocket Server Settings. Turn it on and paste the password here.";

function wrong(account: ObsAccount, small: boolean): string | null {
  if (account.state === "ended") return small ? "OBS has a new password." : "OBS has a new password. Paste it here.";
  if (account.state !== "out") return null;
  switch (account.failure) {
    case "notReached":
      return small ? "OBS not reached." : "OBS not reached. Is it open, with its WebSocket server on?";
    case "password":
      return small ? "Wrong password." : "OBS did not take that password.";
    case "notKept":
      return small ? "Not saved." : "Windows did not keep the password. Try again.";
    case null:
      return null;
  }
}

/** Where the password goes. It is sent to the core once and never comes back. */
function PasswordForm({
  core,
  account,
  size,
  takeKeyboard,
  onBack,
}: {
  core: ObsCore;
  account: ObsAccount;
  size: WidgetSize;
  takeKeyboard: () => void;
  onBack: () => void;
}) {
  const [password, setPassword] = useState("");
  const [port, setPort] = useState(String(PORT));
  // What went wrong is said until the user types again, and only for a try made here.
  const [tried, setTried] = useState(account.state === "ended");
  const field = useRef<HTMLInputElement>(null);
  const asking = account.state === "asking";
  useEffect(() => {
    takeKeyboard();
    field.current?.focus();
  }, [takeKeyboard]);

  const number = Number(port);
  const valid = Number.isInteger(number) && number > 0 && number < 65_536;
  const failed = tried ? wrong(account, size === "S") : null;
  return (
    <form
      className="kd-agenda-form"
      data-size={size}
      onSubmit={(event) => {
        event.preventDefault();
        if (asking || !valid) return;
        setTried(true);
        core.connect(number, password);
      }}
      onKeyDown={(event) => {
        if (event.key === "Escape") onBack();
      }}
    >
      {size === "L" && <span className="kd-w-body kd-on-quiet">{HOW}</span>}
      <div className="kd-on-fields">
        <label className="kd-agenda-field" data-failed={failed ? "" : undefined}>
          <input
            ref={field}
            className="kd-w-label"
            type="password"
            autoComplete="off"
            aria-label="WebSocket server password"
            placeholder="Password"
            value={password}
            readOnly={asking}
            onChange={(event) => {
              setPassword(event.target.value);
              setTried(false);
            }}
          />
        </label>
        {size !== "S" && (
          <label className="kd-agenda-field kd-on-port" data-failed={valid ? undefined : ""}>
            <span className="kd-w-label">Port</span>
            <input
              className="kd-w-label"
              type="text"
              inputMode="numeric"
              maxLength={5}
              aria-label="WebSocket server port"
              value={port}
              readOnly={asking}
              onChange={(event) => {
                setPort(event.target.value);
                setTried(false);
              }}
            />
          </label>
        )}
      </div>
      <span
        className={size === "S" ? "kd-w-caption kd-agenda-note" : "kd-w-caption kd-agenda-note kd-on-wrap"}
        role="status"
        data-failed={failed ? "" : undefined}
      >
        {asking ? "Connecting" : (failed ?? (size === "M" ? "In OBS: Tools, WebSocket Server Settings." : ""))}
      </span>
      <div className="kd-agenda-buttons">
        <button type="button" className="kd-wbtn kd-w-title" onClick={onBack}>
          Back
        </button>
        <button type="submit" className="kd-wbtn kd-w-title" data-primary="" disabled={asking || !valid}>
          {!failed ? "Connect" : size === "S" ? "Retry" : "Try again"}
        </button>
      </div>
    </form>
  );
}

/**
 * OBS in front of a widget: not set up (Figma's State=Connect), the form
 * for its password, then the widget. The widget's heading opens the card
 * that forgets OBS.
 */
export function WithObs({
  core,
  size,
  look: { logo },
  words,
  takeKeyboard,
  children,
}: {
  core: ObsCore;
  size: WidgetSize;
  look: ServiceLook;
  words: SetUpWords;
  takeKeyboard: () => void;
  children: (openAccount: () => void) => ReactNode;
}) {
  const account = useCoreValue(core.account, core.onAccount);
  const [card, setCard] = useState(false);
  const [form, setForm] = useState(false);
  const closeCard = useCallback(() => {
    setCard(false);
  }, []);
  // Until the core has said where it stands: a frame or two.
  if (!account) return null;
  if (account.state === "in") {
    if (card) {
      return (
        <Connected
          core={core}
          look={{ name: "OBS", logo }}
          size={size}
          onDone={() => {
            closeCard();
            setForm(false);
          }}
        >
          <span className="kd-w-body kd-on-quiet">
            {size === "S"
              ? "Set up. Every OBS widget shares it."
              : "Set up. Every OBS widget shares it. The password is kept on this PC, in Windows Credential Manager."}
          </span>
        </Connected>
      );
    }
    return children(() => {
      setCard(true);
      setForm(false);
    });
  }

  const head = (
    <div className="kd-on-head">
      {logo(16)}
      <span className="kd-w-label">{size === "S" ? words.head[0] : words.head[1]}</span>
    </div>
  );
  if (form) {
    return (
      <div className="kd-on kd-on-connect" data-size={size} data-state="form">
        {head}
        <PasswordForm
          core={core}
          account={account}
          size={size}
          takeKeyboard={takeKeyboard}
          onBack={() => {
            if (account.state === "asking") core.disconnect();
            setForm(false);
          }}
        />
      </div>
    );
  }
  return (
    <div className="kd-on kd-on-connect" data-size={size} data-state={account.state}>
      {head}
      <div className="kd-on-say">
        {size === "L" && (
          <>
            <span className="kd-on-well">{logo(20)}</span>
            <span className="kd-w-title">Set up OBS</span>
          </>
        )}
        <span className="kd-w-body kd-on-quiet" role="status">
          {account.state === "ended" ? "OBS has a new password. Set it up again." : size === "L" ? HOW : words.short}
        </span>
      </div>
      <button
        type="button"
        className="kd-wbtn kd-w-title"
        data-primary=""
        onClick={() => {
          setForm(true);
        }}
      >
        <Icon name="plug-connect" size={16} />
        Set up OBS
      </button>
    </div>
  );
}

/** What a widget says while there is nothing to measure. */
export function without(reading: Reading<ObsStatus> | null, idle: string): string {
  if (reading?.value) return idle;
  switch (reading?.health) {
    case undefined:
    case "waiting":
      return "Looking for OBS";
    default:
      return "OBS is not open.";
  }
}

/** "1:24:08", "4:08". */
export function clock(ms: number): string {
  const seconds = Math.max(0, Math.floor(ms / 1000));
  const two = (value: number) => String(value).padStart(2, "0");
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${String(minutes)}:${two(seconds % 60)}`;
  return `${String(Math.floor(minutes / 60))}:${two(minutes % 60)}:${two(seconds % 60)}`;
}

/** The share of the stream's frames the network dropped: "0.01". */
export function share(stream: ObsStream, locale: string | undefined): string {
  const part = stream.frames === 0 ? 0 : (stream.network / stream.frames) * 100;
  const digits = part >= 10 ? 1 : 2;
  // Whole zero reads as none, not as a measurement.
  if (stream.network === 0) return "0";
  return new Intl.NumberFormat(locale, { minimumFractionDigits: digits, maximumFractionDigits: digits }).format(part);
}

/** "5.8" from 5,820 kbps. */
export function mbps(kbps: number, locale: string | undefined): string {
  return new Intl.NumberFormat(locale, { minimumFractionDigits: 1, maximumFractionDigits: 1 }).format(kbps / 1000);
}

const GB = 1024 ** 3;

/** "9.6 GB", "212 GB", "850 MB", as Explorer counts them. */
export function bytes(count: number, locale: string | undefined): string {
  const format = (value: number, digits: number) =>
    new Intl.NumberFormat(locale, { maximumFractionDigits: digits }).format(value);
  if (count < GB) return `${format(count / 1024 ** 2, 0)} MB`;
  if (count < 1000 * GB) return `${format(count / GB, count < 100 * GB ? 1 : 0)} GB`;
  return `${format(count / (1024 * GB), 1)} TB`;
}

/** How the stream does over the last minute: a chip's word and tone. */
export function doing(stream: ObsStream, good: string): { word: string; tone: "up" | "warn" | "down" } {
  if (stream.reconnecting) return { word: "Retrying", tone: "down" };
  const lately = stream.lately ?? 0;
  if (lately >= 0.05) return { word: "Dropping", tone: "down" };
  if (lately >= 0.01) return { word: "Dropping", tone: "warn" };
  return { word: good, tone: "up" };
}

/** A figure with its name, on a well (Figma's stat). */
export function Stat({ label, value }: { label: string; value: string }) {
  return (
    <div className="kd-on-stat kd-on-stat-low">
      <span className="kd-w-label kd-on-clip">{label}</span>
      {/* A well has room for "5.8 Mbps". */}
      <span className={value.length > 8 ? "kd-w-title kd-on-clip" : "kd-w-display-s kd-on-clip"}>{value}</span>
    </div>
  );
}

/** A large figure and its unit, on one line. */
export function Figure({ value, unit, big }: { value: string; unit?: string; big?: boolean }) {
  return (
    <span className="kd-on-figure">
      <span className={big ? "kd-w-display-xl" : "kd-w-display-l"}>{value}</span>
      {unit !== undefined && <span className="kd-w-title">{unit}</span>}
    </span>
  );
}

export type ObsIcon = Extract<IconName, "broadcast" | "upload" | "alert-triangle" | "record">;
