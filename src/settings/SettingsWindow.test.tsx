import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { AgendaView, LicenseView } from "../ipc/bindings";
import type { SettingsCore, SettingsView, UpdateView } from "./core";
import { SettingsWindow } from "./SettingsWindow";

const saved: SettingsView = {
  dark: false,
  hide: "never",
  size: "m",
  reserve: true,
  seconds: false,
  altTab: false,
  startWithWindows: false,
  checkForUpdates: true,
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

const noUpdates: UpdateView = { phase: "off", version: null, failed: null };

const linked: AgendaView = {
  connected: true,
  name: "Fieldnote",
  updatedMs: 0,
  failed: false,
  events: [],
};

function fakeCore(
  view = saved,
  license = trial,
  freed = true,
  update = noUpdates,
  calendar = linked,
) {
  const heard: {
    tell?: (view: SettingsView) => void;
    calendar?: (view: AgendaView | null) => void;
  } = {};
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
    calendar: {
      read: vi.fn(() => Promise.resolve(calendar)),
      listen: vi.fn((next: (view: AgendaView | null) => void) => {
        heard.calendar = next;
        return Promise.resolve(() => undefined);
      }),
      remove: vi.fn(),
    },
    nextEvent: {
      read: vi.fn(() => Promise.resolve(true)),
      listen: vi.fn(() => Promise.resolve(() => undefined)),
      set: vi.fn(),
    },
    library: {
      read: vi.fn<SettingsCore["library"]["read"]>(() => Promise.resolve(null)),
      listen: vi.fn(() => Promise.resolve(() => undefined)),
      add: vi.fn(),
      place: vi.fn(() => Promise.resolve({ kind: "refused" as const })),
      remove: vi.fn(),
      doing: {
        keepAwake: {
          read: () => new Promise(() => undefined),
          listen: () => Promise.resolve(() => undefined),
        },
        readWarm: () => Promise.resolve(null),
        readSleep: undefined,
        readQuietUntil: undefined,
        clips: undefined,
        alarm: undefined,
      },
      Face: () => null,
    },
    update: {
      read: vi.fn(() => Promise.resolve(update)),
      listen: vi.fn(() => Promise.resolve(() => undefined)),
      check: vi.fn(),
      restart: vi.fn(),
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
  it("opens the library at the widget that waits, each time it is asked to", async () => {
    window.history.replaceState(null, "", "#widgets/7");
    const { core } = fakeCore();
    core.library.read.mockResolvedValue({
      widgets: [
        { kind: "weather", name: "Weather", docks: true },
        { kind: "cpu", name: "CPU", docks: true },
      ],
      out: {
        items: [],
        dock: [],
        held: [],
        waiting: [
          { id: 3, kind: "cpu", size: "M" },
          { id: 7, kind: "weather", size: "M" },
        ],
        calendar: { locale: "en-GB", firstDay: 0, firstWeek: 2, hour12: false },
      },
    });
    render(<SettingsWindow core={core} />);
    await settle();
    const place = () => screen.getByRole("button", { name: "Place Weather" });
    expect(document.activeElement).toBe(place());
    expect(window.location.hash).toBe("#widgets");

    // The window is open, on a widget's page: the same one again.
    fireEvent.click(screen.getByRole("button", { name: "CPU" }));
    expect(screen.queryByRole("button", { name: "Place Weather" })).toBeNull();
    window.history.replaceState(null, "", "#widgets/7");
    act(() => {
      window.dispatchEvent(new HashChangeEvent("hashchange"));
    });
    await settle();
    expect(document.activeElement).toBe(place());

    // Going to a filter and back leaves the keyboard where it is.
    const dock = screen.getByRole("radio", { name: "In the dock" });
    dock.focus();
    fireEvent.click(dock);
    const all = screen.getByRole("radio", { name: "All" });
    all.focus();
    fireEvent.click(all);
    expect(document.activeElement).toBe(all);
  });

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

describe("Settings > General, the calendar", () => {
  it("removes the link, and says when there is none", async () => {
    const { core, heard } = await open("General");
    fireEvent.click(screen.getByRole("button", { name: "Remove calendar" }));
    expect(core.calendar.remove).toHaveBeenCalledOnce();
    act(() => heard.calendar?.({ ...linked, connected: false, name: null }));
    expect(screen.queryByRole("button", { name: "Remove calendar" })).toBeNull();
    expect(screen.getByText(/^No calendar\./)).toBeTruthy();
  });

  it("has the Island's switch right under it", async () => {
    const { core } = await open("General");
    const titles = ["Start with Windows", "Calendar", "Next event on the Island"];
    const rows = titles.map((title) => screen.getByText(title));
    rows.slice(1).forEach((row, at) => {
      const after = rows[at]?.compareDocumentPosition(row) ?? 0;
      expect(after & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    });
    const toggle = screen.getByRole("switch", { name: "Next event on the Island" });
    expect(toggle.getAttribute("aria-checked")).toBe("true");
    fireEvent.click(toggle);
    expect(core.nextEvent.set).toHaveBeenCalledWith(false);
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

  const withUpdate = (update: Partial<UpdateView>) =>
    open("About", saved, trial, true, {
      ...noUpdates,
      phase: "waiting",
      ...update,
    });

  it("doesn't mention updates in a build without them", async () => {
    await open("About");
    expect(screen.queryByText("Updates")).toBeNull();
    expect(screen.queryByText(/update check/)).toBeNull();
  });

  it("checks for updates when asked, and by itself while the switch is on", async () => {
    const { core } = await withUpdate({ phase: "latest" });
    expect(screen.getByText("This is the latest version.")).toBeTruthy();
    expect(screen.getByText(/the update check/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Check now" }));
    expect(core.update.check).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole("switch", { name: "Check for updates" }));
    expect(core.change).toHaveBeenCalledWith({ checkForUpdates: false });
  });

  it("restarts to update only when the user presses it", async () => {
    const { core } = await withUpdate({ phase: "ready", version: "0.2.0" });
    expect(core.update.restart).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Restart to update" }));
    expect(core.update.restart).toHaveBeenCalledTimes(1);
  });

  it("says when a version didn't start, until a newer one is ready", async () => {
    const failed = { version: "0.2.0", installed: true };
    await withUpdate({ phase: "latest", failed });
    expect(
      screen.getByText(/Version 0.2.0 didn't start, so 0.1.0 is back\./),
    ).toBeTruthy();
    expect(screen.queryByText(/This is the latest version/)).toBeNull();
    cleanup();
    await withUpdate({ phase: "ready", version: "0.2.1", failed });
    expect(screen.queryByText(/didn't start/)).toBeNull();
  });
});
