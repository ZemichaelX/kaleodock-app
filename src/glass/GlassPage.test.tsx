import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { SettingsCore, SettingsView } from "../settings/core";
import { GlassPage } from "./GlassPage";

const saved: SettingsView = {
  dark: false,
  hide: "never",
  island: "automatic",
  edge: "bottom",
  size: "m",
  corners: "rounded",
  cornerSlider: { depth: 62, least: 64, slight: 193, rounded: 387, pill: 500, now: 387 },
  reserve: true,
  seconds: false,
  locale: "en-GB",
  hour12: false,
  altTab: false,
  startWithWindows: false,
  checkForUpdates: true,
  glass: "clear",
  tone: "auto",
  transparency: true,
  energySaver: false,
  version: "0.1.0",
  commit: "",
};

function open(view: Partial<SettingsView> = {}) {
  const change = vi.fn();
  render(<GlassPage core={{ change } as unknown as SettingsCore} view={{ ...saved, ...view }} />);
  return change;
}
afterEach(cleanup);

const labels = (group: string) =>
  [...screen.getByRole("radiogroup", { name: group }).querySelectorAll("label")].map((label) => label.textContent);

describe("Settings, Glass", () => {
  it("offers the four styles and the four tones, Clear and Auto to start", () => {
    open();
    expect(labels("Style")).toEqual(["Clear", "Prism", "Frost", "Solid"]);
    expect(labels("Light or dark")).toEqual(["Auto", "Light", "Dark", "Match Windows"]);
    expect(screen.getByRole<HTMLInputElement>("radio", { name: "Clear" }).checked).toBe(true);
    expect(screen.getByRole<HTMLInputElement>("radio", { name: "Auto" }).checked).toBe(true);
  });

  it("changes one setting at a time", () => {
    const change = open();
    fireEvent.click(screen.getByRole("radio", { name: "Frost" }));
    fireEvent.click(screen.getByRole("radio", { name: "Match Windows" }));
    expect(change.mock.calls).toEqual([[{ glass: "frost" }], [{ tone: "windows" }]]);
  });

  it("says what each choice does as it is set", () => {
    open({ glass: "frost", tone: "dark" });
    expect(screen.getByText(/keeps a busy wallpaper calm/)).toBeTruthy();
    expect(screen.getByText(/^Dark on every wallpaper/)).toBeTruthy();
  });

  it("says why nothing shows through while Windows' transparency effects are off", () => {
    open({ glass: "frost", transparency: false });
    expect(screen.getByText(/transparency effects are off/)).toBeTruthy();
    expect(screen.queryByText(/busy wallpaper/)).toBeNull();
  });

  it("says why nothing shows through while energy saver is on", () => {
    open({ glass: "frost", energySaver: true });
    expect(screen.getByText("Energy saver is on, so everything is solid until it’s off.")).toBeTruthy();
    expect(screen.queryByText(/busy wallpaper/)).toBeNull();
  });
});
