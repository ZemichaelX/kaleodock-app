import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { Suspense } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { DockWidgets } from "../../dock/DockWidgets";
import type { WidgetKind, WidgetSize } from "../../ipc/bindings";
import { Widget } from "../Desktop";
import { bareCore, bareDock } from "../fixtures/bare";
import type { LocalCore } from "./core";
import { ONLINE_NAMES } from "../online/kinds";
import { LOCAL } from "./registry";
import type { LocalKind } from "./tiles";
import { LocalTile } from "./tiles";

// The first minute with each widget, on a PC where nothing is set up and
// little is there: no internet, battery, Bluetooth, Wi-Fi or microphone,
// no Steam, Docker or Spotify. Each one says something in every size.

const calendar = { locale: "en-GB", firstDay: 0, firstWeek: 2, hour12: false } as const;
const FIRST = ["analogClock", "battery", "cpu", "date", "focus", "keepAwake", "memory", "nowPlaying", "recycleBin", "stopwatch", "weekNumber"] as const;
const KINDS = [...FIRST, "weather", "nextEvent", ...Object.keys(LOCAL), ...Object.keys(ONLINE_NAMES)] as WidgetKind[];
/** What is a picture: a dial, five colours, and the commands' own icons. */
const PICTURES = new Set<string>(["analogClock", "palette", "commands"]);
/** The File shelf's one button clears it: dropping a file is what it is for. */
const DROPS = new Set<string>(["fileShelf"]);

beforeEach(() => {
  window.localStorage.clear();
});
afterEach(cleanup);

/** The words a person sees, one text at a time. */
function texts(from: Element): string[] {
  const walk = document.createTreeWalker(from, NodeFilter.SHOW_TEXT);
  const all: string[] = [];
  while (walk.nextNode()) {
    const text = walk.currentNode.textContent?.trim() ?? "";
    if (text !== "") all.push(text);
  }
  return all;
}

const inDock = (root: Element) => texts(root).filter((text) => !text.startsWith("More widgets"));

/** Widgets and tiles load on their own: waits for the words, or the picture. */
const settled = async (root: Element, picture: boolean) => {
  await vi.waitFor(() => {
    expect(picture ? root.querySelector("svg, button") : inDock(root)[0]).toBeTruthy();
  }, 5_000);
  await act(async () => {
    await new Promise((done) => setTimeout(done, 20));
  });
};

describe.each(KINDS)("%s, just added", (kind) => {
  it.each(["S", "M", "L"] as WidgetSize[])("says something at %s", async (size) => {
    const { container } = render(
      <Suspense fallback={null}>
        <Widget item={{ id: 1, kind, size, x: 0, y: 0 }} calendar={calendar} core={bareCore} />
      </Suspense>,
    );
    await settled(container, PICTURES.has(kind));
    const words = texts(container);
    // A dash needs a word that says why.
    expect(words).not.toContain("–");
    // One control at least that works, where there are any: "Another quote" once its list has loaded.
    await vi.waitFor(() => {
      const controls = [...container.querySelectorAll("button, input, [tabindex='0']")];
      if (controls.length > 0 && !DROPS.has(kind)) expect(controls.some((control) => !control.hasAttribute("disabled"))).toBe(true);
    });
    // No frame with nothing in it.
    expect([...container.querySelectorAll(".kl-sticky")].filter((cell) => cell.childNodes.length === 0)).toEqual([]);
  });

  it("says something in the dock", async () => {
    const { container } = render(<DockWidgets core={bareDock(kind, calendar)} />);
    await settled(container, PICTURES.has(kind));
    // While it loads or waits for its first reading a dash is right; it may not stay.
    await vi.waitFor(() => {
      expect(inDock(container)).not.toContain("–");
    });
  });
});

