import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type {
  AppClick,
  AppDragEnd,
  AppIcon,
  PxRect,
  DockAppInfo,
  DockCore,
  DockPlacement,
  KeysTo,
} from "../ipc/core";
import { Apps, ENTER_WAIT_MS, appLabel, moreLabel } from "./Apps";
import { SLIDE_MS } from "./magnify";
import type { Box } from "./raised";
import { MORE_TOOLTIP_KEY, PREVIEW_DWELL_MS, START_TOOLTIP_KEY, TOOLTIP_DWELL_MS } from "./usePreviewTrigger";
import { readFileSync } from "node:fs";

const notepad: DockAppInfo = {
  key: "path:c:\\windows\\notepad.exe",
  name: "Notepad",
  pinned: true,
  active: false,
  attention: false,
  starting: false,
  cameBack: false,
  windows: [],
};

function fakeCore(initial: DockAppInfo[], icons: AppIcon[] = []) {
  let appsListener: ((apps: DockAppInfo[]) => void) | undefined;
  let iconsListener: ((icons: AppIcon[]) => void) | undefined;
  let focusListener: (() => void) | undefined;
  let keysListener: ((to: KeysTo) => void) | undefined;
  let escapeListener: (() => void) | undefined;
  const placement: DockPlacement = {
    edge: "bottom",
    size: "m",
    reserve: true,
    glassPx: 62,
    gapPx: 8,
    grownPx: 0,
    movePx: 0,
    windowWidthPx: 0,
    windowHeightPx: 0,
    hidden: false,
    changing: false,
  };
  const core = {
    getPlacement: vi.fn(() => Promise.resolve(placement)),
    onPlacement: vi.fn(() => Promise.resolve(() => undefined)),
    ready: vi.fn(() => Promise.resolve(true)),
    settled: vi.fn(() => Promise.resolve()),
    slid: vi.fn<(hidden: boolean) => Promise<void>>(() => Promise.resolve()),
    openMenu: vi.fn(() => Promise.resolve()),
    setActive: vi.fn(() => Promise.resolve()),
    setRaised: vi.fn(() => Promise.resolve()),
    reportHoverFrame: vi.fn(() => Promise.resolve()),
    reportMotion: vi.fn(() => Promise.resolve()),
    reportTray: vi.fn(() => Promise.resolve()),
    reportTexts: vi.fn(({ nth }: { nth: number }) => Promise.resolve({ nth, patches: [] })),
    onPatches: vi.fn(() => Promise.resolve(() => undefined)),
    onPulse: vi.fn(() => Promise.resolve(() => undefined)),
    onFocusApps: vi.fn((next: () => void) => {
      focusListener = next;
      return Promise.resolve(() => {
        focusListener = undefined;
      });
    }),
    onKeysToDock: vi.fn((next: (to: KeysTo) => void) => {
      keysListener = next;
      return Promise.resolve(() => {
        keysListener = undefined;
      });
    }),
    getApps: vi.fn(() => Promise.resolve(initial)),
    onApps: vi.fn((next: (apps: DockAppInfo[]) => void) => {
      appsListener = next;
      return Promise.resolve(() => {
        appsListener = undefined;
      });
    }),
    getAppIcons: vi.fn(() => Promise.resolve(icons)),
    onAppIcons: vi.fn((next: (icons: AppIcon[]) => void) => {
      iconsListener = next;
      return Promise.resolve(() => {
        iconsListener = undefined;
      });
    }),
    dockPressed: vi.fn<DockCore["dockPressed"]>(() => Promise.resolve()),
    returnKeyboard: vi.fn(() => Promise.resolve()),
    keysOn: vi.fn(() => Promise.resolve()),
    clickApp: vi.fn<(key: string, click: AppClick) => Promise<void>>(() => Promise.resolve()),
    openAppMenu: vi.fn<(key: string, anchor: PxRect, keyboard: boolean, windowMenu: boolean) => Promise<void>>(() =>
      Promise.resolve(),
    ),
    openMoreApps: vi.fn<DockCore["openMoreApps"]>(() => Promise.resolve()),
    reportBehind: vi.fn<DockCore["reportBehind"]>(() => Promise.resolve()),
    openStart: vi.fn(() => Promise.resolve()),
    showDesktop: vi.fn(() => Promise.resolve()),
    openSearch: vi.fn(() => Promise.resolve()),
    showPreview: vi.fn<(key: string, anchor: PxRect) => Promise<void>>(() => Promise.resolve()),
    hidePreview: vi.fn(() => Promise.resolve()),
    showTooltip: vi.fn<(key: string, anchor: PxRect) => Promise<void>>(() => Promise.resolve()),
    hideTooltip: vi.fn(() => Promise.resolve()),
    getDragThreshold: vi.fn(() => Promise.resolve(4)),
    dragStarted: vi.fn(() => Promise.resolve()),
    dragApp: vi.fn<(key: string, end: AppDragEnd) => Promise<void>>(() => Promise.resolve()),
    dragOutside: vi.fn<(key: string | null) => Promise<void>>(() => Promise.resolve()),
    onDragEscape: vi.fn((next: () => void) => {
      escapeListener = next;
      return Promise.resolve(() => {
        escapeListener = undefined;
      });
    }),
  } satisfies DockCore;
  return {
    core,
    emitApps: (apps: DockAppInfo[]) => appsListener?.(apps),
    emitIcons: (added: AppIcon[]) => iconsListener?.(added),
    emitFocus: () => focusListener?.(),
    emitKeys: (to: KeysTo) => keysListener?.(to),
    emitEscape: () => escapeListener?.(),
  };
}

async function settle() {
  await act(async () => {
    await Promise.resolve();
  });
}

