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
