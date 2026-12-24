import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Guard, Later, PageGuard } from "./Guard";
import { sendFaults, tellFault } from "./tell";

const log = vi.fn();
beforeEach(() => {
  // React writes each fault to the console too.
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  log.mockClear();
  sendFaults(log);
});
afterEach(() => {
  sendFaults(null);
  vi.useRealTimers();
  vi.restoreAllMocks();
});

let broken = true;
function Part({ value = "drawn" }: { value?: string }) {
  if (broken) throw new RangeError("Incorrect locale information provided");
  return <p>{value}</p>;
}

describe("Guard", () => {
  it("keeps the rest of the page, says which part it was and why, and tries again", () => {
    broken = true;
    render(
      <>
        <p>beside it</p>
        <Guard what="cpu widget S" instead={(retry) => <button onClick={retry}>Try again</button>}>
          <Part />
        </Guard>
      </>,
    );
    expect(screen.getByText("beside it")).toBeTruthy();
    expect(log).toHaveBeenCalledOnce();
    expect(log.mock.calls[0]?.[0]).toBe("cpu widget S");
    expect(log.mock.calls[0]?.[1]).toMatch(/^RangeError: Incorrect locale information provided at [\w.-]+\.tsx/);
    // Still broken: it stands as it did.
    fireEvent.click(screen.getByText("Try again"));
    expect(screen.getByText("Try again")).toBeTruthy();
    broken = false;
    fireEvent.click(screen.getByText("Try again"));
    expect(screen.getByText("drawn")).toBeTruthy();
  });

  it("tries again with something new, and not with the same", () => {
    broken = true;
    const one = { reading: 1 };
    const page = (again: object) => (
      <Guard what="x" again={again} instead={() => <p>stands in</p>}>
        <Part />
      </Guard>
    );
    const { rerender } = render(page(one));
    broken = false;
    rerender(page(one));
    expect(screen.getByText("stands in")).toBeTruthy();
    rerender(page({ reading: 2 }));
    expect(screen.getByText("drawn")).toBeTruthy();
  });

  it("brings a whole page back by itself, waiting longer each time", () => {
    vi.useFakeTimers();
    broken = true;
    const tries = vi.fn();
    function Counted() {
      tries();
      return <Part />;
    }
    render(
      <PageGuard what="page">
        <Counted />
      </PageGuard>,
    );
    const after = (ms: number) => {
      tries.mockClear();
      act(() => {
        vi.advanceTimersByTime(ms);
      });
      return tries.mock.calls.length > 0;
    };
    expect(after(999)).toBe(false);
    expect(after(1)).toBe(true);
    expect(after(1999)).toBe(false);
    expect(after(1)).toBe(true);
    // Never more often than that, never less than once a minute.
    for (let at = 0; at < 10; at += 1) after(60_000);
    expect(after(60_000)).toBe(true);
    broken = false;
    after(60_000);
    expect(screen.getByText("drawn")).toBeTruthy();
  });

  it("leaves no timer behind", () => {
    vi.useFakeTimers();
    const { unmount } = render(<Later retry={() => undefined} times={3} />);
    expect(vi.getTimerCount()).toBe(1);
    unmount();
    expect(vi.getTimerCount()).toBe(0);
  });
});

it("a fault at every reading doesn't fill the log", () => {
  for (let at = 0; at < 50; at += 1) tellFault("cpu tile", "x");
  expect(log).toHaveBeenCalledTimes(3);
  tellFault("memory tile", "x");
  expect(log).toHaveBeenCalledTimes(4);
});
