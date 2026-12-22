import type { ReactNode } from "react";
import { useCallback, useState } from "react";
import type { WidgetSize } from "../../ipc/bindings";
import { useCoreValue } from "../../ipc/useCoreValue";
import { Connect, Connected } from "./Connect";
import type { AccountCore, ConnectWords, ServiceLook } from "./Connect";

/**
 * The account in front of a service's widget: its Connect states until it is
 * signed in, then the widget. The widget's heading opens the account card.
 */
export function WithAccount({
  core,
  look,
  size,
  words,
  children,
}: {
  core: AccountCore;
  look: ServiceLook;
  size: WidgetSize;
  words: ConnectWords;
  children: (openAccount: () => void) => ReactNode;
}) {
  const account = useCoreValue(core.account, core.onAccount);
  const [card, setCard] = useState(false);
  const close = useCallback(() => {
    setCard(false);
  }, []);
  // Until the core has said where the account stands: a frame or two.
  if (!account) return null;
  if (account.state !== "in") {
    return <Connect core={core} look={look} words={words} size={size} account={account} />;
  }
  if (card) return <Connected core={core} look={look} size={size} onDone={close} />;
  return children(() => {
    setCard(true);
  });
}
