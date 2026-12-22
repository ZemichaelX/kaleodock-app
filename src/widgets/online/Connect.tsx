import type { ReactNode } from "react";
import { Icon } from "../../design/Icon";
import type { WidgetSize } from "../../ipc/bindings";
import { ask } from "./core";
import type { Account, Failure, OnlineCore, Service } from "./core";

/** A service as its Connect cards name it. */
export interface ServiceLook {
  service: Service;
  name: string;
  logo: (size: 16 | 20) => ReactNode;
}

/** A widget's words on its Connect card (Figma State=Connect). */
export interface ConnectWords {
  /** The heading at S, and at M and L. */
  head: [string, string];
  /** "Connect GitHub to see your streak." */
  short: string;
  /** L, under "Connect GitHub". */
  long: string;
}

function failed(name: string, failure: Failure): string {
  switch (failure) {
    case "denied":
      return "Cancelled in the browser. Nothing was connected.";
    case "expired":
      return "The code ran out. Get a new one.";
    case "offline":
      return `${name} not reached. Check your connection.`;
    case "refused":
      return `${name} did not finish the sign-in.`;
    case "notSetUp":
      return `${name} sign-in is not set up in this build.`;
  }
}

/**
 * The states before a widget has an account: not connected (Figma's
 * State=Connect), asking for a code, the code to type in the browser, why
 * a try failed, and a sign-in that ended. The states Figma has no frame
 * for keep the Connect card's layout, as the calendar's link form does
 * (478:30087).
 */
export function Connect({
  core,
  look,
  words,
  size,
  account,
}: {
  core: OnlineCore;
  look: ServiceLook;
  words: ConnectWords;
  size: WidgetSize;
  account: Exclude<Account, { state: "in" }>;
}) {
  const { service, name } = look;
  const large = size === "L";
  const leave = () => {
    void ask(core, "leave", { service });
  };
  const head = (
    <div className="kd-on-head">
      {look.logo(16)}
      <span className="kd-w-label">{size === "S" ? words.head[0] : words.head[1]}</span>
      {(account.state === "code" || account.state === "asking") && (
        <button type="button" className="kd-on-close" aria-label={`Stop connecting ${name}`} onClick={leave}>
          <Icon name="close" size={16} />
        </button>
      )}
    </div>
  );

  if (account.state === "code") {
    return (
      <div className="kd-on kd-on-connect" data-size={size} data-state="code">
        {head}
        <div className="kd-on-say" role="status">
          <span className="kd-w-label kd-on-wrap">
            {size === "S" ? "Type this in your browser" : `Type this code on ${name}'s page in your browser`}
          </span>
          <span className={size === "S" ? "kd-w-display-s kd-on-code" : "kd-w-display-m kd-on-code"}>
            {account.code}
          </span>
          {large && (
            <span className="kd-w-body kd-on-quiet">
              This card changes by itself when you are done. The sign-in stays on this PC, in Windows Credential
              Manager.
            </span>
          )}
        </div>
        <button
          type="button"
          className="kd-wbtn kd-w-title"
          data-primary=""
          onClick={() => {
            void ask(core, "openCode", { service });
          }}
        >
          <Icon name="external-link" size={16} />
          {size === "S" ? "Open page" : "Open the page again"}
        </button>
      </div>
    );
  }

  const asking = account.state === "asking";
  const failure = account.state === "out" ? account.failure : null;
  const wrong =
    failure !== null
      ? failed(name, failure)
      : account.state === "ended"
        ? `Your ${name} sign-in ended. Connect again.`
        : null;
  const button = asking
    ? "Connecting"
    : failure !== null
      ? "Try again"
      : size === "S"
        ? "Connect"
        : `Connect ${name}`;
  return (
    <div className="kd-on kd-on-connect" data-size={size} data-state={account.state}>
      {head}
      <div className="kd-on-say">
        {large && (
          <>
            <span className="kd-on-well">{look.logo(20)}</span>
            <span className="kd-w-title">{`Connect ${name}`}</span>
          </>
        )}
        <span className="kd-w-body kd-on-quiet" role="status" data-wrong={wrong ? "" : undefined}>
          {wrong ?? (large ? words.long : words.short)}
        </span>
      </div>
      {failure !== "notSetUp" && (
        <button
          type="button"
          className="kd-wbtn kd-w-title"
          data-primary=""
          disabled={asking}
          onClick={() => {
            void ask(core, "connect", { service });
          }}
        >
          <Icon name="plug-connect" size={16} />
          {button}
        </button>
      )}
    </div>
  );
}

/** The account's own card, behind a widget's heading: sign out, or go back. */
export function Connected({
  core,
  look,
  size,
  onDone,
  children,
}: {
  core: OnlineCore;
  look: ServiceLook;
  size: WidgetSize;
  onDone: () => void;
  children?: ReactNode;
}) {
  return (
    <div
      className="kd-on kd-on-connect"
      data-size={size}
      onKeyDown={(event) => {
        if (event.key === "Escape") onDone();
      }}
    >
      <div className="kd-on-head">
        {look.logo(16)}
        <span className="kd-w-label">{look.name}</span>
        <button type="button" className="kd-on-close" aria-label="Back" onClick={onDone}>
          <Icon name="close" size={16} />
        </button>
      </div>
      <div className="kd-on-say">
        {children ?? (
          <span className="kd-w-body kd-on-quiet">
            {size === "S"
              ? "Connected. Every widget shares it."
              : `Connected. Every ${look.name} widget shares this sign-in, kept on this PC.`}
          </span>
        )}
      </div>
      <button
        type="button"
        className="kd-wbtn kd-w-title"
        data-danger=""
        onClick={() => {
          void ask(core, "leave", { service: look.service }).then(onDone);
        }}
      >
        Disconnect
      </button>
    </div>
  );
}
