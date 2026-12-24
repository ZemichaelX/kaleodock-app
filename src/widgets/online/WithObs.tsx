// Setting OBS up, in front of the OBS widgets.
import type { ReactNode } from "react";
import { useCallback, useEffect, useRef, useState } from "react";
import { off } from "../../focus";
import { Icon } from "../../design/Icon";
import type { WidgetSize } from "../../ipc/bindings";
import { useCoreValue } from "../../ipc/useCoreValue";
import { Connected } from "./Connect";
import type { ServiceLook } from "./Connect";
import type { ObsAccount, ObsCore } from "./obs";

/** The port OBS suggests. */
const PORT = 4455;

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
        <button type="submit" className="kd-wbtn kd-w-title" data-primary="" disabled={!valid} {...off(asking)}>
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
  // Set up, the form is done: left open, it would come back and take the
  // keyboard when another widget forgets OBS.
  if (form && account?.state === "in") setForm(false);
  // Until the core has said where it stands: a frame or two.
  if (!account) return null;
  if (account.state === "in") {
    if (card) {
      return (
        <Connected
          core={core}
          look={{ name: "OBS", logo }}
          size={size}
          onDone={closeCard}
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
