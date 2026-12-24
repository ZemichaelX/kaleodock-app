import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { CalendarView } from "../../ipc/bindings";
import type { Container, Docker, LocalCore, Measure, Reference } from "./core";
import { busiest, imageText, nameOf, portsText, projectOf } from "./docker";
import { DockerWidget } from "./DockerWidget";
import { ReferenceWidget } from "./ReferenceWidget";
import { boxIn, ratioWords } from "./ruler";
import { RulerWidget } from "./RulerWidget";
import { LocalTile } from "./tiles";

const calendar = { locale: "en-GB", hour12: false, firstDay: 0, firstWeek: 2 } as CalendarView;
const settle = () => act(async () => Promise.resolve());

beforeEach(() => {
  window.localStorage.clear();
});

const container = (service: string, more: Partial<Container> = {}): Container => ({
  id: `${service}-id`,
  name: `shop-${service}-1`,
  image: "node:22-alpine",
  project: "shop",
  service,
  running: true,
  ports: [],
  cpu: 10,
  memory: 184 * 1024 ** 2,
  ...more,
});
const shop: Docker = {
  containers: [container("cache", { cpu: 1 }), container("db", { cpu: 4, ports: [5432] }), container("web", { cpu: 12 }), container("worker", { cpu: null }), container("mail", { running: false, cpu: null, memory: null })],
};

function tile(kind: "dockerContainers" | "ruler" | "referenceImage", core: Partial<LocalCore>) {
  return render(
    <LocalTile
      kind={kind}
      id={1}
      calendar={calendar}
      core={core as LocalCore}
      frame={({ label, onPress, children }) => (
        <button type="button" aria-label={label} disabled={!onPress} onClick={onPress}>
          {children}
        </button>
      )}
    />,
  );
}

describe("Docker containers", () => {
  it("names a container as its compose file does, unless two are called the same", () => {
    const [web, other] = [container("web"), container("web", { id: "2", name: "blog-web-1", project: "blog" })];
    expect(nameOf(web, [web])).toBe("web");
    expect(nameOf(web, [web, other])).toBe("shop-web-1");
    expect(nameOf(container("x", { service: null, name: "adminer" }), [])).toBe("adminer");
    expect(projectOf([web])).toBe("shop compose");
    expect(projectOf([web, other])).toBeNull();
    expect(projectOf([])).toBeNull();
  });

  it("shortens images and lists ports", () => {
    expect(imageText("ghcr.io/team/api:1.2@sha256:0a1b")).toBe("api:1.2");
    expect(imageText("localhost:5000/api")).toBe("api");
    expect(imageText("sha256:0123456789abcdef0123")).toBe("0123456789ab");
    expect(imageText("postgres:17")).toBe("postgres:17");
    expect(portsText([80, 443])).toBe(":80 :443");
  });

  it("shows the busiest three at M in the list's own order", () => {
    const all = shop.containers ?? [];
    expect(busiest(all, 3).map((one) => one.service)).toEqual(["cache", "db", "web"]);
    render(<DockerWidget size="M" calendar={calendar} core={{}} docker={shop} />);
    // Under its name, as at S and L (KD-250).
    expect(screen.getByText("Docker")).toBeTruthy();
    expect(screen.getAllByRole("listitem")).toHaveLength(3);
    expect(screen.queryByText("worker")).toBeNull();
    expect(screen.getByText("12%")).toBeTruthy();
    expect(screen.getByText(":5432")).toBeTruthy();
  });

  it("counts them at S and lists all at L", () => {
    const { unmount } = render(<DockerWidget size="S" calendar={calendar} core={{}} docker={shop} />);
    expect(screen.getByText("of 5 running").previousSibling?.textContent).toBe("4");
    expect(screen.getByText("Up")).toBeTruthy();
    unmount();
    render(<DockerWidget size="L" calendar={calendar} core={{}} docker={shop} />);
    expect(screen.getByText("shop compose")).toBeTruthy();
    expect(screen.getByText("4 of 5 running")).toBeTruthy();
    expect(screen.getAllByRole("listitem")).toHaveLength(5);
    expect(screen.getAllByText("184 MB")).toHaveLength(4);
    expect(screen.getByText("Stopped")).toBeTruthy();
  });

  it("says when Docker isn't running or has none, and nothing before it knows", async () => {
    const { rerender } = render(<DockerWidget size="L" calendar={calendar} core={{}} docker={{ containers: null }} />);
    expect(screen.getByText(/Docker isn’t running/)).toBeTruthy();
    rerender(<DockerWidget size="L" calendar={calendar} core={{}} docker={{ containers: [] }} />);
    expect(screen.getByText("No containers yet.")).toBeTruthy();
    rerender(<DockerWidget size="L" calendar={calendar} core={{}} />);
    await settle();
    expect(screen.queryByText(/isn’t running|No containers/)).toBeNull();
  });

  it("has a tile with the count", async () => {
    tile("dockerContainers", { readDocker: () => Promise.resolve({ ...shop }) });
    await settle();
    expect(screen.getByLabelText("Docker, 4 of 5 containers running").textContent).toBe("4/5");
  });
});

