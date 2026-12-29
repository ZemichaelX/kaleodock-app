import { describe, expect, it } from "vitest";
import conf from "../../src-tauri/tauri.conf.json";
import { load as loadFocus } from "./focus";
import kept from "./fixtures/kept-2026-12.json";
import type { Store } from "./local/store";
import { load as loadKept } from "./online/keep";
import { isRepo } from "./online/builds";
import { isFollowing, isSaved } from "./online/feeds";
import { isServer } from "./online/latency";
import { isMoney } from "./online/money";
import { load as loadWatch } from "./stopwatch";
import { loadPlace } from "./weather";

// What people put into widgets lives in the pages' storage, and has to be
// read by every later version: someone may update from a build that is years
// old. The file holds one entry of each kind as the builds of December 2026
// wrote it. Never change an entry in it. A widget that keeps something in a
// new form reads the old one too, and gets a file of its own date here.

const ID = 7;
const modules = import.meta.glob<Record<string, unknown>>(["./local/*.ts", "!./local/*.test.ts"], { eager: true });
const isStore = (value: unknown): value is Store<unknown> =>
  typeof value === "object" && value !== null && "prefix" in value && "fresh" in value && "read" in value;
const stores = Object.values(modules).flatMap((module) => Object.values(module).filter(isStore));

const others: Record<string, [key: string, load: () => unknown]> = {
  "kd.stopwatch": [`kd.stopwatch.${String(ID)}`, () => loadWatch(ID)],
  "kaleo.focus": [`kaleo.focus.${String(ID)}`, () => loadFocus(ID, Date.now())],
  "kaleo.weather": [`kaleo.weather.${String(ID)}`, () => loadPlace(ID)],
  "online: money": [`kaleo.online.${String(ID)}`, () => loadKept(ID, isMoney)],
  "online: following": [`kaleo.online.${String(ID)}`, () => loadKept(ID, isFollowing)],
  "online: saved": [`kaleo.online.${String(ID)}`, () => loadKept(ID, isSaved)],
  "online: server": [`kaleo.online.${String(ID)}`, () => loadKept(ID, isServer)],
  "online: repository": [`kaleo.online.${String(ID)}`, () => loadKept(ID, isRepo)],
};
const entries = Object.entries(kept) as [string, unknown][];

describe("what widgets hold, from the builds of December 2026", () => {
  it.each(entries)("%s is read as it was", (name, was) => {
    const other = others[name];
    if (other) {
      window.localStorage.setItem(other[0], JSON.stringify(was));
      expect(other[1]()).toEqual(was);
      return;
    }
    const store = stores.find(({ prefix }) => prefix === name);
    if (!store) throw new Error(`no widget reads ${name} any more`);
    expect(store.read(was)).toEqual(was);
    // An entry a new widget has anyway would show nothing.
    expect(store.fresh()).not.toEqual(was);
  });

  it("has an entry of every store", () => {
    expect(stores.map(({ prefix }) => prefix).filter((prefix) => !(prefix in kept))).toEqual([]);
  });

  // The storage belongs to the pages' address. Another address starts empty.
  it("the pages keep their address", () => {
    expect(conf.app.windows.some((window) => "useHttpsScheme" in window)).toBe(false);
    const rust = import.meta.glob<string>("../../src-tauri/src/*.rs", { eager: true, query: "?raw", import: "default" });
    expect(Object.entries(rust).filter(([, text]) => /use_https_scheme|with_https_scheme/.test(text)).map(([name]) => name)).toEqual([]);
  });
});
