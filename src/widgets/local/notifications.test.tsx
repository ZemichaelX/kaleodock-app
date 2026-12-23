import { act, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { CalendarView } from "../../ipc/bindings";
import type { WidgetView } from "../../notifications/types";
import type { LocalCore } from "./core";
import { LocalFace } from "./registry";
import { LocalTile } from "./tiles";

const calendar = { locale: "en-GB", hour12: false, firstDay: 0, firstWeek: 2 } as CalendarView;

const waits = (count: number, access: WidgetView["access"] = "allowed"): WidgetView => ({
  access,
  quiet: false,
  quietUntilMs: null,
  rows: Array.from({ length: count }, (_, index) => ({
    key: { from: "windows", id: index + 1 },
    app: "Mail",
    source: null,
    appId: "",
    title: `Letter ${String(index + 1)}`,
    body: "",
    atMs: 0,
  })),
});

function core(first: WidgetView) {
  let now = first;
  let changed: (() => void) | undefined;
  const notifications = {
    read: vi.fn<(fresh: boolean) => Promise<WidgetView>>(() => Promise.resolve(now)),
    listen: (hear: () => void) => {
      changed = hear;
      return Promise.resolve(() => undefined);
    },
    clear: vi.fn(),
    openAccess: vi.fn(),
  };
  return {
    notifications,
    local: { notifications } as unknown as LocalCore,
    become: (view: WidgetView) => {
      now = view;
    },
    change: () => changed?.(),
  };
}

const settle = () => act(() => Promise.resolve());

function tile(local: LocalCore) {
  render(
    <LocalTile
      kind="notifications"
      id={1}
      calendar={calendar}
      core={local}
      frame={({ label, onPress, children }) => (
        <button type="button" aria-label={label} onClick={onPress}>
          {children}
        </button>
      )}
    />,
  );
}

describe("Notifications in the dock", () => {
  it("counts, and a press reads Windows again", async () => {
    const { local, notifications, become } = core(waits(7));
    tile(local);
    await settle();
    const button = screen.getByRole("button", { name: "Notifications, 7 new. Look again" });
    expect(notifications.read.mock.calls).toEqual([[true]]);
    become(waits(2));
    button.click();
    await settle();
    expect(notifications.read.mock.calls).toEqual([[true], [true]]);
    expect(screen.getByRole("button", { name: "Notifications, 2 new. Look again" }).textContent).toBe("2new");
  });

  it("follows what another face read without reading Windows itself", async () => {
    const { local, notifications, become, change } = core(waits(7));
    tile(local);
    await settle();
    become(waits(0));
    act(() => {
      change();
    });
    await settle();
    expect(notifications.read.mock.calls).toEqual([[true], [false]]);
    expect(screen.getByRole("button", { name: "Notifications, 0 new. Look again" })).toBeTruthy();
  });

  it("opens Windows' own page while access is off", async () => {
    const { local, notifications } = core(waits(0, "denied"));
    tile(local);
    await settle();
    screen.getByRole("button", { name: "Notifications, access is off. Open notification settings" }).click();
    expect(notifications.openAccess).toHaveBeenCalledTimes(1);
    expect(notifications.read).toHaveBeenCalledTimes(1);
  });
});

describe("Notifications on the desktop", () => {
  it("reads Windows once, however often the page draws it again", async () => {
    const { local, notifications } = core(waits(3));
    const face = <LocalFace kind="notifications" id={1} size="M" calendar={calendar} core={local} />;
    const { rerender } = render(face);
    await settle();
    rerender(<LocalFace kind="notifications" id={1} size="L" calendar={{ ...calendar }} core={local} />);
    await settle();
    expect(screen.getByText("Letter 3")).toBeTruthy();
    // Narrator hears whose it is.
    expect(screen.getByRole("listitem", { name: /^Mail, Letter 3, / })).toBeTruthy();
    expect(notifications.read.mock.calls).toEqual([[true]]);
  });
});