function ruler(last: Measure | null, works = true) {
  let hear: (measure: Measure | null) => void = () => undefined;
  const core = {
    read: () => Promise.resolve(last),
    listen: (listener: (measure: Measure | null) => void) => {
      hear = listener;
      return Promise.resolve(() => undefined);
    },
    measure: vi.fn<() => void>(),
    arm: vi.fn<(on: boolean) => Promise<boolean>>((on) => Promise.resolve(on && works)),
  } satisfies LocalCore["ruler"];
  return {
    core,
    tell: (measure: Measure) => {
      act(() => {
        hear(measure);
      });
    },
  };
}

describe("Ruler", () => {
  it("knows the ratios people know and rounds the others", () => {
    const ratio = (width: number, height: number) => ratioWords({ width, height });
    expect(ratio(1920, 1080)).toBe("16:9");
    expect(ratio(500, 500)).toBe("1:1");
    expect(ratio(344, 164)).toBe("2.1:1");
    expect(ratio(164, 344)).toBe("1:2.1");
    expect(ratio(2001, 1000)).toBe("2:1");
    expect(ratio(12, 1081)).toBe("1:90");
  });

  it("draws the box in its own shape", () => {
    const room = { width: 310, height: 96 };
    expect(boxIn({ width: 344, height: 164 }, room)).toEqual({ width: 201, height: 96 });
    expect(boxIn({ width: 3000, height: 3 }, room)).toEqual({ width: 310, height: 4 });
  });

  it("asks for a first measurement and shows what comes", async () => {
    const { core, tell } = ruler(null);
    render(<RulerWidget size="L" core={{ ruler: core }} />);
    await settle();
    fireEvent.click(screen.getByText("Measure"));
    expect(core.measure).toHaveBeenCalledOnce();
    tell({ width: 344, height: 164 });
    expect(screen.getByText("344 x 164")).toBeTruthy();
    expect(screen.getByText("2.1:1")).toBeTruthy();
  });

  it("writes a long measure smaller", () => {
    const look = (size: "M" | "L", width: number, height: number) => {
      const { container, unmount } = render(<RulerWidget size={size} core={{}} measure={{ width, height }} />);
      const found = container.querySelector(".kl-pixels > :first-child")?.className.split(" ")[0];
      unmount();
      return found;
    };
    expect(look("M", 344, 164)).toBe("kd-w-display-l");
    expect(look("M", 15_360, 8640)).toBe("kd-w-display-m");
    expect(look("L", 344, 164)).toBe("kd-w-display-xl");
    expect(look("L", 15_360, 8640)).toBe("kd-w-display-xl");
  });

  it("holds the shortcut only once it is switched on, and lets it go with the last widget", async () => {
    const { core } = ruler({ width: 1, height: 1 });
    const { unmount } = render(
      <>
        <RulerWidget size="M" core={{ ruler: core }} />
        <RulerWidget size="L" core={{ ruler: core }} />
        <RulerWidget size="S" core={{ ruler: core }} />
      </>,
    );
    await settle();
    await settle();
    expect(screen.getAllByText("Shortcut off")).toHaveLength(2);
    expect(core.arm).not.toHaveBeenCalledWith(true);
    const [first] = screen.getAllByLabelText("Shortcut Ctrl + Alt + M");
    if (first) fireEvent.click(first);
    await settle();
    await settle();
    // On in both, and the last word to Windows is on.
    expect(screen.getAllByText("Ctrl + Alt + M")).toHaveLength(2);
    expect(core.arm.mock.lastCall).toEqual([true]);
    unmount();
    await settle();
    await settle();
    expect(core.arm.mock.lastCall).toEqual([false]);
  });

  it("goes off again at a second press", async () => {
    const { core } = ruler(null);
    render(<RulerWidget size="M" core={{ ruler: core }} />);
    const cap = screen.getByLabelText("Shortcut Ctrl + Alt + M");
    fireEvent.click(cap);
    await settle();
    expect(cap.getAttribute("aria-pressed")).toBe("true");
    fireEvent.click(cap);
    await settle();
    await settle();
    expect(cap.textContent).toBe("Shortcut off");
    expect(core.arm.mock.lastCall).toEqual([false]);
  });

  it("says when another app has the shortcut", async () => {
    const { core } = ruler(null, false);
    render(<RulerWidget size="M" core={{ ruler: core }} />);
    fireEvent.click(screen.getByLabelText("Shortcut Ctrl + Alt + M"));
    await settle();
    await settle();
    expect(screen.getByText("Shortcut in use")).toBeTruthy();
  });

  it("measures from the dock", async () => {
    const { core } = ruler({ width: 344, height: 164 });
    tile("ruler", { ruler: core });
    await settle();
    const button = screen.getByLabelText("Ruler, 344 x 164 pixels. Measure again");
    expect(button.querySelector(".dock-w-figure")?.textContent).toBe("344 px");
    fireEvent.click(button);
    expect(core.measure).toHaveBeenCalledOnce();
  });
});

