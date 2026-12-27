import { act, renderHook } from "@testing-library/react";
import { expect, it } from "vitest";
import type { AppIcon, IconSource } from "../ipc/core";
import { useIcons } from "./useApps";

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
