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
  obs: {
    account: () => commands.obsAccount(),
    onAccount: (listener) =>
      events.obsAccountChanged.listen((event) => {
        listener(event.payload);
      }),
    connect: (port, password) => {
      void commands.obsConnect(port, password);
    },
    disconnect: () => {
      void commands.obsDisconnect();
    },
    status: () => commands.obsStatus(),
    act: (action) => commands.obsAct(action),
  },
  money: {
    rates: async () => {
      const reading = await commands.currencyRates();
      return { ...reading, value: reading.value ?? null };
    },
    backOnline: () => commands.currencyBackOnline(),
  },
  feeds: {
    stories: async (urls) => {
      const reading = await commands.feedStories(urls);
      return { ...reading, value: reading.value ?? null };
    },
    find: (address) => commands.feedFind(address),
    page: (address) => commands.feedPage(address),
    open: (url) => {
      void commands.feedOpen(url);
    },
    backOnline: () => commands.feedBackOnline(),
  },
  meetings: {
    read: () => commands.readAgenda(),
    listen: (listener) =>
      events.agendaChanged.listen((event) => {
        listener(event.payload);
      }),
    connect: (link) => commands.connectCalendar(link),
    paste: () => commands.pasteCalendarLink(),
    remove: () => commands.removeCalendar(),
    takeKeyboard: () => {
      void commands.widgetsTakeKeyboard();
    },
    open: (link) => {
      void commands.feedOpen(link);
    },
  },
  history: {
    day: async (month, day) => {
      const reading = await commands.historyDay(month, day);
      return { ...reading, value: reading.value ?? null };
    },
    open: (url) => {
      void commands.feedOpen(url);
    },
    backOnline: () => commands.historyBackOnline(),
  },
  latency: {
    trend: async (host) => {
      const reading = await commands.latencyTrend(host);
      return { ...reading, value: reading.value ?? null };
    },
    find: (address) => commands.latencyFind(address),
    backOnline: () => commands.latencyBackOnline(),
  },
  builds: {
    find: (folder, command) => commands.buildFind(folder, command),
    view: (folder, command) => commands.buildView(folder, command),
    onChange: (listener) => events.buildChanged.listen(listener),
    run: (folder, command) => {
      void commands.buildRun(folder, command);
    },
    stop: (folder, command) => {
      void commands.buildStop(folder, command);
    },
  },
  weather: {
    read: (latitude, longitude) => commands.readWeather(latitude, longitude),
    search: (query) => commands.searchCities(query),
    takeKeyboard: () => {
      void commands.widgetsTakeKeyboard();
    },
  },
  takeKeyboard: () => {
    void commands.widgetsTakeKeyboard();
  },
};