const moodboard: Reference = { name: "Moodboard v2", key: "a", opacity: 80, through: false, top: true, shown: true };

function board(reference: Reference | null, url: string | null = "data:image/png;base64,") {
  let drop: (x: number, y: number) => void = () => undefined;
  const from = {
    read: () => Promise.resolve(reference),
    listen: () => Promise.resolve(() => undefined),
    picture: vi.fn<(side: number) => Promise<string | null>>(() => Promise.resolve(url)),
    pick: vi.fn<() => Promise<boolean>>(() => Promise.resolve(true)),
    drop: vi.fn<() => Promise<boolean>>(() => Promise.resolve(false)),
    arm: () => Promise.resolve(true),
    set: vi.fn<(to: Partial<Reference>) => void>(),
  } satisfies LocalCore["reference"];
  const files = {
    dropped: (listener: (x: number, y: number) => void) => {
      drop = listener;
      return Promise.resolve(() => undefined);
    },
  } as NonNullable<LocalCore["files"]>;
  return {
    from,
    core: { reference: from, files },
    drop: (x: number, y: number) => {
      drop(x, y);
    },
  };
}

describe("Reference image", () => {
  it("asks for a picture first", async () => {
    const { from, core } = board({ ...moodboard, name: null });
    render(<ReferenceWidget size="M" core={core} />);
    await settle();
    fireEvent.click(screen.getByText("Pick one"));
    expect(from.pick).toHaveBeenCalledOnce();
    expect(from.picture).not.toHaveBeenCalled();
  });

  it("changes how the picture is shown", async () => {
    const { from, core } = board(moodboard);
    render(<ReferenceWidget size="L" core={core} />);
    await settle();
    expect(screen.getByText("Reference, on top")).toBeTruthy();
    fireEvent.click(screen.getByLabelText("Let other windows cover it"));
    fireEvent.click(screen.getByLabelText("Hide it on the screen"));
    fireEvent.click(screen.getByRole("switch", { name: "Click-through" }));
    fireEvent.keyDown(screen.getByRole("slider", { name: "Opacity" }), { key: "ArrowLeft" });
    expect(from.set.mock.calls).toEqual([[{ top: false }], [{ shown: false }], [{ through: true }], [{ opacity: 78 }]]);
  });

  it("says how it is shown at M", () => {
    const { core } = board(moodboard);
    const { rerender } = render(<ReferenceWidget size="M" core={core} reference={moodboard} />);
    expect(screen.getByText("Pinned on top, 80%")).toBeTruthy();
    rerender(<ReferenceWidget size="M" core={core} reference={{ ...moodboard, shown: false }} />);
    expect(screen.getByText("Hidden")).toBeTruthy();
    rerender(<ReferenceWidget size="M" core={core} reference={{ ...moodboard, top: false }} />);
    expect(screen.getByText("Shown, 80%")).toBeTruthy();
  });

  it("says when the picture is gone", async () => {
    const { core } = board(moodboard, null);
    render(<ReferenceWidget size="L" core={core} />);
    await settle();
    expect(screen.getByText(/moved or deleted/)).toBeTruthy();
  });

  it("takes what is dropped on it, and says when that is no picture", async () => {
    vi.useFakeTimers();
    try {
      const { from, core, drop } = board({ ...moodboard, name: null });
      const { container: page } = render(<ReferenceWidget size="S" core={core} />);
      await settle();
      vi.spyOn(page.firstElementChild ?? page, "getBoundingClientRect").mockReturnValue(new DOMRect(0, 0, 130, 130));
      drop(300, 20);
      expect(from.drop).not.toHaveBeenCalled();
      drop(20, 20);
      await settle();
      expect(from.drop).toHaveBeenCalledOnce();
      expect(screen.getByRole("status").textContent).toBe("That isn't a picture Windows can open.");
      act(() => {
        vi.advanceTimersByTime(4100);
      });
      expect(screen.getByRole("status").textContent).toBe("Drop a picture here.");
    } finally {
      vi.useRealTimers();
    }
  });

  it("is shown and hidden from the dock", async () => {
    const { from, core } = board(moodboard);
    tile("referenceImage", core);
    await settle();
    fireEvent.click(screen.getByLabelText("Reference image, Moodboard v2. Hide it"));
    expect(from.set).toHaveBeenCalledWith({ shown: false });
  });
});
