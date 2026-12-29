import { fireEvent, render } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { RecycleBinView } from "../ipc/bindings";
import type { Day } from "./calendar";
import {
  RecycleBinWidget,
  agoText,
  daysBetween,
  itemsText,
} from "./RecycleBinWidget";
import type { RecycleBinCore } from "./RecycleBinWidget";

// Figma 211:1976: 4.2 GB in 38 items, the oldest 21 days ago, and three
// latest items deleted today, yesterday and on 3 Dec.
const today: Day = { year: 2026, month: 11, date: 21 };
const at = (month: number, date: number, hour = 12) =>
  new Date(2026, month, date, hour).getTime();
const GB = 1024 ** 3;
const MB = 1024 ** 2;
const figma: RecycleBinView = {
  bytes: 4.2 * GB,
  items: 38,
  oldestMs: at(10, 30),
  latest: [
    {
      name: "old-export.zip",
      bytes: 1.8 * GB,
      deletedMs: at(11, 21, 9),
      kind: "file",
    },
    {
      name: "Screen recording 2.mp4",
      bytes: 960 * MB,
      deletedMs: at(11, 20, 23),
      kind: "video",
    },
    {
      name: "Moodboard v1.png",
      bytes: 12 * MB,
      deletedMs: at(11, 3),
      kind: "image",
    },
  ],
};
const empty: RecycleBinView = {
  bytes: 0,
  items: 0,
  oldestMs: null,
  latest: [],
};

function fakeCore(): RecycleBinCore {
  return {
    read: vi.fn(() => Promise.resolve(null)),
    open: vi.fn(),
    empty: vi.fn(),
  };
}

describe("Recycle Bin words", () => {
  it("counts calendar days, not 24-hour spans", () => {
    expect(daysBetween(at(11, 21, 1), today)).toBe(0);
    expect(daysBetween(at(11, 20, 23), today)).toBe(1);
    expect(daysBetween(at(10, 30), today)).toBe(21);
    expect(daysBetween(at(11, 25), today)).toBe(0);
  });

  it("says how old and how many", () => {
    expect(agoText(0)).toBe("today");
    expect(agoText(1)).toBe("1 day ago");
    expect(agoText(21)).toBe("21 days ago");
    expect(itemsText(1)).toBe("1 item");
    expect(itemsText(38)).toBe("38 items");
  });
});

describe("Recycle Bin widget", () => {
  it("S: the size and the count", () => {
    const { container } = render(
      <RecycleBinWidget
        size="S"
        locale="en-GB"
        core={fakeCore()}
        reading={figma}
        today={today}
      />,
    );
    expect(container.textContent).toBe("Recycle Bin4.2GB38 items");
  });

  it("M: the oldest, the size and count, Open and Empty bin", () => {
    const { getByText, getByRole } = render(
      <RecycleBinWidget
        size="M"
        locale="en-GB"
        core={fakeCore()}
        reading={figma}
        today={today}
      />,
    );
    expect(getByText("Oldest 21 days ago")).toBeTruthy();
    expect(getByText("4.2 GB")).toBeTruthy();
    expect(getByText("38 items")).toBeTruthy();
    expect(getByRole("button", { name: "Open" })).toBeTruthy();
    expect(getByRole("button", { name: "Empty bin" })).toBeTruthy();
  });

  it("L: the latest items with their size and when", () => {
    const { getAllByRole, getByText } = render(
      <RecycleBinWidget
        size="L"
        locale="en-GB"
        core={fakeCore()}
        reading={figma}
        today={today}
      />,
    );
    expect(getAllByRole("listitem").map((row) => row.textContent)).toEqual([
      "old-export.zip1.8 GBToday",
      "Screen recording 2.mp4960 MBYesterday",
      "Moodboard v1.png12 MB3 Dec",
    ]);
    expect(getByText("oldest 21 days ago")).toBeTruthy();
  });

  it("Empty bin asks first, and only the yes empties it", () => {
    const core = fakeCore();
    const { getByRole, queryByRole } = render(
      <RecycleBinWidget
        size="M"
        locale="en-GB"
        core={core}
        reading={figma}
        today={today}
      />,
    );
    fireEvent.click(getByRole("button", { name: "Empty bin" }));
    expect(core.empty).not.toHaveBeenCalled();
    expect(
      getByRole("group", { name: "Delete 38 items for good?" }),
    ).toBeTruthy();
    fireEvent.click(getByRole("button", { name: "Cancel" }));
    expect(core.empty).not.toHaveBeenCalled();
    expect(queryByRole("button", { name: "Delete for good" })).toBeNull();

    fireEvent.click(getByRole("button", { name: "Empty bin" }));
    fireEvent.keyDown(getByRole("button", { name: "Cancel" }), {
      key: "Escape",
    });
    expect(queryByRole("button", { name: "Delete for good" })).toBeNull();

    fireEvent.click(getByRole("button", { name: "Empty bin" }));
    fireEvent.click(getByRole("button", { name: "Delete for good" }));
    expect(core.empty).toHaveBeenCalledTimes(1);
    expect(getByRole("button", { name: "Empty bin" })).toBeTruthy();
  });

  it("Open opens the bin", () => {
    const core = fakeCore();
    const { getByRole } = render(
      <RecycleBinWidget
        size="L"
        locale="en-GB"
        core={core}
        reading={figma}
        today={today}
      />,
    );
    fireEvent.click(getByRole("button", { name: "Open" }));
    expect(core.open).toHaveBeenCalledTimes(1);
  });

  it("an empty bin says so and has nothing to empty", () => {
    const { container, getByRole, getByText } = render(
      <RecycleBinWidget
        size="L"
        locale="en-GB"
        core={fakeCore()}
        reading={empty}
        today={today}
      />,
    );
    expect(getByText("Empty")).toBeTruthy();
    expect(getByText("Nothing in the bin.")).toBeTruthy();
    expect(
      (getByRole("button", { name: "Empty bin" }) as HTMLButtonElement)
        .disabled,
    ).toBe(true);
    expect(container.textContent).not.toContain("oldest");
    const small = render(
      <RecycleBinWidget
        size="S"
        locale="en-GB"
        core={fakeCore()}
        reading={empty}
        today={today}
      />,
    );
    expect(small.container.textContent).toBe("Recycle BinEmptyNo items");
  });

  it("a bin too big to list keeps its totals", () => {
    const big = { ...figma, items: 25_000, oldestMs: null, latest: [] };
    const { getByText, queryByRole } = render(
      <RecycleBinWidget
        size="L"
        locale="en-GB"
        core={fakeCore()}
        reading={big}
        today={today}
      />,
    );
    expect(getByText("25,000 items")).toBeTruthy();
    expect(
      getByText("Too many items to list here. Open the bin to see them."),
    ).toBeTruthy();
    expect(queryByRole("list")).toBeNull();
  });

  it("sizes follow the region and Explorer's 1024", () => {
    const view = { ...figma, bytes: 4.25 * GB };
    const { container } = render(
      <RecycleBinWidget
        size="S"
        locale="de-DE"
        core={fakeCore()}
        reading={view}
        today={today}
      />,
    );
    expect(container.textContent).toContain("4,3GB");
  });
});
