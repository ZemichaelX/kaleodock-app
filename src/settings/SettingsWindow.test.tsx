import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { LicenseView } from "../ipc/bindings";
import type { SettingsCore, SettingsView } from "./core";
import { SettingsWindow } from "./SettingsWindow";

const saved: SettingsView = {
  dark: false,
  hide: "never",
  size: "m",
  reserve: true,
  seconds: false,
  altTab: false,
  startWithWindows: false,
  version: "0.1.0",
};
const trial: LicenseView = {
  standing: "trial",
  day: 5,
  daysLeft: 2,
  keyHint: null,
  max: 0,
  gated: false,
};
const licensed: LicenseView = {
  ...trial,
  standing: "licensed",
  day: 0,
  daysLeft: 0,
  keyHint: "KD-7Q4M-••••-••••-LW3B",
  max: 3,
};

function fakeCore(view = saved, license = trial, freed = true) {
  const heard: { tell?: (view: SettingsView) => void } = {};
  const core = {
    read: vi.fn(() => Promise.resolve(view)),
    listen: vi.fn((next: (view: SettingsView) => void) => {
      heard.tell = next;
      return Promise.resolve(() => undefined);
    }),
    change: vi.fn(),
    drawn: vi.fn(),
    drag: vi.fn(),
    pressed: vi.fn(),
    minimise: vi.fn(),
    close: vi.fn(),
    copyDiagnostics: vi.fn(),
    library: {
      read: vi.fn(() => Promise.resolve(null)),
      listen: vi.fn(() => Promise.resolve(() => undefined)),
      add: vi.fn(),
      Face: () => null,
    },
    license: {
      read: vi.fn(() => Promise.resolve(license)),
      listen: vi.fn(() => Promise.resolve(() => undefined)),
      enterKey: vi.fn(),
      free: vi.fn(() => Promise.resolve(freed)),
      open: vi.fn(),
    },
  } satisfies SettingsCore;
  return { core, heard };
}

async function settle() {
  await act(async () => {
    await Promise.resolve();
  });
}

async function open(page?: string, ...args: Parameters<typeof fakeCore>) {
  const fake = fakeCore(...args);
  render(<SettingsWindow core={fake.core} />);
  await settle();
  if (page) fireEvent.click(screen.getByRole("button", { name: page }));
  await settle();
  return fake;
}

afterEach(() => {
  window.history.replaceState(null, "", "#");
});