describe("appLabel", () => {
  it("says what a sighted user sees on the slot", () => {
    expect(appLabel(notepad)).toBe("Notepad, not running");
    expect(appLabel({ ...notepad, starting: true })).toBe("Notepad, starting");
    const open = {
      ...notepad,
      windows: [{ id: "1", title: "a", minimized: false }],
    };
    expect(appLabel({ ...open, active: true })).toBe("Notepad, 1 window, in front");
    const two = {
      ...open,
      windows: [...open.windows, { id: "2", title: "b", minimized: true }],
    };
    expect(appLabel({ ...two, attention: true })).toBe("Notepad, 2 windows, wants attention");
  });

  it("never draws attention like the keyboard focus ring", () => {
    // Vitest runs from the project root.
    const css = readFileSync("src/dock/Apps.css", "utf8");
    const attention = [...css.matchAll(/\.app\[data-attention\][^{]*\{([^}]*)\}/g)]
      .map((match) => match[1] ?? "")
      .join("\n");
    // The focus ring is a crisp accent line; attention is a soft glow.
    expect(attention).not.toMatch(/outline|border|inset/);
    expect(attention).toMatch(/box-shadow: 0 0 calc\(8px/);
  });
});

describe("Apps", () => {
  it("lists the apps with their state", async () => {
    const running = {
      ...notepad,
      windows: [{ id: "1", title: "a", minimized: false }],
      active: true,
    };
    const { core } = fakeCore([running]);
    render(<Apps core={core} edge="bottom" />);
    await settle();
    const button = screen.getByRole("button", {
      name: "Notepad, 1 window, in front",
    });
    expect(button.dataset.running).toBe("true");
    expect(button.dataset.active).toBe("true");
    expect(button.dataset.attention).toBeUndefined();
    expect(button.dataset.starting).toBeUndefined();
  });

  it("shows an app started from the dock as starting, inside a named list", async () => {
    const { core } = fakeCore([{ ...notepad, key: "slack", name: "Slack", starting: true }]);
    render(<Apps core={core} edge="bottom" />);
    await settle();
    const list = screen.getByRole("list", { name: "Apps" });
    const button = screen.getByRole("button", { name: "Slack, starting" });
    expect(list.contains(button)).toBe(true);
    expect(button.closest("li")).not.toBeNull();
    expect(button.dataset.starting).toBe("true");
  });

  it("follows the core's updates, and an update beats a late first answer", async () => {
    let answer: (apps: DockAppInfo[]) => void = () => undefined;
    const { core, emitApps } = fakeCore([]);
    core.getApps.mockImplementation(
      () =>
        new Promise((resolve) => {
          answer = resolve;
        }),
    );
    render(<Apps core={core} edge="bottom" />);
    await settle();
    act(() => {
      emitApps([{ ...notepad, name: "New" }]);
    });
    await act(async () => {
      answer([{ ...notepad, name: "Old" }]);
      await Promise.resolve();
    });
    expect(screen.getByRole("button", { name: "New, not running" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Old" })).toBeNull();
  });

  it("opens a new app's slot first and shows its icon after, never at start-up", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    try {
      const paint = { ...notepad, key: "aumid:paint", name: "Paint" };
      const { core, emitApps } = fakeCore([notepad]);
      render(<Apps core={core} edge="bottom" />);
      await settle();
      const slot = (name: RegExp) => screen.getByRole("button", { name }).closest("li");
      expect(slot(/^Notepad/)?.dataset.entering).toBeUndefined();
      act(() => {
        emitApps([notepad, paint]);
      });
      // In the list, holding its place, but not drawn yet.
      expect(slot(/^Paint/)?.dataset.entering).toBe("true");
      expect(slot(/^Notepad/)?.dataset.entering).toBeUndefined();
      act(() => {
        vi.advanceTimersByTime(ENTER_WAIT_MS);
      });
      expect(slot(/^Paint/)?.dataset.entering).toBeUndefined();
    } finally {
      vi.useRealTimers();
    }
  });

  // The sound tile has two buttons and draws one of them (KD-602).
  it("takes the keyboard on Win+B past a button that isn't drawn", async () => {
    const { core, emitKeys } = fakeCore([notepad]);
    const { container } = render(<Apps core={core} edge="bottom" />);
    await settle();
    const tray = document.createElement("div");
    tray.className = "tray";
    tray.innerHTML =
      '<div class="tile"><button type="button" style="display: none">Mute</button><button type="button">Speakers</button></div>';
    container.append(tray);
    act(() => {
      emitKeys("tray");
    });
    expect(document.activeElement?.textContent).toBe("Speakers");
    tray.remove();
  });

  // Lane 3's film, 27 December: in one start of six every app was a letter
  // for 450 ms, and then its picture (KD-527).
  it("keeps the place of a late icon empty at first, not with a letter", async () => {
    const { container } = render(<Apps core={fakeCore([notepad]).core} edge="bottom" />);
    await settle();
    const sheet = document.head.appendChild(document.createElement("style"));
    sheet.textContent = `:root { --kd-ease-standard: ease; } ${readFileSync("src/dock/Apps.css", "utf8")}`;
    const letter = container.querySelector(".app-icon-blank");
    if (!letter) throw new Error("the letter");
    expect(getComputedStyle(letter).animation).toBe("0s 1s both app-letter");
    // Starting it and its first window don't begin the wait again.
    letter.closest(".app")?.setAttribute("data-starting", "true");
    expect(getComputedStyle(letter).animation).toContain("0s 1s both app-letter");
    sheet.remove();
  });

  it("shows the icon once Windows gives it, else the first letter", async () => {
    const { core, emitIcons } = fakeCore([notepad]);
    const { container } = render(<Apps core={core} edge="bottom" />);
    await settle();
    expect(container.querySelector(".app-icon-blank")?.textContent).toBe("N");
    act(() => {
      emitIcons([{ key: notepad.key, url: "data:image/png;base64,AA==" }]);
    });
    expect(container.querySelector("img.app-icon")?.getAttribute("src")).toBe("data:image/png;base64,AA==");
  });

  it("hands every click to the core with its keys, which decides from what Windows shows", async () => {
    const open = { ...notepad, windows: [{ id: "1", title: "a", minimized: false }] };
    const { core } = fakeCore([open]);
    render(<Apps core={core} edge="bottom" />);
    await settle();
    const button = screen.getByRole("button", { name: "Notepad, 1 window" });
    fireEvent.click(button);
    fireEvent.click(button, { shiftKey: true });
    fireEvent.click(button, { ctrlKey: true });
    fireEvent(button, new MouseEvent("auxclick", { bubbles: true, button: 1 }));
    // A right button's auxclick is the menu's, never a click.
    fireEvent(button, new MouseEvent("auxclick", { bubbles: true, button: 2 }));
    const clicks = core.clickApp.mock.calls.map(([key, click]) => ({
      key,
      ctrl: click.ctrl,
      shift: click.shift,
      middle: click.middle,
      seenRunning: click.seenRunning,
    }));
    const plain = { key: open.key, ctrl: false, shift: false, middle: false, seenRunning: true };
    expect(clicks).toEqual([plain, { ...plain, shift: true }, { ...plain, ctrl: true }, { ...plain, middle: true }]);
  });

  it("opens the app's menu, not the dock's, by mouse and keyboard", async () => {
    const { core } = fakeCore([notepad]);
    const dockMenu = vi.fn();
    render(
      <div onContextMenu={dockMenu}>
        <Apps core={core} edge="bottom" />
      </div>,
    );
    await settle();
    const button = screen.getByRole("button", { name: "Notepad, not running" });
    fireEvent.contextMenu(button);
    fireEvent.contextMenu(button, { shiftKey: true });
    fireEvent.keyDown(button, { key: "F10", shiftKey: true });
    fireEvent.keyDown(button, { key: "ContextMenu" });
    // Opened from the keyboard or by mouse; Shift+right-click is the window menu.
    expect(core.openAppMenu.mock.calls.map(([key, , keyboard, windowMenu]) => [key, keyboard, windowMenu])).toEqual([
      [notepad.key, false, false],
      [notepad.key, false, true],
      [notepad.key, true, false],
      [notepad.key, true, false],
    ]);
    expect(dockMenu).not.toHaveBeenCalled();
  });

  it("anchors an app's menu where its slot rests, not where magnify draws it", async () => {
    const { core } = fakeCore([notepad]);
    render(<Apps core={core} edge="bottom" />);
    await settle();
    const button = screen.getByRole("button", { name: "Notepad, not running" });
    const slot = button.closest("li");
    const list = button.closest("ul");
    if (!slot || !list) throw new Error("no slot");
    // Magnify draws the slot 20 px right of its place; the icons settle
    // back as the menu opens, so the menu goes over the resting place.
    const rect = (left: number, top: number, width: number, height: number) =>
      ({ left, top, right: left + width, bottom: top + height, width, height, x: left, y: top }) as DOMRect;
    vi.spyOn(button, "getBoundingClientRect").mockReturnValue(rect(170, 9, 44, 44));
    vi.spyOn(list, "getBoundingClientRect").mockReturnValue(rect(100, 9, 400, 44));
    Object.defineProperties(slot, {
      offsetParent: { value: list },
      offsetLeft: { value: 50 },
      offsetTop: { value: 0 },
      offsetWidth: { value: 44 },
      offsetHeight: { value: 44 },
    });
    fireEvent.contextMenu(button);
    expect(core.openAppMenu.mock.calls[0]?.[1]).toEqual({ x: 150, y: 9, width: 44, height: 44 });
  });

  it("starts with a Start button that opens the Start menu", async () => {
    const { core } = fakeCore([notepad]);
    render(<Apps core={core} edge="bottom" />);
    await settle();
    const buttons = screen.getAllByRole("button");
    expect(buttons.map((button) => button.getAttribute("aria-label"))).toEqual([
      "Start",
      "Search",
      "Notepad, not running",
    ]);
    fireEvent.click(screen.getByRole("button", { name: "Start" }));
    expect(core.openStart).toHaveBeenCalledTimes(1);
    expect(core.clickApp).not.toHaveBeenCalled();
  });

  it("has a Search button after Start that opens search lined up with Start", async () => {
    const { core } = fakeCore([notepad]);
    render(<Apps core={core} edge="bottom" />);
    await settle();
    const search = screen.getByRole("button", { name: "Search" });
    expect(search.getAttribute("data-opener")).toBe("search");
    const start = screen.getByRole("button", { name: "Start" });
    start.getBoundingClientRect = () => new DOMRect(10, 20, 44, 44);
    fireEvent.click(search, { detail: 1 });
    expect(core.openSearch).toHaveBeenCalledTimes(1);
    expect(core.openSearch).toHaveBeenLastCalledWith(expect.anything(), false);
    fireEvent.click(search, { detail: 0 });
    expect(core.openSearch).toHaveBeenLastCalledWith(expect.anything(), true);
    expect(core.clickApp).not.toHaveBeenCalled();
  });

  it("takes focus to the app in front, else the first app, when the shortcut is pressed", async () => {
    const paint = { ...notepad, key: "aumid:paint", name: "Paint" };
    const front = {
      ...notepad,
      windows: [{ id: "1", title: "a", minimized: false }],
      active: true,
    };
    const { core, emitFocus, emitApps } = fakeCore([paint, front]);
    render(<Apps core={core} edge="bottom" />);
    await settle();
    act(() => {
      emitFocus();
    });
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Notepad, 1 window, in front" }));
    // Nothing in front: the first app after Start.
    act(() => {
      emitApps([paint, { ...front, active: false }]);
    });
    act(() => {
      emitFocus();
    });
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Paint, not running" }));
  });

  it("shows the focus ring right after the shortcut, and Esc gives the keyboard back", async () => {
    const { core, emitFocus } = fakeCore([notepad]);
    render(<Apps core={core} edge="bottom" />);
    await settle();
    const list = screen.getByRole("list", { name: "Apps" });
    act(() => {
      emitFocus();
    });
    // The ring rule (.apps[data-keys] .app:focus) holds before any arrow key.
    expect(list.dataset.keys).toBe("");
    const css = readFileSync("src/dock/Apps.css", "utf8");
    expect(css).toMatch(/\.apps\[data-keys\] \.app:focus/);
    const focused = document.activeElement;
    if (!(focused instanceof HTMLElement)) throw new Error("nothing focused");
    fireEvent.keyDown(focused, { key: "Escape" });
    expect(list.dataset.keys).toBeUndefined();
    expect(document.activeElement).toBe(document.body);
    expect(core.returnKeyboard).toHaveBeenCalledTimes(1);
    // A pointer press ends keyboard mode too.
    act(() => {
      emitFocus();
    });
    fireEvent.pointerDown(list);
    expect(list.dataset.keys).toBeUndefined();
  });

  it("takes the keyboard to the first app on Win+T, and to the next app on each Win+T after", async () => {
    const paint = { ...notepad, key: "aumid:paint", name: "Paint" };
    const { core, emitKeys } = fakeCore([notepad, paint]);
    render(<Apps core={core} edge="bottom" />);
    await settle();
    const list = screen.getByRole("list", { name: "Apps" });
    const first = screen.getByRole("button", { name: "Notepad, not running" });
    const second = screen.getByRole("button", { name: "Paint, not running" });
    // Another window in front: the first app.
    act(() => {
      emitKeys("firstApp");
    });
    expect(document.activeElement).toBe(first);
    expect(list.dataset.keys).toBe("");
    // The dock still in front: on to the next app.
    act(() => {
      emitKeys("nextApp");
    });
    expect(document.activeElement).toBe(second);
    // Past the last app, round to the first; Start is never one of them.
    act(() => {
      emitKeys("nextApp");
    });
    expect(document.activeElement).toBe(first);
    // From the app the arrow keys moved to.
    second.focus();
    act(() => {
      emitKeys("nextApp");
    });
    expect(document.activeElement).toBe(first);
    // The core focusing the web view again on a second Win+T: focus goes
    // nowhere for a moment. The next Win+T still moves on from the app the
    // last one focused (CI: every second Win+T went back to the first app
    // while the page judged this from its own focus).
    fireEvent.focusOut(first, { relatedTarget: null });
    first.blur();
    await act(async () => {
      await new Promise((done) => setTimeout(done, 0));
    });
    act(() => {
      emitKeys("nextApp");
    });
    expect(document.activeElement).toBe(second);
    // After Esc, or with another app in front, the core says firstApp and
    // Win+T starts from the first app again.
    fireEvent.keyDown(second, { key: "Escape" });
    act(() => {
      emitKeys("firstApp");
    });
    expect(document.activeElement).toBe(first);
  });

  it("forgets its place once the keyboard leaves the page, even for one of Kaleo's menus", async () => {
    const paint = { ...notepad, key: "aumid:paint", name: "Paint" };
    const clock = { ...notepad, key: "aumid:clock", name: "Clock" };
    const { core, emitKeys } = fakeCore([notepad, paint, clock]);
    render(<Apps core={core} edge="bottom" />);
    await settle();
    const first = screen.getByRole("button", { name: "Notepad, not running" });
    const second = screen.getByRole("button", { name: "Paint, not running" });
    act(() => {
      emitKeys("firstApp");
    });
    act(() => {
      emitKeys("nextApp");
    });
    expect(document.activeElement).toBe(second);
    // A menu window takes the keyboard: the page loses it.
    const hasFocus = vi.spyOn(document, "hasFocus").mockReturnValue(false);
    second.blur();
    fireEvent.blur(window);
    await act(async () => {
      await new Promise((done) => setTimeout(done, 0));
    });
    hasFocus.mockRestore();
    // Back on the dock with no app focused: the first app, not the next.
    act(() => {
      emitKeys("nextApp");
    });
    expect(document.activeElement).toBe(first);
  });

  it("opens the app's menu from the keyboard on Win+Alt+N", async () => {
    const paint = { ...notepad, key: "aumid:paint", name: "Paint" };
    const { core, emitKeys } = fakeCore([notepad, paint]);
    render(<Apps core={core} edge="bottom" />);
    await settle();
    act(() => {
      emitKeys({ appMenu: "aumid:paint" });
    });
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Paint, not running" }));
    expect(core.openAppMenu).toHaveBeenCalledTimes(1);
    const [key, , keyboard, windowMenu] = core.openAppMenu.mock.calls[0] ?? [];
    expect([key, keyboard, windowMenu]).toEqual(["aumid:paint", true, false]);
    // An app that has gone since: nothing opens.
    act(() => {
      emitKeys({ appMenu: "aumid:gone" });
    });
    expect(core.openAppMenu).toHaveBeenCalledTimes(1);
  });

  it("takes the keyboard to the tray on Win+B: the Hidden icons chevron, else the first tile", async () => {
    const { core, emitKeys } = fakeCore([notepad]);
    const { container } = render(<Apps core={core} edge="bottom" />);
    await settle();
    const tray = document.createElement("div");
    tray.className = "tray";
    tray.innerHTML = '<button type="button" class="tile">Wi-Fi</button><button type="button" class="tile">Clock</button>';
    container.append(tray);
    act(() => {
      emitKeys("tray");
    });
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Wi-Fi" }));
    // The ring shows at once (.tray[data-keys] .tile:focus) and goes when
    // focus leaves the tray.
    expect(tray.dataset.keys).toBe("");
    const css = readFileSync("src/tray/Tray.css", "utf8");
    expect(css).toMatch(/\.tray\[data-keys\] \.tile:focus/);
    expect(css).toMatch(/\.tray\[data-keys\] \.overflow:focus/);
    screen.getByRole("button", { name: "Notepad, not running" }).focus();
    expect(tray.dataset.keys).toBeUndefined();
    const mirrors = document.createElement("div");
    mirrors.innerHTML = '<button type="button" class="overflow" aria-label="Show hidden icons"></button>';
    tray.prepend(mirrors);
    act(() => {
      emitKeys("tray");
    });
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Show hidden icons" }));
    tray.remove();
  });

  it("moves focus along the dock with the arrow keys", async () => {
    const paint = { ...notepad, key: "aumid:paint", name: "Paint" };
    const { core } = fakeCore([notepad, paint]);
    render(<Apps core={core} edge="left" />);
    await settle();
    const start = screen.getByRole("button", { name: "Start" });
    start.focus();
    fireEvent.keyDown(start, { key: "ArrowDown" });
    const search = screen.getByRole("button", { name: "Search" });
    expect(document.activeElement).toBe(search);
    fireEvent.keyDown(search, { key: "ArrowDown" });
    const first = screen.getByRole("button", { name: "Notepad, not running" });
    expect(document.activeElement).toBe(first);
    fireEvent.keyDown(first, { key: "ArrowDown" });
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Paint, not running" }));
    fireEvent.keyDown(screen.getByRole("button", { name: "Paint, not running" }), {
      key: "Home",
    });
    expect(document.activeElement).toBe(start);
  });

  it("opens previews after the pointer rests on a running app, then switches at once", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    try {
      const open = {
        ...notepad,
        windows: [{ id: "1", title: "a", minimized: false }],
      };
      const paint = { ...open, key: "aumid:paint", name: "Paint" };
      const { core } = fakeCore([open, paint, { ...notepad, key: "aumid:idle", name: "Idle" }]);
      render(<Apps core={core} edge="bottom" />);
      await settle();
      const first = screen.getByRole("button", { name: "Notepad, 1 window" });
      fireEvent.pointerEnter(first);
      vi.advanceTimersByTime(PREVIEW_DWELL_MS - 1);
      expect(core.showPreview).not.toHaveBeenCalled();
      vi.advanceTimersByTime(1);
      expect(core.showPreview).toHaveBeenCalledWith(open.key, expect.objectContaining({ x: 0, y: 0 }));
      const second = screen.getByRole("button", { name: "Paint, 1 window" });
      fireEvent.pointerLeave(first, { relatedTarget: second });
      fireEvent.pointerEnter(second, { relatedTarget: first });
      expect(core.showPreview).toHaveBeenLastCalledWith(paint.key, expect.anything());
      // An app with no windows has nothing to preview.
      fireEvent.pointerEnter(screen.getByRole("button", { name: "Idle, not running" }));
      expect(core.hidePreview).toHaveBeenCalled();
    } finally {
      vi.useRealTimers();
    }
  });

  it("a click never opens previews late, and leaves closing them to the core's decision", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    try {
      const open = {
        ...notepad,
        windows: [{ id: "1", title: "a", minimized: false }],
      };
      const { core } = fakeCore([open]);
      render(<Apps core={core} edge="bottom" />);
      await settle();
      const button = screen.getByRole("button", { name: "Notepad, 1 window" });
      fireEvent.pointerEnter(button);
      fireEvent.click(button);
      vi.advanceTimersByTime(PREVIEW_DWELL_MS * 2);
      expect(core.showPreview).not.toHaveBeenCalled();
      // Sent beside the click, a close could arrive after the click's own
      // previews opened and close them (IPC calls keep no order).
      expect(core.hidePreview).not.toHaveBeenCalled();
      expect(core.clickApp).toHaveBeenCalledTimes(1);
    } finally {
      vi.useRealTimers();
    }
  });
});

describe("Apps tooltip", () => {
  const running = {
    ...notepad,
    key: "aumid:telegram",
    name: "Telegram",
    windows: [{ id: "1", title: "a", minimized: false }],
  };

  it("shows a closed app's name after the pointer rests 400 ms, and hides it when the pointer leaves", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    try {
      const { core } = fakeCore([notepad]);
      render(<Apps core={core} edge="bottom" />);
      await settle();
      const button = screen.getByRole("button", { name: "Notepad, not running" });
      fireEvent.pointerEnter(button);
      vi.advanceTimersByTime(TOOLTIP_DWELL_MS - 1);
      expect(core.showTooltip).not.toHaveBeenCalled();
      vi.advanceTimersByTime(1);
      expect(core.showTooltip).toHaveBeenCalledWith(notepad.key, expect.objectContaining({ x: 0, y: 0 }));
      expect(core.hideTooltip).not.toHaveBeenCalled();
      fireEvent.pointerLeave(button);
      expect(core.hideTooltip).toHaveBeenCalledTimes(1);
    } finally {
      vi.useRealTimers();
    }
  });

  it("goes on a press, and never asks for a tooltip the pointer left before", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    try {
      const { core } = fakeCore([notepad]);
      const { container } = render(<Apps core={core} edge="bottom" />);
      await settle();
      const button = screen.getByRole("button", { name: "Notepad, not running" });
      fireEvent.pointerEnter(button);
      vi.advanceTimersByTime(TOOLTIP_DWELL_MS - 1);
      fireEvent.pointerLeave(button);
      vi.advanceTimersByTime(TOOLTIP_DWELL_MS);
      expect(core.showTooltip).not.toHaveBeenCalled();
      // Nothing was asked for, so nothing is sent to hide.
      expect(core.hideTooltip).not.toHaveBeenCalled();
      fireEvent.pointerEnter(button);
      vi.advanceTimersByTime(TOOLTIP_DWELL_MS);
      const list = container.querySelector("ul.apps");
      if (!list) throw new Error("no list");
      fireEvent.pointerDown(list, { pointerId: 1, button: 0, buttons: 1 });
      expect(core.hideTooltip).toHaveBeenCalledTimes(1);
    } finally {
      vi.useRealTimers();
    }
  });

  it("a running app shows previews on hover, not its name; after a click its name and count show", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    try {
      const { core } = fakeCore([running]);
      render(<Apps core={core} edge="bottom" />);
      await settle();
      const button = screen.getByRole("button", { name: "Telegram, 1 window" });
      fireEvent.pointerEnter(button);
      vi.advanceTimersByTime(PREVIEW_DWELL_MS);
      expect(core.showPreview).toHaveBeenCalledTimes(1);
      expect(core.showTooltip).not.toHaveBeenCalled();
      fireEvent.click(button);
      vi.advanceTimersByTime(TOOLTIP_DWELL_MS);
      expect(core.showTooltip).toHaveBeenCalledWith(running.key, expect.anything());
      expect(core.showPreview).toHaveBeenCalledTimes(1);
    } finally {
      vi.useRealTimers();
    }
  });

  it("shows Start's tooltip after a rest on the Start button", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    try {
      const { core } = fakeCore([notepad]);
      render(<Apps core={core} edge="bottom" />);
      await settle();
      const start = screen.getByRole("button", { name: "Start" });
      fireEvent.pointerEnter(start);
      vi.advanceTimersByTime(TOOLTIP_DWELL_MS - 1);
      expect(core.showTooltip).not.toHaveBeenCalled();
      vi.advanceTimersByTime(1);
      expect(core.showTooltip).toHaveBeenCalledWith(START_TOOLTIP_KEY, expect.anything());
      fireEvent.pointerLeave(start);
      expect(core.hideTooltip).toHaveBeenCalledTimes(1);
    } finally {
      vi.useRealTimers();
    }
  });

  it("arriving on an app sets one timer and sends nothing about the tooltip", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    try {
      const { core } = fakeCore([notepad, running]);
      render(<Apps core={core} edge="bottom" />);
      await settle();
      const setTimeout = vi.spyOn(window, "setTimeout");
      fireEvent.pointerEnter(screen.getByRole("button", { name: "Notepad, not running" }));
      fireEvent.pointerEnter(screen.getByRole("button", { name: "Telegram, 1 window" }));
      // One rest timer each, nothing else; and no tooltip message on the way.
      expect(setTimeout).toHaveBeenCalledTimes(2);
      expect(core.showTooltip).not.toHaveBeenCalled();
      expect(core.hideTooltip).not.toHaveBeenCalled();
      setTimeout.mockRestore();
    } finally {
      vi.useRealTimers();
    }
  });

  it("a menu or a drag takes the tooltip away", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    try {
      const { core } = fakeCore([notepad]);
      render(<Apps core={core} edge="bottom" />);
      await settle();
      const button = screen.getByRole("button", { name: "Notepad, not running" });
      fireEvent.pointerEnter(button);
      vi.advanceTimersByTime(TOOLTIP_DWELL_MS);
      fireEvent.contextMenu(button);
      expect(core.hideTooltip).toHaveBeenCalledTimes(1);
      expect(core.openAppMenu).toHaveBeenCalled();
    } finally {
      vi.useRealTimers();
    }
  });
});

