import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { AgendaView, FreeOutcome, LicenseView } from "../ipc/bindings";
import type { ScenesView } from "../scenes/core";
import { sampleWallpapers } from "../wallpapers/sample";
import type { SettingsCore, SettingsView, UpdateView } from "./core";
import { SettingsWindow } from "./SettingsWindow";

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
const trial: LicenseView = {
  standing: "trial",
  day: 5,
  daysLeft: 3,
  clockJumped: false,
  keyHint: null,
  max: 0,
  gated: false,
  trouble: null,
  paid: false,
};
const licensed: LicenseView = {
  ...trial,
  paid: true,
  standing: "licensed",
  day: 0,
  daysLeft: 0,
  clockJumped: false,
  keyHint: "KD-7Q4M-••••-••••-LW3B",
  max: 3,
};

const scenes: ScenesView = {
  on: null,
  byItself: false,
  games: true,
  scenes: [{ id: "focus", quiet: false, when: null, starts: ["Focus timer", "Next event"] }],
  keys: true,
  taken: [],
  unsaved: null,
};

const noUpdates: UpdateView = {
  phase: "off",
  version: null,
  failed: null,
  refusal: null,
};

const linked: AgendaView = {
  connected: true,
  linkLeft: null,
  name: "Fieldnote",
  updatedMs: 0,
  failed: false,
  events: [],
};

