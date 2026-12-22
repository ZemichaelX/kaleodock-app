import type { OnlineCore } from "./core";

const never = (): Promise<never> => new Promise<never>(() => undefined);
const nothing = () => undefined;

/** A core that never answers: for tests of the pages around the online widgets, and under the library's previews. */
export const quietOnlineCore: OnlineCore = {
  github: {
    account: never,
    onAccount: () => Promise.resolve(nothing),
    connect: nothing,
    disconnect: nothing,
    openCode: nothing,
    open: nothing,
    backOnline: () => Promise.resolve(),
    streak: never,
    pulls: never,
    repos: never,
    checks: never,
    stars: never,
  },
  obs: {
    account: never,
    onAccount: () => Promise.resolve(nothing),
    connect: nothing,
    disconnect: nothing,
    status: never,
    act: never,
  },
  money: { rates: never, backOnline: () => Promise.resolve() },
  feeds: { stories: never, find: never, page: never, open: nothing, backOnline: () => Promise.resolve() },
  meetings: {
    read: never,
    listen: () => Promise.resolve(nothing),
    connect: never,
    paste: never,
    remove: never,
    takeKeyboard: nothing,
    open: nothing,
  },
  history: { day: never, open: nothing, backOnline: never },
  builds: { find: never, view: never, onChange: never, run: nothing, stop: nothing },
  latency: { trend: never, find: never, backOnline: never },
  weather: { read: never, search: never, takeKeyboard: nothing },
  takeKeyboard: nothing,
};