describe("Apps drag to reorder", () => {
  const apps = ["A", "B", "C"].map((name) => ({ ...notepad, key: name.toLowerCase(), name }));
  const order = () => screen.getAllByRole("button", { name: /not running/ }).map((button) => button.textContent);

  /** Lays the slots out 50 px apart on a 200 px glass (jsdom has no layout). */
  function layOut(container: HTMLElement) {
    container.getBoundingClientRect = () => new DOMRect(0, 0, 200, 60);
    for (const slot of container.querySelectorAll<HTMLElement>("li[data-slot]")) {
      // Search sits between Start and the apps; laid out with no width
      // here, so the apps keep their places in these tests.
      const search = slot.dataset.slot === "search";
      const at = search ? 1 : ["start", "a", "b", "c"].indexOf(slot.dataset.slot ?? "");
      Object.defineProperty(slot, "offsetLeft", { value: at * 50, configurable: true });
      Object.defineProperty(slot, "offsetWidth", { value: search ? 0 : 50, configurable: true });
    }
  }

  async function renderApps() {
    const fake = fakeCore(apps);
    const view = render(<Apps core={fake.core} edge="bottom" />);
    await settle();
    layOut(view.container);
    return fake;
  }

  const button = (name: string) => screen.getByRole("button", { name: `${name}, not running` });
  const pointer = (x: number, y = 30, buttons = 1) => ({ pointerId: 1, button: 0, buttons, clientX: x, clientY: y });

  beforeEach(() => {
    Element.prototype.setPointerCapture = vi.fn();
    Element.prototype.releasePointerCapture = vi.fn();
    Element.prototype.hasPointerCapture = vi.fn(() => true);
  });

  it("keeps a press that wobbles less than the system threshold a click", async () => {
    const { core } = await renderApps();
    fireEvent.pointerDown(button("A"), pointer(75));
    fireEvent.pointerMove(button("A"), pointer(78, 32));
    fireEvent.pointerUp(button("A"), pointer(78, 32, 0));
    fireEvent.click(button("A"));
    expect(core.dragStarted).not.toHaveBeenCalled();
    expect(core.dragApp).not.toHaveBeenCalled();
    expect(core.clickApp).toHaveBeenCalledTimes(1);
  });

  it("moves an app dropped on the dock, past the last app included, and is not also a click", async () => {
    const { core } = await renderApps();
    fireEvent.pointerDown(button("A"), pointer(75));
    fireEvent.pointerMove(button("A"), pointer(85));
    expect(core.dragStarted).toHaveBeenCalledTimes(1);
    fireEvent.pointerMove(button("A"), pointer(190));
    fireEvent.pointerUp(button("A"), pointer(190, 30, 0));
    fireEvent.click(button("A"), { detail: 1 });
    expect(core.clickApp).not.toHaveBeenCalled();
    expect(core.dragApp).toHaveBeenCalledWith("a", { kind: "dropped", to: 2 });
    expect(order()).toEqual(["B", "C", "A"]);
  });

  // The mouse sends no click after a drag onto another place (KD-624).
  it("opens an app with the first Enter after a drag", async () => {
    const { core } = await renderApps();
    fireEvent.pointerDown(button("A"), pointer(75));
    fireEvent.pointerMove(button("A"), pointer(190));
    fireEvent.pointerUp(button("A"), pointer(190, 30, 0));
    fireEvent.click(button("B"), { detail: 0 });
    expect(core.clickApp).toHaveBeenCalledTimes(1);
  });

  it("drops where the pointer is let go, even if the moves before it were never handled", async () => {
    const { core } = await renderApps();
    fireEvent.pointerDown(button("A"), pointer(75));
    fireEvent.pointerMove(button("A"), pointer(85));
    // The release comes far past the last move seen.
    fireEvent.pointerUp(button("A"), pointer(190, 30, 0));
    expect(core.dragApp).toHaveBeenCalledWith("a", { kind: "dropped", to: 2 });
    expect(order()).toEqual(["B", "C", "A"]);
  });

  it("changes nothing when dropped off the dock or cancelled with Esc", async () => {
    const { core, emitEscape } = await renderApps();
    fireEvent.pointerDown(button("A"), pointer(75));
    fireEvent.pointerMove(button("A"), pointer(140));
    fireEvent.pointerUp(button("A"), pointer(140, -40, 0));
    expect(core.dragApp).toHaveBeenLastCalledWith("a", { kind: "outside" });
    expect(order()).toEqual(["A", "B", "C"]);

    fireEvent.pointerDown(button("B"), pointer(125));
    fireEvent.pointerMove(button("B"), pointer(60));
    act(() => {
      emitEscape();
    });
    // The release after Esc is not a drop.
    fireEvent.pointerUp(button("B"), pointer(60, 30, 0));
    expect(core.dragApp).toHaveBeenLastCalledWith("b", { kind: "escape" });
    expect(core.dragApp).toHaveBeenCalledTimes(2);
    expect(order()).toEqual(["A", "B", "C"]);
  });

  it("off the dock: hides the app's slot, keeps its place open and has the core show it by the pointer", async () => {
    vi.useFakeTimers({ toFake: ["requestAnimationFrame", "cancelAnimationFrame"] });
    try {
      const { core } = await renderApps();
      const slot = () => document.querySelector<HTMLElement>('li[data-slot="a"]');
      fireEvent.pointerDown(button("A"), pointer(75));
      fireEvent.pointerMove(button("A"), pointer(140));
      act(() => {
        vi.advanceTimersToNextFrame();
      });
      expect(slot()?.dataset.dragging).toBe("");
      expect(slot()?.dataset.away).toBeUndefined();
      // Up off the dock: the core is told once a frame, with the app.
      fireEvent.pointerMove(button("A"), pointer(140, -40));
      fireEvent.pointerMove(button("A"), pointer(150, -60));
      expect(core.dragOutside).not.toHaveBeenCalled();
      act(() => {
        vi.advanceTimersToNextFrame();
      });
      expect(core.dragOutside).toHaveBeenCalledTimes(1);
      expect(core.dragOutside).toHaveBeenLastCalledWith("a");
      expect(slot()?.dataset.away).toBe("");
      // Its old place stays open: B, which had slid into it, slides back
      // (and magnify settles: the pointer is off the dock).
      act(() => {
        vi.advanceTimersByTime(SLIDE_MS + 1000);
      });
      expect(document.querySelector<HTMLElement>('li[data-slot="b"]')?.style.transform).toBe("");
      // Back on the dock: the core takes it away at once.
      fireEvent.pointerMove(button("A"), pointer(140, 30));
      expect(core.dragOutside).toHaveBeenLastCalledWith(null);
      act(() => {
        vi.advanceTimersToNextFrame();
      });
      expect(slot()?.dataset.away).toBeUndefined();
      // Let go off the dock: nothing moves.
      fireEvent.pointerMove(button("A"), pointer(140, -40));
      fireEvent.pointerUp(button("A"), pointer(140, -40, 0));
      expect(core.dragApp).toHaveBeenLastCalledWith("a", { kind: "outside" });
      expect(order()).toEqual(["A", "B", "C"]);
    } finally {
      vi.useRealTimers();
    }
  });

  it("tells where the magnified icons reach while they grow, and nothing once they are back", async () => {
    vi.useFakeTimers({ toFake: ["requestAnimationFrame", "cancelAnimationFrame"] });
    try {
      const fake = fakeCore(apps);
      const onRaised = vi.fn<(boxes: readonly Box[]) => void>();
      const view = render(<Apps core={fake.core} edge="bottom" onRaised={onRaised} />);
      await settle();
      layOut(view.container);
      for (const slot of view.container.querySelectorAll<HTMLElement>("li[data-slot]")) {
        Object.defineProperty(slot, "offsetTop", { value: 5, configurable: true });
        Object.defineProperty(slot, "offsetHeight", { value: 50, configurable: true });
      }
      const list = screen.getByRole("list", { name: "Apps" });
      fireEvent.pointerMove(list, { clientX: 75, clientY: 30 });
      act(() => {
        vi.advanceTimersToNextFrame();
      });
      // On A (50..100): its box is already at its full target, growing up
      // from the slot's bottom, ahead of the spring that draws it.
      const first = onRaised.mock.lastCall?.[0] ?? [];
      const onA = first.find((box) => box.left < 75 && box.right > 75);
      expect(onA?.bottom).toBe(55);
      expect(onA && onA.bottom - onA.top).toBeGreaterThan(50 * 1.3);
      act(() => {
        vi.advanceTimersByTime(2000);
      });
      fireEvent.pointerLeave(list);
      act(() => {
        vi.advanceTimersByTime(2000);
      });
      expect(onRaised).toHaveBeenLastCalledWith([]);
    } finally {
      vi.useRealTimers();
    }
  });

  // KD-519: the pointer jumped into the gap beside an icon while the one
  // before was magnified, the icons slid back and the next one lay under a
  // still pointer. The browser says nothing of that, and no name came.
  it("shows the name of an icon that slid under a pointer standing still", async () => {
    vi.useFakeTimers({ toFake: ["requestAnimationFrame", "cancelAnimationFrame", "setTimeout", "clearTimeout"] });
    const at = vi.fn((): Element | null => null);
    // jsdom has no elementFromPoint.
    Object.defineProperty(document, "elementFromPoint", { value: at, configurable: true });
    const rest = () => {
      act(() => {
        vi.advanceTimersByTime(2000);
      });
    };
    try {
      const { core } = await renderApps();
      const list = screen.getByRole("list", { name: "Apps" });
      const names = () => vi.mocked(core.showTooltip).mock.calls.map(([key]) => key);
      fireEvent.pointerEnter(button("A"), pointer(75, 30, 0));
      at.mockReturnValue(button("A"));
      fireEvent.pointerMove(list, pointer(75, 30, 0));
      rest();
      // Told by the browser and found at rest: once.
      expect(names()).toEqual(["a"]);
      // Into the gap: the browser says that it left A, and no more.
      fireEvent.pointerLeave(button("A"), pointer(101, 30, 0));
      at.mockReturnValue(button("B"));
      fireEvent.pointerMove(list, pointer(101, 30, 0));
      rest();
      expect(names()).toEqual(["a", "b"]);
      // Its next move is told as an arrival on B: the name stays as it is.
      const gone = vi.mocked(core.hideTooltip).mock.calls.length;
      fireEvent.pointerEnter(button("B"), pointer(102, 30, 0));
      fireEvent.pointerMove(list, pointer(102, 30, 0));
      rest();
      expect(names()).toEqual(["a", "b"]);
      expect(core.hideTooltip).toHaveBeenCalledTimes(gone);
    } finally {
      Reflect.deleteProperty(document, "elementFromPoint");
      vi.useRealTimers();
    }
  });

  // KD Tester on cb082a68: what a menu or Start had just put away came back
  // over them once the icons rested.
  it.each([
    ["a right-click on an app", "A", "A", (target: HTMLElement) => fireEvent.contextMenu(target)],
    ["a right-click, and the next one slides there", "A", "B", (target: HTMLElement) => fireEvent.contextMenu(target)],
    ["a click on Start", "Start", "Start", (target: HTMLElement) => fireEvent.click(target)],
    ["a click on Start, and the next one slides there", "Start", "A", (target: HTMLElement) => fireEvent.click(target)],
    ["a press on an app", "A", "B", (target: HTMLElement) => fireEvent.pointerDown(target, pointer(75, 30))],
  ])("shows no name after %s while the icons still move", async (_, on, then, press) => {
    vi.useFakeTimers({ toFake: ["requestAnimationFrame", "cancelAnimationFrame", "setTimeout", "clearTimeout"] });
    const at = vi.fn((): Element | null => null);
    Object.defineProperty(document, "elementFromPoint", { value: at, configurable: true });
    const wait = (ms: number) => {
      act(() => {
        vi.advanceTimersByTime(ms);
      });
    };
    try {
      const { core } = await renderApps();
      const list = screen.getByRole("list", { name: "Apps" });
      const slot = (name: string) => (name === "Start" ? screen.getByRole("button", { name }) : button(name));
      fireEvent.pointerEnter(slot(on), pointer(75, 30, 0));
      fireEvent.pointerMove(list, pointer(75, 30, 0));
      wait(50);
      press(slot(on));
      at.mockReturnValue(slot(then));
      wait(2000);
      expect(core.showTooltip).not.toHaveBeenCalled();
      expect(core.showPreview).not.toHaveBeenCalled();
      // The pointer goes and comes back: as ever.
      fireEvent.pointerLeave(slot(on), pointer(75, 90, 0));
      fireEvent.pointerEnter(button("B"), pointer(125, 30, 0));
      wait(2000);
      expect(vi.mocked(core.showTooltip).mock.calls.map(([key]) => key)).toEqual(["b"]);
    } finally {
      Reflect.deleteProperty(document, "elementFromPoint");
      vi.useRealTimers();
    }
  });

  it("starts the drag when a press leaves the apps in one jump, before any move inside them", async () => {
    vi.useFakeTimers({ toFake: ["requestAnimationFrame", "cancelAnimationFrame"] });
    try {
      const { core } = await renderApps();
      const list = screen.getByRole("list", { name: "Apps" });
      fireEvent.pointerDown(button("A"), pointer(75));
      fireEvent.pointerLeave(list, pointer(75, -15));
      expect(core.dragStarted).toHaveBeenCalledTimes(1);
      act(() => {
        vi.advanceTimersToNextFrame();
      });
      expect(core.dragOutside).toHaveBeenLastCalledWith("a");
      fireEvent.pointerUp(list, pointer(75, -35, 0));
      expect(core.dragApp).toHaveBeenLastCalledWith("a", { kind: "outside" });
      expect(order()).toEqual(["A", "B", "C"]);

      // Leaving with no button down, or after a release, is no drag.
      fireEvent.pointerDown(button("B"), pointer(125));
      fireEvent.pointerUp(button("B"), pointer(125, 30, 0));
      fireEvent.pointerLeave(list, pointer(125, -15));
      fireEvent.pointerDown(button("C"), pointer(175));
      fireEvent.pointerLeave(list, pointer(175, -15, 0));
      expect(core.dragStarted).toHaveBeenCalledTimes(1);
    } finally {
      vi.useRealTimers();
    }
  });

  it("moves the focused app with Alt+Shift+arrows, keeps its focus and says where it went", async () => {
    const { core } = await renderApps();
    button("B").focus();
    fireEvent.keyDown(button("B"), { key: "ArrowRight", altKey: true, shiftKey: true });
    expect(order()).toEqual(["A", "C", "B"]);
    expect(document.activeElement).toBe(button("B"));
    expect(screen.getByRole("status").textContent).toBe("B, moved to position 3 of 3");
    expect(core.dragApp).toHaveBeenCalledWith("b", { kind: "keyboard", to: 2 });
    // Without both modifiers, arrows keep moving the focus only.
    fireEvent.keyDown(button("B"), { key: "ArrowLeft", shiftKey: true });
    expect(order()).toEqual(["A", "C", "B"]);
  });
});

