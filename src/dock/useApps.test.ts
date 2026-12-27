import { act, renderHook } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import type { AppIcon, DockAppInfo, DockCore, IconSource } from "../ipc/core";
import { useApps, useIcons } from "./useApps";

const dockFilled = vi.hoisted(() => vi.fn());
vi.mock("../glass/follow", () => ({ dockFilled }));

// Tauri answers the question before the page listens, and the icons read in
// between are told to nobody (KD-553).
it("shows the icons that came between its question and its listening", async () => {
  let icons: AppIcon[] = [];
  let there: () => void = () => undefined;
  const core: IconSource = {
    getAppIcons: () => Promise.resolve(icons),
    onAppIcons: () =>
      new Promise((resolve) => {
        there = () => {
          resolve(() => undefined);
        };
      }),
  };
  const { result } = renderHook(() => useIcons(core));
  await act(async () => Promise.resolve());
  expect(result.current.size).toBe(0);
  icons = [{ key: "mail", url: "data:image/png;base64," }];
  await act(async () => {
    there();
    await new Promise((resolve) => setTimeout(resolve));
  });
  expect([...result.current.keys()]).toEqual(["mail"]);
});

it("says how many icons the dock has once they can be drawn (KD-550)", async () => {
  let drawn: () => void = () => undefined;
  const picture = document.createElement("img");
  picture.className = "app-icon";
  picture.decode = () =>
    new Promise((resolve) => {
      drawn = resolve;
    });
  document.body.append(picture);
  const core = {
    getApps: () => Promise.resolve([{ key: "mail", name: "Mail" } as DockAppInfo]),
    onApps: () => Promise.resolve(() => undefined),
    getAppIcons: () => Promise.resolve([{ key: "mail", url: "data:image/png;base64," }]),
    onAppIcons: () => Promise.resolve(() => undefined),
  } as unknown as DockCore;
  renderHook(() => useApps(core));
  await act(() => new Promise((resolve) => setTimeout(resolve)));
  expect(dockFilled).not.toHaveBeenCalled();
  drawn();
  await act(() => new Promise((resolve) => setTimeout(resolve)));
  expect(dockFilled).toHaveBeenLastCalledWith(1);
  picture.remove();
});

it("draws its icons once, though it asks for them twice (KD-565)", async () => {
  const seen = new Set<unknown>();
  let listens: () => void = () => undefined;
  const source: IconSource = {
    getAppIcons: () => Promise.resolve([{ key: "mail", url: "data:image/png;base64," }]),
    // Listened to only after the first answer has been drawn.
    onAppIcons: () =>
      new Promise((resolve) => {
        listens = () => {
          resolve(() => undefined);
        };
      }),
  };
  const { result } = renderHook(() => {
    const icons = useIcons(source);
    if (icons.size) seen.add(icons);
    return icons;
  });
  await act(() => new Promise((resolve) => setTimeout(resolve)));
  expect(result.current.get("mail")).toBeDefined();
  listens();
  await act(() => new Promise((resolve) => setTimeout(resolve)));
  expect(seen.size).toBe(1);
});
