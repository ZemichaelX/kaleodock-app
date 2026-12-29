import { act, renderHook } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { matchSaved, sendSaved } from "../local/saved";
import type { SavedCore } from "../local/saved";
import { load, prune, save, useKept } from "./keep";

const any = (value: unknown): value is object => typeof value === "object" && value !== null;

afterEach(() => {
  sendSaved(null);
  window.localStorage.clear();
});

it("keeps a widget's choice by its id, and nothing of the library's previews", () => {
  save(3, { host: "example.com" });
  save(0, { host: "example.com" });
  expect(load(3, any)).toEqual({ host: "example.com" });
  expect(Object.keys(window.localStorage)).toEqual(["kaleo.online.3", "kaleo.at.kaleo.online.3"]);
});

const fakeCore = (kept: Awaited<ReturnType<SavedCore["savedWidgets"]>> = []) => ({
  saveWidget: vi.fn<SavedCore["saveWidget"]>(() => Promise.resolve()),
  savedWidgets: () => Promise.resolve(kept),
});

it("a choice goes to the core too, which says when it isn't on the disk; a removed widget's is taken away there", () => {
  const core = fakeCore();
  sendSaved(core);
  save(3, { host: "example.com" });
  save(4, { host: "example.org" });
  prune([4]);
  expect(core.saveWidget.mock.calls.map(([key, value]) => [key, value])).toEqual([
    ["kaleo.online.3", '{"host":"example.com"}'],
    ["kaleo.online.4", '{"host":"example.org"}'],
    ["kaleo.online.3", null],
  ]);
  expect(load(3, any)).toBeNull();
  expect(load(4, any)).toEqual({ host: "example.org" });
});

it("a choice that a full disk lost is back at the next start, on the widget too", async () => {
  const none = { host: "" };
  const { result } = renderHook(() => useKept(3, any, none));
  expect(result.current[0]).toEqual(none);
  await act(() => matchSaved(fakeCore([{ key: "kaleo.online.3", value: '{"host":"example.com"}', at: 20 }])));
  expect(result.current[0]).toEqual({ host: "example.com" });
});
