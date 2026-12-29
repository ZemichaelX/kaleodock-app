import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import type { AgendaView } from "../../ipc/bindings";
import { CalendarRow } from "./CalendarRow";

afterEach(cleanup);

const view = (connected: boolean): AgendaView => ({
  connected,
  name: connected ? "Fieldnote" : null,
  updatedMs: 0,
  failed: false,
  events: [],
});

it("removes the calendar, and says when there is none", async () => {
  let tell: (next: AgendaView | null) => void = () => undefined;
  const core = {
    read: () => Promise.resolve(view(true)),
    listen: (next: typeof tell) => {
      tell = next;
      return Promise.resolve(() => undefined);
    },
    remove: vi.fn(),
  };
  await act(async () => {
    render(<CalendarRow core={core} />);
    await Promise.resolve();
  });
  fireEvent.click(screen.getByRole("button", { name: "Remove calendar" }));
  expect(core.remove).toHaveBeenCalledOnce();
  act(() => {
    tell(view(false));
  });
  expect(screen.queryByRole("button")).toBeNull();
  expect(screen.getByRole("status").textContent).toMatch(/^No calendar\./);
});

it.each([
  ["unused", /^Calendar removed, but Windows couldn’t delete its link/],
  ["returns", /would come back at the next start/],
] as const)("says when a removed link could not be deleted: %s", async (linkLeft, words) => {
  const core = {
    read: () => Promise.resolve({ ...view(false), linkLeft }),
    listen: () => Promise.resolve(() => undefined),
    remove: vi.fn(),
  };
  await act(async () => {
    render(<CalendarRow core={core} />);
    await Promise.resolve();
  });
  expect(screen.getByRole("status").textContent).toMatch(words);
  expect(screen.queryByText(/^No calendar/)).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Try again" }));
  expect(core.remove).toHaveBeenCalledOnce();
});

it("doesn't say there is no calendar when the link can't be read", async () => {
  const core = {
    read: () => Promise.resolve({ ...view(false), linkLeft: "unread" as const }),
    listen: () => Promise.resolve(() => undefined),
    remove: vi.fn(),
  };
  await act(async () => {
    render(<CalendarRow core={core} />);
    await Promise.resolve();
  });
  expect(screen.getByRole("status").textContent).toMatch(/^Kaleo Dock can’t read your calendar link right now\./);
  // This run changes nothing in it.
  expect(screen.queryByRole("button")).toBeNull();
});
