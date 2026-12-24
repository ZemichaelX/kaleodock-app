import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CalendarView } from "../../ipc/bindings";
import type { FileEntry, Files, LocalCore, Shot } from "./core";
import { DownloadedWidget } from "./DownloadedWidget";
import { agoText, bareName, dayOrTime, forgetShots, iconOf, partWords, shotName, sizeText } from "./files";
import { PinnedWidget } from "./PinnedWidget";
import { RecentWidget } from "./RecentWidget";
import { ScreenshotWidget } from "./ScreenshotWidget";
import { ScreenshotsWidget } from "./ScreenshotsWidget";
import { LocalTile } from "./tiles";

const calendar = { locale: "en-GB", hour12: false, firstDay: 0, firstWeek: 2 } as CalendarView;
const at = (hour: number, minute = 0, day = 22) => new Date(2026, 11, day, hour, minute).getTime();
// A Tuesday.
const NOW = at(21, 27);
const MB = 1024 ** 2;

const file = (name: string, when: number, more: Partial<FileEntry> = {}): FileEntry => ({
  id: `C:\\${name}`,
  name,
  folder: false,
  bytes: 2 * MB,
  at: when,
  place: "Documents",
  app: null,
  items: null,
  gone: false,
  ...more,
});
const list = (files: FileEntry[], more: Partial<Files> = {}): Files => ({ files, coming: [], today: files.length, todayBytes: files.length * 2 * MB, folder: null, off: false, ...more });
const none = list([]);

function core(lists: Partial<Record<"downloads" | "screenshots" | "pinned" | "recent", Files>>, shot: Shot | null = null) {
  let drop: (x: number, y: number) => void = () => undefined;
  const read = (which: keyof typeof lists) => vi.fn(() => Promise.resolve({ ...(lists[which] ?? none) }));
  const files = {
    downloads: read("downloads"),
    screenshots: read("screenshots"),
    pinned: read("pinned"),
    recent: read("recent"),
    picture: vi.fn<(id: string, side: number) => Promise<Shot | null>>(() => Promise.resolve(shot)),
    open: vi.fn<(id: string) => void>(),
    show: vi.fn<(id: string) => void>(),
    copy: vi.fn<(id: string) => Promise<boolean>>(() => Promise.resolve(true)),
    openFolder: vi.fn<(folder: "downloads" | "screenshots") => void>(),
    pick: vi.fn<() => void>(),
    unpin: vi.fn<(id: string) => void>(),
    dropped: (listener: (x: number, y: number) => void) => {
      drop = listener;
      return Promise.resolve(() => undefined);
    },
    pinDropped: vi.fn<() => void>(),
  } satisfies LocalCore["files"];
  return {
    files,
    drop: (x: number, y: number) => {
      drop(x, y);
    },
  };
}

const settle = (ms = 0) =>
  act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
const text = () => document.body.textContent;
const press = async (name: string | RegExp) => {
  fireEvent.click(screen.getByRole("button", { name }));
  await settle();
};

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(NOW);
  forgetShots();
});
afterEach(() => {
  vi.useRealTimers();
});

describe("a file in words", () => {
  it("has a size as Explorer counts it", () => {
    expect(["0 KB", "1 KB", "340 KB", "1 MB", "2.4 MB", "186 MB", "1 GB", "14.2 GB"]).toEqual(
      [0, 10, 340 * 1024, MB, 2.4 * MB, 186 * MB, 1024 * MB, 14.2 * 1024 * MB].map((bytes) => sizeText("en-GB", bytes)),
    );
  });

  it("has a time today and a day before that", () => {
    expect([at(9, 5), at(23, 0, 21), at(9, 0, 18), at(9, 0, 1)].map((when) => dayOrTime(calendar, when, NOW))).toEqual(["09:05", "Yesterday", "Fri", "1 Dec"]);
    expect(dayOrTime(calendar, NOW - 400 * 86_400_000, NOW)).toMatch(/ 2025$/);
    expect([NOW - 30_000, NOW - 5 * 60_000, at(9, 5)].map((when) => agoText(calendar, when, NOW))).toEqual(["Just now", "5 min ago", "09:05"]);
  });

  it("has an icon and a name without its ending", () => {
    expect([file("a.PNG", 0), file("b.xlsx", 0), file("c.tar.gz", 0), file("d.pdf", 0), file("e.png", 0, { folder: true })].map(iconOf)).toEqual(["image", "table", "package", "file", "folder-open"]);
    expect(bareName(file("Style guide.docx", 0))).toBe("Style guide");
    expect(bareName(file("v2.0 plans", 0, { folder: true }))).toBe("v2.0 plans");
    expect(bareName(file(".env", 0))).toBe(".env");
  });

  it("calls a screenshot by its app and time", () => {
    const name = (one: string) => shotName(calendar, file(one, at(21, 14)), NOW);
    expect(name("Screenshot 2026-12-22 211405.png")).toBe("Screenshot 21:14");
    expect(name("Screenshot (12).png")).toBe("Screenshot 21:14");
    expect(name("Capture d'écran 2026-12-22 211405.png")).toBe("Capture d'écran 21:14");
    expect(name("Northbound 22_12_2026 21_14_05.png")).toBe("Northbound 21:14");
    expect(name("Moodboard v2.png")).toBe("Moodboard v2");
  });

  it("says how much of a download is there, and never a share of it", () => {
    expect(partWords("en-GB", { id: "", name: null, bytes: 119 * MB, speed: 1.8 * MB })).toBe("119 MB so far, 1.8 MB/s");
    expect(partWords("en-GB", { id: "", name: null, bytes: 119 * MB, speed: null })).toBe("119 MB so far");
  });
});

