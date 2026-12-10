import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { AppClick, AppIcon, PxRect, DockAppInfo, DockCore, DockPlacement } from "../ipc/core";
import { Apps, ENTER_WAIT_MS, appLabel } from "./Apps";
import { PREVIEW_DWELL_MS } from "./usePreviewTrigger";
import { readFileSync } from "node:fs";

const notepad: DockAppInfo = {
  key: "path:c:\\windows\\notepad.exe",
  name: "Notepad",
  pinned: true,
  active: false,
  attention: false,
  starting: false,
  windows: [],
};

function fakeCore(initial: DockAppInfo[], icons: AppIcon[] = []) {
  let appsListener: ((apps: DockAppInfo[]) => void) | undefined;
  let iconsListener: ((icons: AppIcon[]) => void) | undefined;
  let focusListener: (() => void) | undefined;
  const placement: DockPlacement = {
    edge: "bottom",
    size: "m",
    reserve: true,
    glassPx: 62,
    gapPx: 8,
    grownPx: 0,
    movePx: 0,
  };
  const core = {
    getPlacement: vi.fn(() => Promise.resolve(placement)),
    onPlacement: vi.fn(() => Promise.resolve(() => undefined)),
    ready: vi.fn(() => Promise.resolve()),
    settled: vi.fn(() => Promise.resolve()),
    openMenu: vi.fn(() => Promise.resolve()),
    setActive: vi.fn(() => Promise.resolve()),
    reportHoverFrame: vi.fn(() => Promise.resolve()),
    onPulse: vi.fn(() => Promise.resolve(() => undefined)),
    onFocusApps: vi.fn((next: () => void) => {
      focusListener = next;
      return Promise.resolve(() => {
        focusListener = undefined;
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
    dockPressed: vi.fn(() => Promise.resolve()),
    returnKeyboard: vi.fn(() => Promise.resolve()),
    clickApp: vi.fn<(key: string, click: AppClick) => Promise<void>>(() => Promise.resolve()),
    openAppMenu: vi.fn<(key: string, anchor: PxRect, keyboard: boolean, windowMenu: boolean) => Promise<void>>(
      () => Promise.resolve(),
    ),
    openStart: vi.fn(() => Promise.resolve()),
    showPreview: vi.fn<(key: string, anchor: PxRect) => Promise<void>>(() => Promise.resolve()),
    hidePreview: vi.fn(() => Promise.resolve()),
  } satisfies DockCore;
  return {
    core,
    emitApps: (apps: DockAppInfo[]) => appsListener?.(apps),
    emitIcons: (added: AppIcon[]) => iconsListener?.(added),
    emitFocus: () => focusListener?.(),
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

  it("starts with a Start button that opens the Start menu", async () => {
    const { core } = fakeCore([notepad]);
    render(<Apps core={core} edge="bottom" />);
    await settle();
    const buttons = screen.getAllByRole("button");
    expect(buttons.map((button) => button.getAttribute("aria-label"))).toEqual([
      "Start",
      "Notepad, not running",
    ]);
    fireEvent.click(screen.getByRole("button", { name: "Start" }));
    expect(core.openStart).toHaveBeenCalledTimes(1);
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

  it("moves focus along the dock with the arrow keys", async () => {
    const paint = { ...notepad, key: "aumid:paint", name: "Paint" };
    const { core } = fakeCore([notepad, paint]);
    render(<Apps core={core} edge="left" />);
    await settle();
    const start = screen.getByRole("button", { name: "Start" });
    start.focus();
    fireEvent.keyDown(start, { key: "ArrowDown" });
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