describe("Settings window", () => {
  it("opens on General and keeps the page in the address", async () => {
    await open();
    expect(screen.getByRole("heading", { name: "General" })).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Dock" }));
    expect(screen.getByRole("heading", { name: "Dock" })).toBeTruthy();
    expect(window.location.hash).toBe("#dock");
    expect(
      screen.getByRole("button", { name: "Dock" }).getAttribute("aria-current"),
    ).toBe("page");
  });

  it("comes back to the page in the address", async () => {
    window.history.replaceState(null, "", "#license");
    await open();
    expect(screen.getByRole("heading", { name: "License" })).toBeTruthy();
  });

  it("goes to the page the dock's menu asks for", async () => {
    await open();
    act(() => {
      window.history.replaceState(null, "", "#dock");
      window.dispatchEvent(new HashChangeEvent("hashchange"));
    });
    expect(screen.getByRole("heading", { name: "Dock" })).toBeTruthy();
  });

  it("takes the tone the core picked", async () => {
    await open(undefined, { ...saved, dark: true });
    expect(document.querySelector(".kd-set")?.getAttribute("data-tone")).toBe(
      "dark",
    );
  });

  it("shows a setting as saved, not as clicked, until the core says so", async () => {
    const { core, heard } = await open("Dock");
    const seconds = screen.getByRole("switch", {
      name: "Show seconds on the clock",
    });
    fireEvent.click(seconds);
    expect(core.change).toHaveBeenCalledWith({ seconds: true });
    expect(seconds.getAttribute("aria-checked")).toBe("false");
    act(() => {
      heard.tell?.({ ...saved, seconds: true });
    });
    expect(seconds.getAttribute("aria-checked")).toBe("true");
  });

  it("sets the size and when the dock hides", async () => {
    const { core } = await open("Dock");
    fireEvent.click(screen.getByRole("radio", { name: "L" }));
    fireEvent.click(screen.getByRole("radio", { name: "Always" }));
    fireEvent.click(
      screen.getByRole("switch", { name: "Keep windows clear of the dock" }),
    );
    expect(core.change.mock.calls).toEqual([
      [{ size: "l" }],
      [{ hide: "always" }],
      [{ reserve: false }],
    ]);
  });

  it("says that a dock that hides keeps no space", async () => {
    await open("Dock", { ...saved, hide: "always" });
    expect(screen.getByText(/keeps no space, so this/)).toBeTruthy();
  });

  it("sets Alt+Tab and starting with Windows", async () => {
    const { core } = await open();
    fireEvent.click(screen.getByRole("switch", { name: "Start with Windows" }));
    fireEvent.click(screen.getByRole("button", { name: "Keyboard" }));
    fireEvent.click(screen.getByRole("switch", { name: "Use Kaleo’s Alt+Tab" }));
    expect(core.change.mock.calls).toEqual([
      [{ startWithWindows: true }],
      [{ altTab: true }],
    ]);
  });

  it("drags by the title bar, never by its buttons", async () => {
    const { core } = await open();
    const bar = document.querySelector(".kd-set-bar");
    if (!bar) throw new Error("no title bar");
    bar.setPointerCapture = vi.fn();
    fireEvent.pointerMove(bar);
    fireEvent.pointerDown(screen.getByRole("button", { name: "Close" }), {
      button: 0,
    });
    fireEvent.pointerMove(bar);
    expect(core.drag).not.toHaveBeenCalled();
    fireEvent.pointerDown(bar, { button: 0 });
    fireEvent.pointerMove(bar);
    fireEvent.pointerUp(bar);
    fireEvent.pointerMove(bar);
    expect(core.drag.mock.calls).toEqual([[true], [false]]);
  });

  it("takes the keyboard on a press while another window has it", async () => {
    const { core } = await open();
    const focus = vi.spyOn(document, "hasFocus").mockReturnValue(false);
    fireEvent.pointerDown(screen.getByRole("heading"));
    expect(core.pressed).toHaveBeenCalledTimes(1);
    focus.mockReturnValue(true);
    fireEvent.pointerDown(screen.getByRole("heading"));
    expect(core.pressed).toHaveBeenCalledTimes(1);
    focus.mockRestore();
  });

  it("closes with its button and Esc, and minimises", async () => {
    const { core } = await open();
    fireEvent.click(screen.getByRole("button", { name: "Minimise" }));
    fireEvent.click(screen.getByRole("button", { name: "Close" }));
    fireEvent.keyDown(window, { key: "Escape" });
    expect(core.minimise).toHaveBeenCalledTimes(1);
    expect(core.close).toHaveBeenCalledTimes(2);
  });
});

describe("Settings > License", () => {
  it("shows the trial's days, and leads to a key", async () => {
    const { core } = await open("License");
    expect(screen.getByText("2 days left")).toBeTruthy();
    expect(screen.getByRole("meter").getAttribute("aria-valuenow")).toBe("5");
    fireEvent.click(screen.getByRole("button", { name: "Buy, $6.99" }));
    fireEvent.click(screen.getByRole("button", { name: "Enter key" }));
    expect(core.license.open).toHaveBeenCalledWith("buy");
    expect(core.license.enterKey).toHaveBeenCalledTimes(1);
  });

  it.each([
    [0, "Last day"],
    [1, "1 day left"],
  ])("counts %i days left as %s", async (daysLeft, text) => {
    await open("License", saved, { ...trial, daysLeft });
    expect(screen.getByText(text)).toBeTruthy();
  });

  it("frees this PC, and says so when the site can't be reached", async () => {
    const { core } = await open("License", saved, licensed, false);
    expect(screen.getByText("KD-7Q4M-••••-••••-LW3B")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Free this PC" }));
    await settle();
    expect(core.license.free).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("alert").textContent).toContain(
      "This PC keeps its key.",
    );
  });
});

describe("Settings > About", () => {
  it("has the version, support and diagnostics", async () => {
    const { core } = await open("About");
    expect(screen.getByText("Kaleo Dock 0.1.0")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Write to support" }));
    fireEvent.click(screen.getByRole("button", { name: "Copy diagnostics" }));
    expect(core.license.open).toHaveBeenCalledWith("support");
    expect(core.copyDiagnostics).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("button", { name: "Copied" })).toBeTruthy();
  });
});