describe("Downloads", () => {
  const files = [file("invoice.pdf", at(21, 24)), file("chart.png", at(19, 15)), file("setup.exe", at(8, 0, 20))];

  it("puts what is on its way on top, then the newest files", async () => {
    const { files: from } = core({ downloads: list(files, { today: 2, coming: [{ id: "p", name: null, bytes: MB, speed: null }], folder: { bytes: 14.2 * 1024 * MB, whole: true } }) });
    render(<DownloadedWidget size="L" calendar={calendar} core={{ files: from }} />);
    await settle();
    expect(from.downloads).toHaveBeenCalledWith(true);
    expect(text()).toContain("1 in progress");
    expect(text()).toContain("New download1 MB so far");
    expect(text()).toContain("Earlierinvoice.pdf");
    expect(text()).toContain("Downloads folder, 14.2 GB");
    await press("Open chart.png. 2 MB, 19:15");
    expect(from.open).toHaveBeenCalledWith("C:\\chart.png");
    await press("Open folder");
    expect(from.openFolder).toHaveBeenCalledWith("downloads");
  });

  it("shows each file once when nothing is on its way", async () => {
    const { files: from } = core({ downloads: list(files, { today: 2 }) });
    render(<DownloadedWidget size="L" calendar={calendar} core={{ files: from }} />);
    await settle();
    expect(screen.getAllByText("invoice.pdf")).toHaveLength(1);
    expect(text()).toContain("2 today");
    expect(text()).toContain("Downloads folderOpen folder");
  });

  it("asks for the folder's size only at L", async () => {
    const { files: from } = core({ downloads: list(files) });
    render(<DownloadedWidget size="M" calendar={calendar} core={{ files: from }} />);
    await settle();
    expect(from.downloads).toHaveBeenCalledWith(false);
    expect(text()).toContain("3 finished today, 6 MB");
    // A count is no state: its chip has no colour.
    expect(document.querySelector(".kd-chip-dot")).toBeNull();
  });

  it("says when there is nothing, and nothing before it knows", async () => {
    const { files: from } = core({});
    render(<DownloadedWidget size="S" calendar={calendar} core={{ files: from }} />);
    expect(text()).toBe("Downloads");
    await settle();
    expect(text()).toContain("Nothing in your Downloads folder.");
  });
});

const shots = [21, 20, 19, 18].map((hour) => file(`Screenshot 2026-12-22 ${String(hour)}0000.png`, at(hour), { place: "Screenshots" }));

describe("Screenshots", () => {
  it("copies at S and says so for two seconds", async () => {
    const { files: from } = core({ screenshots: list(shots) });
    render(<ScreenshotsWidget size="S" calendar={calendar} core={{ files: from }} />);
    await settle();
    expect(text()).toContain("27 min ago");
    await press("Copy Screenshot 21:00");
    expect(from.copy).toHaveBeenCalledWith(shots[0]?.id);
    expect(text()).toContain("Copied");
    await settle(2_100);
    expect(text()).not.toContain("Copied");
  });

  it("doesn't say so when Windows refused", async () => {
    const { files: from } = core({ screenshots: list(shots) });
    from.copy.mockResolvedValue(false);
    render(<ScreenshotsWidget size="M" calendar={calendar} core={{ files: from }} />);
    await settle();
    await press("Copy Screenshot 21:00");
    expect(text()).toContain("Saved in Screenshots");
    expect(text()).not.toContain("Copied");
  });
});