/** A tile of the bare PC with `more` of its core watched. */
const tile = async (kind: LocalKind, more: Partial<LocalCore>) => {
  render(
    <LocalTile
      kind={kind}
      id={1}
      calendar={calendar}
      core={{ ...bareCore.local, ...more }}
      frame={({ label, onPress, children }) => (
        <button type="button" aria-label={label} disabled={!onPress} onClick={onPress}>
          {children}
        </button>
      )}
    />,
  );
  await act(async () => {
    await new Promise((done) => setTimeout(done, 20));
  });
  const [button] = screen.getAllByRole<HTMLButtonElement>("button");
  if (!button) throw new Error("no tile");
  return button;
};

describe("a tile that asks for something does it at a press", () => {
  const { files, exports, apps, reference } = bareCore.local;
  if (!files || !exports || !apps || !reference) throw new Error("not in the bare core");

  it("Git branch asks for the folder and follows it", async () => {
    const pick = vi.fn(() => Promise.resolve("C:\\Projects\\site"));
    const button = await tile("gitBranch", { git: { read: () => Promise.resolve({}), pick } });
    expect(button.textContent).toContain("Choose folder");
    fireEvent.click(button);
    await vi.waitFor(() => {
      expect(screen.queryByText("Choose folder")).toBeNull();
    });
    expect(pick).toHaveBeenCalledOnce();
  });

  it("Reference image asks for a picture", async () => {
    const pick = vi.fn(() => Promise.resolve(true));
    fireEvent.click(await tile("referenceImage", { reference: { ...reference, pick } }));
    expect(pick).toHaveBeenCalledOnce();
  });

  it("Pinned files asks for a file", async () => {
    const pick = vi.fn();
    fireEvent.click(await tile("pinnedFiles", { files: { ...files, pick } }));
    expect(pick).toHaveBeenCalledOnce();
  });

  it("Export progress asks for a folder only while none is watched", async () => {
    const addFolder = vi.fn(() => Promise.resolve());
    fireEvent.click(await tile("exportProgress", { exports: { ...exports, addFolder } }));
    expect(addFolder).toHaveBeenCalledOnce();
    cleanup();
    const folders = () => Promise.resolve([{ id: "C:\\Videos", name: "Videos", gone: false }]);
    expect((await tile("exportProgress", { exports: { ...exports, folders } })).textContent).toContain("No exports yet");
  });

  it.each<[LocalKind, string]>([
    ["miniPlayer", "zunemusic"],
    ["waveform", "zunemusic"],
  ])("%s opens a music app", async (kind, id) => {
    const open = vi.fn();
    fireEvent.click(await tile(kind, { apps: { ...apps, open } }));
    await vi.waitFor(() => {
      expect(open).toHaveBeenCalledWith(expect.stringContaining(id));
    });
  });

  it("Docker says it isn't there when a press finds none", async () => {
    const button = await tile("dockerContainers", {});
    expect(button.textContent).toContain("Not running");
    fireEvent.click(button);
    expect(await screen.findByLabelText("Docker isn’t on this PC.")).toBeTruthy();
  });
});

describe("no advice the PC can't follow", () => {
  const card = async (kind: WidgetKind, bluetooth: "on" | null) => {
    const readRadios = () => Promise.resolve({ wifi: null, bluetooth });
    render(
      <Suspense fallback={null}>
        <Widget item={{ id: 1, kind, size: "M", x: 0, y: 0 }} calendar={calendar} core={{ ...bareCore, local: { ...bareCore.local, readRadios } }} />
      </Suspense>,
    );
    await act(async () => {
      await new Promise((done) => setTimeout(done, 40));
    });
  };

  it.each(["headphoneBattery", "controllerBattery"] as WidgetKind[])("%s offers Bluetooth only where there is one", async (kind) => {
    await card(kind, "on");
    expect(await screen.findByRole("button", { name: "Bluetooth" })).toBeTruthy();
    cleanup();
    await card(kind, null);
    await vi.waitFor(() => {
      expect(screen.queryByRole("button", { name: "Bluetooth" })).toBeNull();
    });
  });
});
