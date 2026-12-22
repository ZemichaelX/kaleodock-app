// The real core: this folder's commands and events (src-tauri/src/online).
import { commands, events } from "../../ipc/bindings";
import type { OnlineCore } from "./core";

export const tauriOnlineCore: OnlineCore = {
  github: {
    account: () => commands.githubAccount(),
    onAccount: (listener) =>
      events.githubAccountChanged.listen((event) => {
        listener(event.payload);
      }),
    connect: () => {
      void commands.githubConnect();
    },
    disconnect: () => {
      void commands.githubDisconnect();
    },
    openCode: () => {
      void commands.githubOpenCode();
    },
    open: (url) => {
      void commands.githubOpen(url);
    },
    backOnline: () => commands.githubBackOnline(),
    streak: () => commands.githubStreak(),
    pulls: () => commands.githubPulls(),
    repos: () => commands.githubRepos(),
    checks: (repo, branch) => commands.githubChecks(repo, branch),
    stars: () => commands.githubStars(),
  },
  takeKeyboard: () => {
    void commands.widgetsTakeKeyboard();
  },
};
