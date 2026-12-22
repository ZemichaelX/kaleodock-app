import { act, render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { CalendarView } from "../../ipc/bindings";
import { ONLINE, OnlineFace, OnlineTile } from "./registry";
import type { OnlineKind } from "./registry";
import { sampleOnlineCore } from "./sample";

const calendar = { locale: "en-US" } as CalendarView;

/** The library draws every widget with these readings (src/library/Preview.tsx). */
describe("the library's previews", () => {
  it.each(Object.keys(ONLINE) as OnlineKind[])("draw %s at every size and in the dock", async (kind) => {
    for (const size of ["S", "M", "L"] as const) {
      const { container, unmount } = render(
        <OnlineFace id={0} kind={kind} size={size} calendar={calendar} core={sampleOnlineCore} />,
      );
      await act(() => Promise.resolve());
      expect(container.textContent, size).not.toBe("");
      unmount();
    }
    const { container } = render(
      <OnlineTile id={0} kind={kind} calendar={calendar} core={sampleOnlineCore} frame={({ label, children }) => <div aria-label={label}>{children}</div>} />,
    );
    await act(() => Promise.resolve());
    expect(container.textContent).not.toBe("");
  });
});
