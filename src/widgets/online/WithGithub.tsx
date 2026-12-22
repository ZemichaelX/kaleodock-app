import type { ReactNode } from "react";
import { useCallback, useState } from "react";
import type { WidgetSize } from "../../ipc/bindings";
import { useCoreValue } from "../../ipc/useCoreValue";
import { Connect, Connected } from "./Connect";
import type { ConnectWords, ServiceLook } from "./Connect";
import type { GithubCore } from "./github";
import { GithubLogo } from "./logos";

export const GITHUB: ServiceLook = {
  name: "GitHub",
  logo: (size) => <GithubLogo size={size} />,
};

/**
 * The account in front of a GitHub widget: its Connect states until it is
 * signed in, then the widget. The widget's heading opens the account card.
 */
export function WithGithub({
  core,
  size,
  words,
  children,
}: {
  core: GithubCore;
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
    return <Connect core={core} look={GITHUB} words={words} size={size} account={account} />;
  }
  if (card) return <Connected core={core} look={GITHUB} size={size} onDone={close} />;
  return children(() => {
    setCard(true);
  });
}