function fakeCore(
  view = saved,
  license = trial,
  freed: FreeOutcome = "done",
  update = noUpdates,
) {
  const heard: { tell?: (view: SettingsView) => void } = {};
  // What the core tells later of the license and of an update.
  const later: {
    license?: (view: LicenseView) => void;
    update?: (view: UpdateView) => void;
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
    quit: vi.fn(),
    writeFeedback: vi.fn(() => Promise.resolve(true)),
    copyAddress: vi.fn(),
    calendar: {
      read: vi.fn<SettingsCore["calendar"]["read"]>(() => Promise.resolve(linked)),
      listen: vi.fn((next: (view: AgendaView | null) => void) => {
        later.calendar = next;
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
    scenes: {
      read: vi.fn(() => Promise.resolve(scenes)),
      listen: vi.fn(() => Promise.resolve(() => undefined)),
      turnOn: vi.fn(),
      setQuiet: vi.fn(),
      setKeys: vi.fn(),
    setWhen: vi.fn(),
    setGames: vi.fn(),
    apps: vi.fn(() => Promise.resolve([])),
    },
    wallpapers: {
      read: vi.fn(() => Promise.resolve(sampleWallpapers)),
      listen: vi.fn(() => Promise.resolve(() => undefined)),
      change: vi.fn(),
      chooseFolder: vi.fn(),
      picture: vi.fn(() => Promise.resolve(null)),
    },
    update: {
      read: vi.fn(() => Promise.resolve(update)),
      listen: vi.fn((next: (view: UpdateView) => void) => {
        later.update = next;
        return Promise.resolve(() => undefined);
      }),
      check: vi.fn(),
      restart: vi.fn(),
    },
    license: {
      read: vi.fn(() => Promise.resolve(license)),
      listen: vi.fn((next: (view: LicenseView) => void) => {
        later.license = next;
        return Promise.resolve(() => undefined);
      }),
      enterKey: vi.fn(),
      free: vi.fn(() => Promise.resolve(freed)),
      open: vi.fn(),
    },
  } satisfies SettingsCore;
  return {
    core,
    heard,
    licensed: (view: LicenseView) => later.license?.(view),
    updated: (view: UpdateView) => later.update?.(view),
    calendar: (view: AgendaView | null) => later.calendar?.(view),
  };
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
        away: [], takenOut: [],
        forget: true,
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

  it("has the wallpapers, one for each Scene", async () => {
    const { core } = await open("Wallpapers");
    expect(screen.getByRole("heading", { name: "Wallpapers" })).toBeTruthy();
    fireEvent.click(screen.getByRole("radio", { name: "Game" }));
    fireEvent.click(screen.getByRole("switch", { name: "Scenes change the wallpaper" }));
    expect(core.wallpapers.change).toHaveBeenCalledWith({ inScenes: false });
  });

  it("goes to the Scenes page the Island's tile asks for", async () => {
    window.history.replaceState(null, "", "#scenes");
    const { core } = await open();
    expect(screen.getByRole("heading", { name: "Scenes" })).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Turn on Focus" }));
    expect(core.scenes.turnOn).toHaveBeenCalledWith("focus");
  });

  it("has the Glass page after Scenes", async () => {
    const { core } = await open("Glass");
    expect(screen.getByRole("heading", { name: "Glass" })).toBeTruthy();
    fireEvent.click(screen.getByRole("radio", { name: "Frost" }));
    expect(core.change).toHaveBeenCalledWith({ glass: "frost" });
  });

  it("takes the tone the core picked", async () => {
    await open(undefined, { ...saved, dark: true });
    expect(document.querySelector(".kd-set")?.getAttribute("data-tone")).toBe(
      "dark",
    );
  });

  it.each([
    ["en-GB", false, "21:27:08"],
    ["en-US", true, "9:27:08 PM"],
  ])("writes the seconds as the clock tile does in %s", async (locale, hour12, time) => {
    await open("Dock", { ...saved, seconds: true, locale, hour12 });
    // Intl puts a narrow space before PM.
    expect(document.body.textContent.replace(/\u202f/g, " ")).toContain(
      `The clock tile shows ${time} and gets a little wider.`,
    );
  });

  it("names F6 among the shortcuts", async () => {
    await open("Keyboard");
    expect(screen.getByText("F6").nextElementSibling?.textContent).toBe(
      "From the dock, go on to the Island and each desktop widget. Shift+F6 goes back.",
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
    const hide = screen.getByRole("radiogroup", { name: "Hide the dock" });
    fireEvent.click(within(hide).getByRole("radio", { name: "Always" }));
    fireEvent.click(
      screen.getByRole("switch", { name: "Keep windows clear of the dock" }),
    );
    expect(core.change.mock.calls).toEqual([
      [{ size: "l" }],
      [{ hide: "always" }],
      [{ reserve: false }],
    ]);
  });

  it("opens a slider at Custom that the dock follows, and saves once it is let go", async () => {
    const { core, heard } = await open("Dock");
    const slider = () => screen.queryByRole<HTMLInputElement>("slider", { name: "How round the corners are" });
    const sent = () => {
      const calls = core.change.mock.calls.map(([change]) => change as unknown);
      core.change.mockClear();
      return calls;
    };
    const tell = (custom: number) => {
      act(() => {
        heard.tell?.({
          ...saved,
          corners: { custom },
          cornerSlider: { ...saved.cornerSlider, now: custom },
        });
      });
    };
    expect(slider()).toBeNull();
    // Custom begins where the bar is.
    fireEvent.click(screen.getByRole("radio", { name: "Custom" }));
    expect(sent()).toEqual([{ corners: { custom: 387 } }]);
    tell(387);
    const input = slider();
    if (!input) throw new Error("no slider");
    expect([input.min, input.max, input.value]).toEqual(["64", "500", "387"]);
    expect(input.getAttribute("aria-valuetext")).toBe("Rounded, 24 px");

    // A drag: shown at each step, caught at a named one, saved at the end.
    fireEvent.change(input, { target: { value: "300" } });
    fireEvent.change(input, { target: { value: "200" } });
    expect(input.value).toBe("193");
    expect(sent()).toEqual([{ tryCorners: 300 }, { tryCorners: 193 }]);
    expect(input.getAttribute("aria-valuetext")).toBe("Slight, 12 px");
    fireEvent.pointerUp(input);
    fireEvent.blur(input);
    expect(sent()).toEqual([{ corners: { custom: 193 } }]);
    // It stands where it was let go until the core has answered.
    expect(input.value).toBe("193");
    tell(193);
    expect(input.value).toBe("193");
    tell(250);
    expect(input.value).toBe("250");

    // A key held down: a pixel each, saved when it is let go.
    fireEvent.keyDown(input, { key: "ArrowLeft" });
    fireEvent.keyDown(input, { key: "ArrowLeft" });
    fireEvent.keyUp(input, { key: "ArrowLeft" });
    expect(sent()).toEqual([{ tryCorners: 241 }, { tryCorners: 225 }, { corners: { custom: 225 } }]);
    // Tab is no key of the slider's.
    fireEvent.keyDown(input, { key: "Tab" });
    fireEvent.keyUp(input, { key: "Tab" });
    expect(sent()).toEqual([]);

    fireEvent.doubleClick(input);
    expect(sent()).toEqual([{ corners: { custom: 387 } }]);
    expect(input.value).toBe("387");
  });

  it("sets how round the dock's corners are, right under its size", async () => {
    const { core, heard } = await open("Dock");
    const corners = screen.getByRole("radiogroup", { name: "Corners" });
    const choices = within(corners).getAllByRole<HTMLInputElement>("radio");
    expect(choices.map((choice) => choice.labels?.[0]?.textContent)).toEqual(["Slight", "Rounded", "Pill", "Custom"]);
    expect(choices.map((choice) => choice.checked)).toEqual([false, true, false, false]);
    const rows = screen.getAllByRole("radiogroup").map((row) => {
      const title = document.getElementById(row.getAttribute("aria-labelledby") ?? "");
      return title?.textContent;
    });
    expect(rows[rows.indexOf("Size") + 1]).toBe("Corners");
    fireEvent.click(within(corners).getByRole("radio", { name: "Slight" }));
    fireEvent.click(within(corners).getByRole("radio", { name: "Pill" }));
    expect(core.change.mock.calls).toEqual([[{ corners: "slight" }], [{ corners: "pill" }]]);
    for (const [choice, text] of [
      ["slight", "Nearly square. The tiles in the dock go with it."],
      ["rounded", "The default."],
      ["pill", "The dock’s ends are half circles."],
    ] as const) {
      act(() => {
        heard.tell?.({ ...saved, edge: "left", corners: choice });
      });
      expect(within(corners.closest<HTMLElement>(".kd-set-row") ?? corners).getByText(text)).toBeTruthy();
    }
  });

  it("says how tall the dock is, and on the left and right how wide", async () => {
    const { heard } = await open("Dock");
    for (const [edge, across] of [
      ["bottom", "tall"],
      ["top", "tall"],
      ["left", "wide"],
      ["right", "wide"],
    ] as const) {
      for (const [size, text] of [
        ["s", `Small: 48 px ${across}, for a laptop screen.`],
        ["m", `Medium: 62 px ${across}.`],
        ["l", `Large: 76 px ${across}, for a big or distant screen.`],
      ] as const) {
        act(() => {
          heard.tell?.({ ...saved, edge, size });
        });
        expect(screen.getByText(text)).toBeTruthy();
      }
    }
  });

  it("puts the dock on another edge, and says what that changes", async () => {
    const { core, heard } = await open("Dock");
    const place = screen.getByRole("radiogroup", { name: "Position" });
    const edges = within(place).getAllByRole<HTMLInputElement>("radio");
    expect(edges.map((edge) => edge.labels?.[0]?.textContent)).toEqual(["Bottom", "Top", "Left", "Right"]);
    expect(edges.map((edge) => edge.checked)).toEqual([true, false, false, false]);
    expect(screen.getByText("The default. Every tile at full size.")).toBeTruthy();
    fireEvent.click(screen.getByRole("radio", { name: "Left" }));
    expect(core.change.mock.calls).toEqual([[{ edge: "left" }]]);
    act(() => {
      heard.tell?.({ ...saved, edge: "left" });
    });
    expect(screen.getByRole<HTMLInputElement>("radio", { name: "Left" }).checked).toBe(true);
    expect(screen.getByText("Every widget becomes a small tile. Panels open toward the screen.")).toBeTruthy();
  });

  it("sets whether the Island lies over windows, and says what each choice does", async () => {
    const { core, heard } = await open("Dock");
    const island = screen.getByRole("radiogroup", { name: "Island" });
    const choices = within(island).getAllByRole<HTMLInputElement>("radio");
    expect(choices.map((choice) => choice.labels?.[0]?.textContent)).toEqual(["Automatic", "Always", "Off"]);
    expect(choices.map((choice) => choice.checked)).toEqual([true, false, false]);
    expect(screen.getByText(/steps aside while a window is under it/)).toBeTruthy();
    fireEvent.click(within(island).getByRole("radio", { name: "Always" }));
    fireEvent.click(within(island).getByRole("radio", { name: "Off" }));
    expect(core.change.mock.calls).toEqual([[{ island: "always" }], [{ island: "off" }]]);
    act(() => {
      heard.tell?.({ ...saved, island: "off" });
    });
    expect(screen.getByText("The Island never shows. A timer that ends still tells you.")).toBeTruthy();
  });

  it("hides the dock when a window is in the way", async () => {
    const { core } = await open("Dock");
    fireEvent.click(
      screen.getByRole("radio", { name: "When a window is in the way" }),
    );
    expect(core.change.mock.calls).toEqual([[{ hide: "inTheWay" }]]);
  });

  it.each(["always", "inTheWay"] as const)(
    "says that a dock that hides keeps no space: %s",
    async (hide) => {
      await open("Dock", { ...saved, hide });
      expect(screen.getByText(/keeps no space, so this/)).toBeTruthy();
    },
  );

  it("sets Alt+Tab and starting with Windows", async () => {
    const { core } = await open();
    fireEvent.click(screen.getByRole("switch", { name: "Start with Windows" }));
    fireEvent.click(screen.getByRole("button", { name: "Keyboard" }));
    fireEvent.click(screen.getByRole("switch", { name: "Use Kaleo Dock’s Alt+Tab" }));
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
    const { core, calendar } = await open("General");
    fireEvent.click(screen.getByRole("button", { name: "Remove calendar" }));
    expect(core.calendar.remove).toHaveBeenCalledOnce();
    act(() => calendar({ ...linked, connected: false, name: null }));
    expect(screen.queryByRole("button", { name: "Remove calendar" })).toBeNull();
    expect(screen.getByText(/^No calendar\./)).toBeTruthy();
  });

  it("switches the next event on the Island, right under it", async () => {
    const { core } = await open("General");
    const row = screen.getByText("Next event on the Island");
    const after = screen.getByText("Calendar").compareDocumentPosition(row);
    expect(after & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    const toggle = screen.getByRole("switch", { name: "Next event on the Island" });
    expect(toggle.getAttribute("aria-checked")).toBe("true");
    fireEvent.click(toggle);
    expect(core.nextEvent.set).toHaveBeenCalledWith(false);
  });
});

describe("Settings > License", () => {
  it("shows the trial's days, and leads to a key", async () => {
    const { core } = await open("License");
    expect(screen.getByText("3 days left")).toBeTruthy();
    expect(screen.getByRole("meter").getAttribute("aria-valuenow")).toBe("5");
    fireEvent.click(screen.getByRole("button", { name: "Buy a license" }));
    fireEvent.click(screen.getByRole("button", { name: "Enter license key" }));
    expect(core.license.open).toHaveBeenCalledWith("buy");
    expect(core.license.enterKey).toHaveBeenCalledTimes(1);
  });

  it.each([
    [{ daysLeft: 7 }, "7 days left"],
    [{ daysLeft: 1, ends: "today at 18:40" }, "Ends today at 18:40"],
    [{ daysLeft: 1, ends: "tomorrow at 10:42" }, "Ends tomorrow at 10:42"],
    [{ daysLeft: 1, ends: null }, "1 day left"],
  ])("counts what is left of the trial: %o", async (part, text) => {
    await open("License", saved, { ...trial, ...part });
    expect(screen.getByText(text)).toBeTruthy();
    expect(document.body.textContent).not.toMatch(/end of day 7/);
  });

  it("asks once before it releases this PC, in the same place", async () => {
    const { core } = await open("License", saved, licensed, "done");
    const press = (name: string, detail = 1) => {
      fireEvent.click(screen.getByRole("button", { name }), { detail });
    };
    press("Release this PC");
    const asks = screen.getByRole("group", { name: "Release this PC?" });
    expect(asks.textContent).toBe(
      "Release this PC?It forgets the key, and the spot is free for another PC.ReleaseKeep",
    );
    expect(screen.queryByRole("button", { name: "Release this PC" })).toBeNull();
    const keep = screen.getByRole("button", { name: "Keep" });
    expect(document.activeElement).toBe(keep);
    // The second click of a double click is no answer.
    press("Release", 2);
    await settle();
    expect(core.license.free).not.toHaveBeenCalled();

    press("Keep");
    expect(screen.queryByRole("group", { name: "Release this PC?" })).toBeNull();
    expect(document.activeElement).toBe(
      screen.getByRole("button", { name: "Release this PC" }),
    );
    expect(core.license.free).not.toHaveBeenCalled();

    press("Release this PC");
    press("Release");
    await settle();
    expect(core.license.free).toHaveBeenCalledTimes(1);
  });

  // KD-186: the page changes under the press, and the focus was lost.
  it("goes on to the way back once this PC is released", async () => {
    const { core, licensed: tell } = await open("License", saved, licensed, "done");
    fireEvent.click(screen.getByRole("button", { name: "Release this PC" }));
    const release = screen.getByRole("button", { name: "Release" });
    release.focus();
    fireEvent.click(release);
    expect(document.activeElement).toBe(release);
    await settle();
    expect(core.license.free).toHaveBeenCalledTimes(1);
    act(() => tell({ ...trial, trouble: "released", paid: true }));
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Enter license key" }));
  });

  it("says which day of the trial it is, not only its number", async () => {
    await open("License", saved, { ...trial, day: 1 });
    expect(screen.getByRole("meter").getAttribute("aria-valuetext")).toBe("Day 1 of 7");
  });

  it("frees this PC, and says so when the site can't be reached", async () => {
    const { core } = await open("License", saved, licensed, "offline");
    expect(screen.getByText("KD-7Q4M-••••-••••-LW3B")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Release this PC" }));
    fireEvent.click(screen.getByRole("button", { name: "Release" }));
    await settle();
    expect(core.license.free).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("alert").textContent).toContain(
      "Can’t reach the license server. Check your connection and try again. This PC keeps its key.",
    );
  });

  it("keeps the key when the server doesn't confirm the release", async () => {
    await open("License", saved, licensed, "unconfirmed");
    fireEvent.click(screen.getByRole("button", { name: "Release this PC" }));
    fireEvent.click(screen.getByRole("button", { name: "Release" }));
    await settle();
    expect(screen.getByRole("alert").textContent).toBe(
      "The license server didn’t confirm the release. Try again in a minute. This PC keeps its key.",
    );
  });

  it("sells nothing in the trial to a PC that has held a key", async () => {
    await open("License", saved, { ...trial, paid: true, trouble: "released" });
    expect(screen.getByText("Free trial")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Enter license key" })).toBeTruthy();
    expect(document.body.textContent).not.toMatch(/Buy/);
  });

  it("doesn't blame the connection when the server is busy", async () => {
    await open("License", saved, licensed, "busy");
    fireEvent.click(screen.getByRole("button", { name: "Release this PC" }));
    fireEvent.click(screen.getByRole("button", { name: "Release" }));
    await settle();
    expect(screen.getByRole("alert").textContent).toBe(
      "The license server is busy. Try again in a minute. This PC keeps its key.",
    );
  });

  it.each(["trial", "ended"] as const)(
    "has no trial days, and no trial over, for files nobody can read: %s",
    async (standing) => {
      const { core } = await open("License", saved, {
        ...trial,
        standing,
        trouble: "unreadable",
      });
      expect(
        screen.getByText("Kaleo Dock can’t read your license on this PC"),
      ).toBeTruthy();
      expect(screen.queryByRole("meter")).toBeNull();
      expect(document.body.textContent).not.toMatch(/trial|days? left|free/i);
      fireEvent.click(
        screen.getByRole("button", { name: "Enter license key" }),
      );
      expect(core.license.enterKey).toHaveBeenCalledTimes(1);
    },
  );
});

describe("Settings > General", () => {
  it("quits, and says when the dock is back", async () => {
    const { core } = await open("General");
    expect(screen.getByText(/^Windows’ taskbar comes back until/)).toBeTruthy();
    expect(core.quit).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Quit Kaleo Dock" }));
    expect(core.quit).toHaveBeenCalledTimes(1);
  });
});

describe("Settings > About", () => {
  it("names the commit beside the version, except in a release", async () => {
    await open("About", { ...saved, commit: "71dc5545" });
    expect(screen.getByText("Kaleo Dock 0.1.0 (71dc5545)")).toBeTruthy();
    const { readFileSync } = await import("node:fs");
    expect(readFileSync(".github/workflows/ci.yml", "utf8")).toContain("KALEO_COMMIT:");
    expect(readFileSync(".github/workflows/release.yml", "utf8")).not.toContain("KALEO_COMMIT");
  });

  it("has the version, feedback and diagnostics", async () => {
    const { core } = await open("About");
    expect(screen.getByText("Kaleo Dock 0.1.0")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Write an email" }));
    fireEvent.click(screen.getByRole("button", { name: "Copy diagnostics" }));
    expect(core.writeFeedback).toHaveBeenCalledTimes(1);
    expect(core.copyDiagnostics).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("button", { name: "Copied" })).toBeTruthy();
  });

  it("shows the address to copy when no mail app answers", async () => {
    const { core } = await open("About");
    const write = () => {
      fireEvent.click(screen.getByRole("button", { name: "Write an email" }));
      return settle();
    };
    await write();
    expect(screen.queryByRole("button", { name: "Copy" })).toBeNull();

    core.writeFeedback.mockImplementation(() => Promise.resolve(false));
    await write();
    expect(screen.getByText("support@kaleodock.com")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Copy" }));
    expect(core.copyAddress).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("button", { name: "Copied" })).toBeTruthy();
  });

  const withUpdate = (update: Partial<UpdateView>) =>
    open("About", saved, trial, "done", {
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

  // KD-186: "Check now" switched itself off and dropped the focus, and
  // what it found was never read out.
  it("keeps the focus on Check now, and reads out what it found", async () => {
    const { core, updated } = await withUpdate({ phase: "latest" });
    const check = screen.getByRole<HTMLButtonElement>("button", { name: "Check now" });
    check.focus();
    act(() => updated({ phase: "looking", version: null, failed: null, refusal: null }));
    expect(document.activeElement).toBe(check);
    expect(check.getAttribute("aria-disabled")).toBe("true");
    expect(check.disabled).toBe(false);
    fireEvent.click(check);
    expect(core.update.check).not.toHaveBeenCalled();
    act(() => updated({ phase: "latest", version: null, failed: null, refusal: null }));
    expect(screen.getByText("This is the latest version.").closest("[role='status']")).toBeTruthy();
    expect(document.activeElement).toBe(check);
  });

  it("restarts to update only when the user presses it", async () => {
    const { core } = await withUpdate({ phase: "ready", version: "0.2.0" });
    expect(core.update.restart).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Restart to update" }));
    expect(core.update.restart).toHaveBeenCalledTimes(1);
  });

  it("says what is in the way of an update, and offers it again", async () => {
    await withUpdate({
      phase: "refused",
      version: "0.2.0",
      refusal: { kind: "noRoom", mb: 120 },
    });
    expect(screen.getByText(/enough room .* It needs 120 MB more\./)).toBeTruthy();
    expect(
      screen.getByRole("button", { name: "Restart to update" }),
    ).toBeTruthy();
    cleanup();
    await withUpdate({
      phase: "refused",
      version: "0.2.0",
      refusal: { kind: "held" },
    });
    expect(screen.getByText(/Another program is using/)).toBeTruthy();
  });

  it("says when a version didn't start, until a newer one is ready", async () => {
    const failed = { version: "0.2.0", installed: true };
    await withUpdate({ phase: "latest", failed });
    expect(
      screen.getByText(/Version 0.2.0 didn’t start, so 0.1.0 is back\./),
    ).toBeTruthy();
    expect(screen.queryByText(/This is the latest version/)).toBeNull();
    cleanup();
    await withUpdate({ phase: "ready", version: "0.2.1", failed });
    expect(screen.queryByText(/didn’t start/)).toBeNull();
  });

  // Four of the library's 164 px previews with 8 between them, in a window
  // of 960: Windows' own bar of 15 px left room for three.
  it("leaves the widget library room for four columns beside its bar", async () => {
    const { readFileSync } = await import("node:fs");
    const settings = readFileSync("src/settings/settings.css", "utf8");
    const px = (css: string, what: RegExp) => Number(what.exec(css)?.[1]);
    const bar = px(settings, /\.kd-set-content::-webkit-scrollbar \{\s+width: (\d+)px/);
    const nav = px(settings, /\.kd-set-nav-item \{[^}]*width: (\d+)px/) + 2 * 12 + 1;
    const library = readFileSync("src/library/library.css", "utf8");
    const preview = px(library, /repeat\(auto-fill, (\d+)px\)/);
    expect(960 - 2 - nav - 2 * 24 - bar).toBeGreaterThanOrEqual(4 * preview + 3 * 8);
  });
});
