import type { ReactNode } from "react";
import type { WidgetSize } from "../../ipc/bindings";
import type { ConnectWords, ServiceLook } from "./Connect";
import type { GithubCore } from "./github";
import { GithubLogo } from "./logos";
import { WithAccount } from "./WithAccount";

export const GITHUB: ServiceLook = {
  name: "GitHub",
  logo: (size) => <GithubLogo size={size} />,
};

/** The GitHub sign-in in front of a GitHub widget. */
export function WithGithub(props: {
  core: GithubCore;
  size: WidgetSize;
  words: ConnectWords;
  children: (openAccount: () => void) => ReactNode;
}) {
  return <WithAccount look={GITHUB} {...props} />;
}