describe("Screenshot", () => {
  const shot: Shot = { url: "data:image/jpeg;base64,AA==", wide: 2560, high: 1440 };

  it("shows the picture picked below, and copies that one", async () => {
    const { files: from } = core({ screenshots: list(shots) }, shot);
    render(<ScreenshotWidget size="L" calendar={calendar} core={{ files: from }} />);
    await settle();
    expect(text()).toContain("Screenshot 21:002560 x 1440, 2 MB");
    await press("Show Screenshot 19:00");
    expect(screen.getByRole("button", { name: "Show Screenshot 19:00" }).getAttribute("aria-pressed")).toBe("true");
    await press("Copy Screenshot 19:00");
    expect(from.copy).toHaveBeenCalledWith(shots[2]?.id);
    await press("Show Screenshot 19:00 in its folder");
    expect(from.show).toHaveBeenCalledWith(shots[2]?.id);
  });

  it("makes each small picture once", async () => {
    const { files: from } = core({ screenshots: list(shots) }, shot);
    render(<ScreenshotWidget size="M" calendar={calendar} core={{ files: from }} />);
    await settle();
    await settle(10_000);
    expect(from.picture).toHaveBeenCalledTimes(3);
  });

  it("says which keys take one when there is none", async () => {
    const { files: from } = core({});
    render(<ScreenshotWidget size="S" calendar={calendar} core={{ files: from }} />);
    await settle();
    expect(text()).toContain("Win + PrtScn");
  });
});

describe("Pinned files", () => {
  const pins = [file("Style guide.docx", at(12, 0, 16)), file("Photos", at(9), { folder: true, items: 42, place: "Pictures" }), file("Lost.pdf", 0, { gone: true })];

  it("opens a pin, and unpins one at once", async () => {
    const { files: from } = core({ pinned: list(pins) });
    render(<PinnedWidget size="L" calendar={calendar} core={{ files: from }} />);
    await settle();
    expect(text()).toContain("Pictures, 42 items");
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Open Lost.pdf. Documents, not found" }).disabled).toBe(true);
    await press("Open Style guide.docx. Documents, edited Wed");
    expect(screen.getByRole("listitem", { name: "Style guide.docx, Documents, edited Wed" })).toBeTruthy();
    expect(from.open).toHaveBeenCalledWith("C:\\Style guide.docx");
    await press("Unpin Lost.pdf");
    expect(from.unpin).toHaveBeenCalledWith("C:\\Lost.pdf");
    expect(text()).toContain("2 pinned");
  });

  it("takes files dropped on it, not beside it", async () => {
    const { files: from, drop } = core({});
    const { container } = render(<PinnedWidget size="S" calendar={calendar} core={{ files: from }} />);
    await settle();
    vi.spyOn(container.firstElementChild ?? container, "getBoundingClientRect").mockReturnValue(new DOMRect(100, 100, 164, 164));
    drop(50, 150);
    expect(from.pinDropped).not.toHaveBeenCalled();
    drop(150, 150);
    expect(from.pinDropped).toHaveBeenCalledOnce();
    await press("Pin a file");
    expect(from.pick).toHaveBeenCalledOnce();
  });
});

describe("Recent files", () => {
  it("names the app and the time, and opens the file", async () => {
    const { files: from } = core({ recent: list([file("Notes.docx", at(21, 5), { app: "Word" })]) });
    render(<RecentWidget size="M" calendar={calendar} core={{ files: from }} />);
    await settle();
    expect(text()).toContain("Today");
    await press("Open Notes.docx. Word, 21:05");
    expect(from.open).toHaveBeenCalledWith("C:\\Notes.docx");
  });

  it("says when Windows keeps no list", () => {
    render(<RecentWidget size="S" calendar={calendar} core={{}} files={{ ...none, off: true }} />);
    expect(text()).toContain("Recent files are off in Windows.");
  });
});

describe("the tiles", () => {
  const tile = async (kind: "downloads" | "screenshots" | "screenshot" | "pinnedFiles" | "recentFiles", from: ReturnType<typeof core>["files"]) => {
    let onPress: (() => void) | undefined;
    render(
      <LocalTile
        kind={kind}
        id={1}
        calendar={calendar}
        core={{ files: from } as unknown as LocalCore}
        frame={(shown) => {
          ({ onPress } = shown);
          return <div>{shown.children}</div>;
        }}
      />,
    );
    await settle();
    act(() => {
      onPress?.();
    });
    await settle();
  };

  it("open a folder, copy a screenshot or open a file", async () => {
    const { files: from } = core({ downloads: list([], { coming: [{ id: "p", name: null, bytes: 1, speed: null }] }), screenshots: list(shots), pinned: list([shots[0] ?? file("", 0)]), recent: list([file("Notes.docx", NOW)]) });
    await tile("downloads", from);
    expect(from.openFolder).toHaveBeenLastCalledWith("downloads");
    await tile("screenshots", from);
    expect(from.openFolder).toHaveBeenLastCalledWith("screenshots");
    await tile("screenshot", from);
    expect(from.copy).toHaveBeenCalledWith(shots[0]?.id);
    await tile("pinnedFiles", from);
    await tile("recentFiles", from);
    expect(from.open).toHaveBeenCalledWith("C:\\Notes.docx");
    expect(text()).toBe("Downloading4 todayCopied1 fileNotes");
  });
});
