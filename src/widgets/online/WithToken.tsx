// A token the user makes at the service and pastes here, in front of that
// service's widgets.
import type { ReactNode } from "react";
import { useCallback, useEffect, useRef, useState } from "react";
import { off } from "../../focus";
import { Icon } from "../../design/Icon";
import type { WidgetSize } from "../../ipc/bindings";
import { useCoreValue } from "../../ipc/useCoreValue";
import { Connected } from "./Connect";
import type { ServiceLook } from "./Connect";
import type { KeyAccount, TokenCore } from "./deploys";

export interface TokenWords {
  /** The heading at S, and at M and L. */
  head: [string, string];
  /** "Add a Vercel token to see deploys." */
  short: string;
  /** L: where to make one, and what happens to it. */
  long: string;
  /** What the service calls it: "token", "key". */
  noun: string;
}

const upper = (word: string) => word.charAt(0).toUpperCase() + word.slice(1);

function wrong(name: string, noun: string, account: KeyAccount, size: WidgetSize): string | null {
  if (account.state === "ended") return `${name} no longer takes the ${noun}.`;
  if (account.state !== "out") return null;
  switch (account.failure) {
    case "key":
      // One line at S, where two would stand on the buttons.
      return size === "S" ? `Not a ${name} ${noun}.` : `${name} doesn't know that ${noun}.`;
    case "offline":
      return `Can’t reach ${name}.`;
    case "notKept":
      return `Windows did not keep the ${noun}.`;
    case null:
      return null;
    default:
      return `${name} had a problem.`;
  }
}

function Form({
  core,
  account,
  name,
  size,
  words: { noun, long },
  takeKeyboard,
  onBack,
}: {
  core: TokenCore;
  account: KeyAccount;
  name: string;
  size: WidgetSize;
  words: TokenWords;
  takeKeyboard: () => void;
  onBack: () => void;
}) {
  const [token, setToken] = useState("");
  // What went wrong is said until the user types again, and only for a try made here.
  const [tried, setTried] = useState(false);
  const field = useRef<HTMLInputElement>(null);
  const asking = account.state === "asking";
  useEffect(() => {
    takeKeyboard();
    field.current?.focus();
  }, [takeKeyboard]);

  const failed = tried ? wrong(name, noun, account, size) : null;
  return (
    <form
      className="kd-agenda-form"
      data-size={size}
      onSubmit={(event) => {
        event.preventDefault();
        if (asking || token.trim() === "") return;
        setTried(true);
        core.connect(token.trim());
      }}
      onKeyDown={(event) => {
        if (event.key === "Escape") onBack();
      }}
    >
      {size === "L" && <span className="kd-w-body kd-on-quiet">{long}</span>}
      <label className="kd-agenda-field" data-failed={failed ? "" : undefined}>
        <input
          ref={field}
          className="kd-w-label"
          type="password"
          autoComplete="off"
          aria-label={`${name} ${noun}`}
          placeholder={size === "S" ? upper(noun) : `Paste your ${name} ${noun}`}
          value={token}
          readOnly={asking}
          onChange={(event) => {
            setToken(event.target.value);
            setTried(false);
          }}
        />
      </label>
      <span className="kd-w-caption kd-agenda-note kd-on-wrap" role="status" data-failed={failed ? "" : undefined}>
        {asking ? (
          "Connecting"
        ) : (
          (failed ?? (
            <button type="button" className="kd-on-source kd-w-caption kd-on-make" onClick={core.openPage}>
              {`Make a ${noun}`}
              <Icon name="external-link" size={12} />
            </button>
          ))
        )}
      </span>
      <div className="kd-agenda-buttons">
        <button type="button" className="kd-wbtn kd-w-title" onClick={onBack}>
          Back
        </button>
        <button type="submit" className="kd-wbtn kd-w-title" data-primary="" disabled={token.trim() === ""} {...off(asking)}>
          {!failed ? "Connect" : size === "S" ? "Retry" : "Try again"}
        </button>
      </div>
    </form>
  );
}

/**
 * The token in front of a widget: none yet (Figma's State=Connect), the
 * form for it, then the widget. The widget's heading opens the card that
 * forgets it.
 */
export function WithToken({
  core,
  size,
  look: { name, logo },
  words,
  takeKeyboard,
  children,
}: {
  core: TokenCore;
  size: WidgetSize;
  look: ServiceLook;
  words: TokenWords;
  takeKeyboard: () => void;
  children: (openAccount: () => void) => ReactNode;
}) {
  const account = useCoreValue(core.account, core.onAccount);
  const [card, setCard] = useState(false);
  const [form, setForm] = useState(false);
  const done = useCallback(() => {
    setCard(false);
  }, []);
  // Connected, the form is done: left open, it would come back and take the
  // keyboard when another widget disconnects.
  if (form && account?.state === "in") setForm(false);
  // Until the core has said where it stands: a frame or two.
  if (!account) return null;
  const { noun } = words;
  if (account.state === "in") {
    if (!card) {
      return children(() => {
        setCard(true);
      });
    }
    return (
      <Connected core={core} look={{ name, logo }} size={size} onDone={done}>
        <span className="kd-w-body kd-on-quiet">
          {size === "S"
            ? "Connected. Every widget shares it."
            : `Connected. Every ${name} widget shares your ${noun}. It is kept on this PC, in Windows Credential Manager.`}
        </span>
      </Connected>
    );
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
        <Form
          core={core}
          account={account}
          name={name}
          size={size}
          words={words}
          takeKeyboard={takeKeyboard}
          onBack={() => {
            if (account.state === "asking") core.disconnect();
            setForm(false);
          }}
        />
      </div>
    );
  }
  const ended = account.state === "ended";
  return (
    <div className="kd-on kd-on-connect" data-size={size} data-state={account.state}>
      {head}
      <div className="kd-on-say">
        {size === "L" && (
          <>
            <span className="kd-on-well">{logo(20)}</span>
            <span className="kd-w-title">{`Add a ${name} ${noun}`}</span>
          </>
        )}
        <span className="kd-w-body kd-on-quiet" role="status" data-wrong={ended ? "" : undefined}>
          {ended ? `${name} no longer takes your ${noun}. Add a new one.` : size === "L" ? words.long : words.short}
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
        <Icon name="key" size={16} />
        {`Add ${noun}`}
      </button>
    </div>
  );
}