describe("more apps than the dock has room for (KD-072)", () => {
  const open = [{ id: "1", title: "a", minimized: false }];
  const many = Array.from({ length: 16 }, (_, at) => ({ ...notepad, key: `app${String(at)}`, name: `App ${String(at)}` }));

  /** jsdom lays nothing out: slots of 44 px on a glass `long` px long. */
  function glassOf(long: number) {
    for (const side of ["clientWidth", "clientHeight"] as const) {
      vi.spyOn(HTMLElement.prototype, side, "get").mockReturnValue(long);
    }
    for (const side of ["offsetWidth", "offsetHeight"] as const) {
      vi.spyOn(HTMLElement.prototype, side, "get").mockReturnValue(44);
    }
  }

  afterEach(() => {
    vi.restoreAllMocks();
  });

  const slots = () => [...document.querySelectorAll<HTMLElement>("li[data-slot]")].map((slot) => slot.dataset.slot);

  it.each(["bottom", "top", "left", "right"] as const)("puts the last ones behind a button, on the %s edge", async (edge) => {
    glassOf(400);
    const { core } = fakeCore(many);
    render(<Apps core={core} edge={edge} />);
    await settle();
    const shown = slots();
    expect(shown.slice(0, 3)).toEqual(["start", "search", "app0"]);
    expect(shown.at(-1)).toBe("more");
    const apps = shown.length - 3;
    // An S dock's slot at least (KD-336), and nothing past the room there is.
    const scale = Number(screen.getByRole("list").style.getPropertyValue("--app-fit"));
    expect(scale * 44).toBeGreaterThanOrEqual(34);
    expect(scale * 44 * shown.length).toBeLessThanOrEqual(400.001);
    const button = screen.getByRole("button", { name: `More apps, ${String(16 - apps)}` });
    fireEvent.click(button, { detail: 1 });
    expect(core.openMoreApps).toHaveBeenCalledTimes(1);
    const [keys, , keyboard] = core.openMoreApps.mock.calls[0] ?? [];
    expect(keys).toEqual(many.slice(apps).map((app) => app.key));
    expect(keyboard).toBe(false);
  });

  it.each(["bottom", "left"] as const)("counts a slot's part of a pixel, or 60 apps end past the glass, on the %s edge", async (edge) => {
    glassOf(1450);
    // offsetWidth says 34 for the slot of a small dock.
    for (const side of ["offsetWidth", "offsetHeight"] as const) vi.spyOn(HTMLElement.prototype, side, "get").mockReturnValue(34);
    const sheet = document.head.appendChild(document.createElement("style"));
    sheet.textContent = "li[data-slot] { width: 34.45px; height: 34.45px }";
    const { core } = fakeCore(Array.from({ length: 60 }, (_, at) => ({ ...notepad, key: `app${String(at)}`, name: `App ${String(at)}` })));
    render(<Apps core={core} edge={edge} />);
    await settle();
    sheet.remove();
    const scale = Number(screen.getByRole("list").style.getPropertyValue("--app-fit"));
    expect(slots().length).toBeGreaterThan(50);
    expect(scale * 34.45 * slots().length).toBeLessThanOrEqual(1450.001);
  });

  it.each(["bottom", "left"] as const)("leaves the pinned widgets their room, on the %s edge (KD-114)", async (edge) => {
    glassOf(800);
    // A tile is 100 px long, the widgets as long as those still there.
    const tiles = (box: Element) => box.querySelectorAll(".dock-w:not([data-dropped])").length;
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
      const long = this.classList.contains("dock-widgets") ? 100 * tiles(this) : 0;
      return new DOMRect(0, 0, long, long);
    });
    const { core } = fakeCore(many.slice(0, 13));
    const { container } = render(
      <div>
        <Apps core={core} edge={edge} />
        <div className="dock-widgets">
          <div className="dock-w" />
          <div className="dock-w" />
        </div>
      </div>,
    );
    await settle();
    // 15 slots of 44 px and one of the two widgets.
    const widgets = container.querySelector(".dock-widgets");
    expect(widgets && tiles(widgets)).toBe(1);
    expect(slots()).toHaveLength(15);
  });

  it.each(["bottom", "left"] as const)("shows the +3 tile where the last widget stood, and keeps its room, on the %s edge", async (edge) => {
    glassOf(800);
    const onWidgetsBehind = vi.fn();
    // A tile is 100 px long, and so is the +3 tile.
    const tiles = (box: Element) => box.querySelectorAll(".dock-w:not([data-dropped], [hidden])");
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
      const long = this.classList.contains("dock-widgets") ? 100 * tiles(this).length : 0;
      return new DOMRect(0, 0, long, long);
    });
    const dock = (apps: number) => (
      <div>
        <Apps core={fakeCore(many.slice(0, apps)).core} edge={edge} onWidgetsBehind={onWidgetsBehind} />
        <div className="dock-widgets">
          {[7, 8, 9].map((id) => (
            <div key={id} className="dock-w" data-widget-id={id} />
          ))}
          <button type="button" className="dock-w dock-more" hidden />
        </div>
      </div>
    );
    const { container, unmount } = render(dock(8));
    await settle();
    // 10 slots of 44 px leave room for the three.
    expect(tiles(container)).toHaveLength(3);
    expect(container.querySelector<HTMLElement>(".dock-more")?.hidden).toBe(true);
    expect(onWidgetsBehind).not.toHaveBeenCalled();
    unmount();
    // 13 leave room for two: one widget, and the tile for the other two.
    const tight = render(dock(11));
    await settle();
    expect([...tiles(tight.container)].map((tile) => (tile as HTMLElement).dataset.widgetId)).toEqual(["7", undefined]);
    expect(onWidgetsBehind).toHaveBeenLastCalledWith([8, 9]);
  });

  it("has no button while all of them fit", async () => {
    glassOf(1600);
    const { core } = fakeCore(many);
    render(<Apps core={core} edge="bottom" />);
    await settle();
    expect(slots()).toHaveLength(18);
    expect(screen.queryByRole("button", { name: /^More apps/ })).toBeNull();
  });

  it("tells the core which apps it holds, whenever that changes (KD-085)", async () => {
    glassOf(400);
    const { core, emitApps } = fakeCore(many);
    render(<Apps core={core} edge="bottom" />);
    await settle();
    const apps = slots().length - 3;
    const keys = (from: DockAppInfo[]) => from.map((app) => app.key);
    expect(core.reportBehind).toHaveBeenLastCalledWith(keys(many.slice(apps)), []);
    const calls = core.reportBehind.mock.calls.length;
    // An app in the dock closed: the first one behind the button comes back.
    const left = many.slice(1);
    act(() => {
      emitApps(left);
    });
    expect(core.reportBehind).toHaveBeenLastCalledWith(keys(left.slice(apps)), []);
    // The same apps again: nothing to tell.
    act(() => {
      emitApps(left.map((app) => ({ ...app, active: app.key === "app3" })));
    });
    expect(core.reportBehind).toHaveBeenCalledTimes(calls + 1);
  });

  it("makes room for a new app at once, before its icon shows (KD-087)", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    try {
      // Room for 18 slots at full size and no more.
      glassOf(18 * 44);
      const { core, emitApps } = fakeCore(many);
      render(<Apps core={core} edge="bottom" />);
      await settle();
      const scale = () => Number(screen.getByRole("list").style.getPropertyValue("--app-fit"));
      expect(scale()).toBe(1);
      act(() => {
        emitApps([...many, { ...notepad, key: "new", name: "New" }]);
      });
      const slot = document.querySelector<HTMLElement>('li[data-slot="new"]');
      expect(slot?.dataset.entering).toBe("true");
      expect(scale() * 19).toBeLessThanOrEqual(18.001);
    } finally {
      vi.useRealTimers();
    }
  });

  it.each([
    ["bottom", 1216],
    ["left", 656],
  ] as const)("puts tray icons without room behind the arrow, last first, on the %s edge (KD-084)", async (edge, long) => {
    glassOf(long);
    const side = edge === "left";
    const { core } = fakeCore(many);
    const Glass = ({ icons }: { icons: number[] }) => (
      <nav>
        <Apps core={core} edge={edge} />
        <div className="tray">
          <div className="mirrors">
            <button className="overflow" />
            {icons.map((id) => (
              <button key={id} data-icon-id={id} />
            ))}
          </div>
        </div>
      </nav>
    );
    // The arrow and the icons 48 px apart, then 208 px of tiles.
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
      const seen = [...document.querySelectorAll(".overflow, [data-icon-id]:not([data-dropped])")];
      const at = seen.indexOf(this) * 48;
      const size = this.classList.contains("tray") ? seen.length * 48 + 208 : 40;
      return side ? new DOMRect(0, at, 40, size) : new DOMRect(at, 0, size, 40);
    });
    const ids = Array.from({ length: 24 }, (_, at) => at + 1);
    const { rerender } = render(<Glass icons={ids} />);
    await settle();
    const shown = () =>
      [...document.querySelectorAll<HTMLElement>("[data-icon-id]:not([data-dropped])")].map((icon) => Number(icon.dataset.iconId));
    expect(shown()).toEqual(ids.slice(0, shown().length));
    expect(shown().length).toBeGreaterThanOrEqual(4);
    expect(shown().length).toBeLessThan(24);
    const scale = Number(screen.getByRole("list").style.getPropertyValue("--app-fit"));
    expect(slots().length * 44 * scale + (shown().length + 1) * 48 + 208).toBeLessThanOrEqual(long + 0.001);
    expect(core.reportBehind.mock.lastCall?.[1]).toEqual(ids.slice(shown().length));
    // One that is behind the arrow goes: Hidden icons has to know.
    rerender(<Glass icons={ids.slice(0, -1)} />);
    await settle();
    expect(core.reportBehind.mock.lastCall?.[1]).toEqual(ids.slice(shown().length, -1));
  });

  // KD-098: the dots of a sensor in use, the input language and the bell are
  // whole tiles of the tray that aren't the user's to order.
  it.each([
    ["bottom", 900, false],
    ["left", 656, false],
    ["left", 508, true],
  ] as const)("keeps the clock on the %s edge (%i px) when a video call's dots come", async (edge, long, shrinks) => {
    let changed: () => void = () => undefined;
    vi.stubGlobal(
      "ResizeObserver",
      class {
        constructor(told: () => void) {
          changed = told;
        }
        observe = vi.fn();
        unobserve = vi.fn();
        disconnect = vi.fn();
      },
    );
    glassOf(long);
    const side = edge === "left";
    const { core } = fakeCore(many);
    const Glass = ({ call }: { call: boolean }) => (
      <nav>
        <Apps core={core} edge={edge} />
        <div className="tray">
          {call ? <button className="tile tile-privacy" /> : null}
          <button className="tile tile-language" />
          <button className="tile tile-clock" />
          <button className="tile tile-bell" />
        </div>
      </nav>
    );
    // The dots 150 px long, the rest of the tray 340.
    const whole = () => (document.querySelector(".tile-privacy") ? 490 : 340);
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
      const size = this.classList.contains("tray") ? whole() : this.classList.contains("tile-privacy") ? 142 : 40;
      return side ? new DOMRect(0, 0, 40, size) : new DOMRect(0, 0, size, 40);
    });
    const taken = () => {
      const scale = Number(screen.getByRole("list").style.getPropertyValue("--app-fit"));
      const own = document.querySelector<HTMLElement>(".tray")?.style.getPropertyValue("--tray-fit");
      const tray = own ? Number(own) : 1;
      return { all: slots().length * 44 * scale + whole() * tray, tray };
    };
    const { rerender } = render(<Glass call={false} />);
    await settle();
    const before = slots().length;
    expect(taken()).toMatchObject({ tray: 1 });
    rerender(<Glass call />);
    act(() => {
      changed();
    });
    expect(taken().all).toBeLessThanOrEqual(long + 0.001);
    expect(taken().tray < 1).toBe(shrinks);
    expect(slots().length).toBeLessThan(before);
    // The call ends: the apps are back, and the tray is its own size.
    rerender(<Glass call={false} />);
    act(() => {
      changed();
    });
    expect(slots()).toHaveLength(before);
    expect(taken().tray).toBe(1);
    vi.unstubAllGlobals();
  });

  // KD-149: the observer is heard between a frame's layout and its paint, so
  // what it changes has to be there when it returns, and not a frame later.
  it.each(["left", "bottom"] as const)("has the apps there is room for in the frame a video call's dots come and go in, on the %s edge", async (edge) => {
    let changed: () => void = () => undefined;
    vi.stubGlobal(
      "ResizeObserver",
      class {
        constructor(told: () => void) {
          changed = told;
        }
        observe = vi.fn();
        unobserve = vi.fn();
        disconnect = vi.fn();
      },
    );
    glassOf(656);
    const { core } = fakeCore(many);
    let tray = 200;
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
      const size = this.classList.contains("tray") ? tray : 40;
      return edge === "left" ? new DOMRect(0, 0, 40, size) : new DOMRect(0, 0, size, 40);
    });
    render(
      <nav>
        <Apps core={core} edge={edge} />
        <div className="tray">
          <button className="tile tile-clock" />
        </div>
      </nav>,
    );
    await settle();
    const long = () => slots().length * 44 * Number(screen.getByRole("list").style.getPropertyValue("--app-fit")) + tray;
    const before = slots().length;
    tray += 46;
    changed();
    expect(slots().length).toBeLessThan(before);
    expect(long()).toBeLessThanOrEqual(656.001);
    tray -= 46;
    changed();
    expect(slots().length).toBe(before);
    expect(long()).toBeLessThanOrEqual(656.001);
    vi.unstubAllGlobals();
  });

  // KD-149: added while a frame's sizes are being told, it is only told of
  // in the next one. Here no size is told at all.
  it("makes room for a pinned widget as soon as it is there", async () => {
    glassOf(1200);
    const { core } = fakeCore(many);
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
      const size = this.classList.contains("dock-widgets") ? this.querySelectorAll(".dock-w:not([data-dropped])").length * 200 : 40;
      return new DOMRect(0, 0, size, 40);
    });
    const Glass = ({ widgets }: { widgets: number[] }) => (
      <nav>
        <Apps core={core} edge="bottom" />
        <div className="dock-widgets">
          {widgets.map((id) => (
            <button key={id} className="dock-w" data-widget-id={id} />
          ))}
        </div>
      </nav>
    );
    const { rerender } = render(<Glass widgets={[1]} />);
    await settle();
    const behind = () => [...document.querySelectorAll<HTMLElement>(".dock-w[data-dropped]")].map((tile) => tile.dataset.widgetId);
    expect(behind()).toEqual([]);
    rerender(<Glass widgets={[1, 2, 3]} />);
    await settle();
    expect(behind()).toEqual(["3"]);
  });

  it("shows what the apps behind it want", async () => {
    glassOf(400);
    const { core, emitApps } = fakeCore(many);
    render(<Apps core={core} edge="left" />);
    await settle();
    const more = () => screen.getByRole("button", { name: /^More apps/ });
    expect(more().dataset.running).toBeUndefined();
    act(() => {
      emitApps(many.map((app, at) => (at === 15 ? { ...app, windows: open, attention: true } : app)));
    });
    expect(more().dataset.running).toBe("true");
    expect(more().dataset.attention).toBe("true");
    expect(more().dataset.active).toBeUndefined();
    expect(moreLabel([{ ...notepad, active: true }, { ...notepad, attention: true }])).toBe(
      "More apps, 2, one is in front, one wants attention",
    );
  });

  it("isn't an app: it can't be dragged, and an app can't be moved behind it", async () => {
    glassOf(400);
    const { core } = fakeCore(many);
    render(<Apps core={core} edge="bottom" />);
    await settle();
    const apps = slots().length - 3;
    const more = screen.getByRole("button", { name: /^More apps/ });
    fireEvent.pointerDown(more, { button: 0, buttons: 1, pointerId: 1, clientX: 0, clientY: 0 });
    fireEvent.pointerMove(more, { buttons: 1, pointerId: 1, clientX: 60, clientY: 0 });
    expect(core.dragStarted).not.toHaveBeenCalled();
    const last = screen.getByRole("button", { name: `App ${String(apps - 1)}, not running` });
    last.focus();
    fireEvent.keyDown(last, { key: "ArrowRight", altKey: true, shiftKey: true });
    expect(core.dragApp).toHaveBeenLastCalledWith(`app${String(apps - 1)}`, { kind: "keyboard", to: apps - 1 });
    expect(document.activeElement).toBe(last);
  });

  it("is reached by the arrow keys, and holds the menu of an app behind it", async () => {
    glassOf(400);
    const { core, emitKeys } = fakeCore(many);
    render(<Apps core={core} edge="bottom" />);
    await settle();
    const more = screen.getByRole("button", { name: /^More apps/ });
    screen.getByRole("button", { name: "Start" }).focus();
    fireEvent.keyDown(document.activeElement ?? document.body, { key: "End" });
    expect(document.activeElement).toBe(more);
    fireEvent.click(more, { detail: 0 });
    expect(core.openMoreApps.mock.calls[0]?.[2]).toBe(true);
    act(() => {
      emitKeys({ appMenu: "app15" });
    });
    expect(core.openAppMenu.mock.calls[0]?.[0]).toBe("app15");
  });

  it("says its name after a rest", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    try {
      glassOf(400);
      const { core } = fakeCore(many);
      render(<Apps core={core} edge="bottom" />);
      await settle();
      fireEvent.pointerEnter(screen.getByRole("button", { name: /^More apps/ }));
      act(() => {
        vi.advanceTimersByTime(TOOLTIP_DWELL_MS);
      });
      expect(core.showTooltip.mock.calls.map(([key]) => key)).toEqual([MORE_TOOLTIP_KEY]);
    } finally {
      vi.useRealTimers();
    }
  });
});
