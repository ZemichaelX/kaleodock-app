import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type {
  ActivateOutcome,
  FreeOutcome,
  LicenseView,
} from "../ipc/bindings";
import { LicenseWindow, MISREAD, misreadKey, pcs } from "./LicenseWindow";
import type { LicenseCore } from "./LicenseWindow";

const trial: LicenseView = {
  standing: "trial",
  day: 5,
  daysLeft: 3,
  clockJumped: false,
  keyHint: null,
  max: 0,
  devices: null,
  gated: false,
  trouble: null,
  paid: false,
};
const ended: LicenseView = {
  ...trial,
  standing: "ended",
  day: 7,
  daysLeft: 0,
  gated: true,
  trouble: null,
};
const licensed: LicenseView = {
  standing: "licensed",
  day: 0,
  daysLeft: 0,
  clockJumped: false,
  keyHint: "KD-7Q4M-••••-••••-MW3B",
  max: 3,
  devices: { used: 2, max: 3 },
  gated: false,
  trouble: null,
  paid: true,
};

function fakeCore(
  view: LicenseView,
  outcome: ActivateOutcome = "done",
  freed: FreeOutcome = "done",
) {
  return {
    read: vi.fn(() => Promise.resolve(view)),
    listen: vi.fn(() => Promise.resolve(() => undefined)),
    activate: vi.fn(() => Promise.resolve(outcome)),
    check: vi.fn(() => Promise.resolve(null)),
    free: vi.fn(() => Promise.resolve(freed)),
    size: vi.fn(),
    close: vi.fn(),
    startDock: vi.fn(),
    open: vi.fn(),
    onStartedAgain: vi.fn<LicenseCore["onStartedAgain"]>(() =>
      Promise.resolve(() => undefined),
    ),
  } satisfies LicenseCore;
}

// jsdom has none.
Element.prototype.scrollIntoView = vi.fn();

async function settle() {
  await act(async () => {
    await Promise.resolve();
  });
}

async function activate(key: string) {
  fireEvent.change(screen.getByLabelText("License key"), {
    target: { value: key },
  });
  fireEvent.click(screen.getByRole("button", { name: "Activate" }));
  await settle();
}

describe("LicenseWindow", () => {
  it("keeps what there is to press out of the part that scrolls", async () => {
    // On a screen too small for the card only its middle scrolls.
    const pressed = () => {
      const scroller = document.querySelector(".kd-lic-scroll");
      return [
        "Close",
        "Activate",
        "Buy a license",
        "Contact support",
        "Try again",
        "Enter license key",
      ]
        .flatMap((name) => screen.queryAllByRole("button", { name }))
        .map((button) => [button.textContent, scroller?.contains(button)]);
    };
    for (const view of [
      trial,
      ended,
      { ...ended, standing: "check", trouble: "deviceLimit" },
      { ...ended, standing: "check", trouble: "unconfirmed" },
    ] satisfies LicenseView[]) {
      const { unmount } = render(
        <LicenseWindow core={fakeCore(view)} view={view} />,
      );
      expect(pressed().length).toBeGreaterThan(1);
      expect(pressed().filter(([, scrolls]) => scrolls)).toEqual([]);
      unmount();
    }
    const core = fakeCore(ended);
    render(<LicenseWindow core={core} view={ended} />);
    fireEvent.click(screen.getByRole("button", { name: "Enter license key" }));
    await activate("KD-7Q4M-2XRT-9HCP-MW3B");
    const start = screen.getByRole("button", { name: "Start Kaleo Dock" });
    expect(start.closest(".kd-lic-scroll")).toBeNull();
  });

  it("asks for the height of the whole card, however little of it shows", () => {
    const heights: Record<string, number> = {
      "kd-lic": 344,
      "kd-lic-scroll": 137,
      "kd-lic-main": 230,
    };
    const measured = vi
      .spyOn(Element.prototype, "getBoundingClientRect")
      .mockImplementation(function (this: Element) {
        return new DOMRect(0, 0, 440, heights[this.className] ?? 0);
      });
    const core = fakeCore(trial);
    render(<LicenseWindow core={core} view={trial} />);
    measured.mockRestore();
    expect(core.size).toHaveBeenLastCalledWith(437);
  });

  it("has the cursor in the key box as soon as the box shows", () => {
    const { unmount } = render(
      <LicenseWindow core={fakeCore(trial)} view={trial} />,
    );
    expect(document.activeElement).toBe(screen.getByLabelText("License key"));
    unmount();

    // The trial over: the box comes with "Enter license key", and so does the cursor.
    render(<LicenseWindow core={fakeCore(ended)} view={ended} />);
    expect(document.activeElement).toBe(document.body);
    fireEvent.click(screen.getByRole("button", { name: "Enter license key" }));
    expect(document.activeElement).toBe(screen.getByLabelText("License key"));
  });

  // KD-185: whoever works by keyboard lost the focus at every step.
  it("keeps the keyboard's place while a key is checked", async () => {
    let answer: (outcome: ActivateOutcome) => void = () => undefined;
    const core = {
      ...fakeCore(trial),
      activate: vi.fn(
        () =>
          new Promise<ActivateOutcome>((done) => {
            answer = done;
          }),
      ),
    };
    render(<LicenseWindow core={core} view={trial} />);
    const field = screen.getByLabelText<HTMLInputElement>("License key");
    fireEvent.change(field, { target: { value: "KD-7Q4M-2XRT-9HCP-MW3B" } });
    const button = screen.getByRole<HTMLButtonElement>("button", {
      name: "Activate",
    });
    const press = () => {
      button.focus();
      fireEvent.click(button);
    };
    const say = async (outcome: ActivateOutcome) => {
      await act(async () => {
        answer(outcome);
        await Promise.resolve();
      });
    };

    press();
    expect(button.textContent).toBe("Activating");
    expect(button.getAttribute("aria-disabled")).toBe("true");
    expect(button.disabled).toBe(false);
    expect(document.activeElement).toBe(button);
    // Neither a second press nor Enter in the field asks twice.
    fireEvent.click(button);
    fireEvent.submit(document.getElementById("kd-lic-form") ?? field);
    expect(core.activate).toHaveBeenCalledTimes(1);

    // Refused: back to the field, where it is put right.
    await say("offline");
    expect(screen.getByRole("alert")).toBeTruthy();
    expect(document.activeElement).toBe(field);

    // The user went elsewhere while it worked: they stay there.
    press();
    const close = screen.getByRole("button", { name: "Close" });
    close.focus();
    await say("offline");
    expect(document.activeElement).toBe(close);

    // Taken: on to Done, which reads the news with it.
    press();
    await say("done");
    const start = screen.getByRole("button", { name: "Done" });
    expect(document.activeElement).toBe(start);
    const said = (start.getAttribute("aria-describedby") ?? "")
      .split(" ")
      .map((id) => document.getElementById(id)?.textContent ?? "");
    expect(said[0]).toBe("You’re all set");
    expect(said[1]).toContain("Kaleo Dock is active on this PC.");
  });

  it("shows the trial's days, the meter and the key field", () => {
    const core = fakeCore(trial);
    render(<LicenseWindow core={core} view={trial} />);
    expect(screen.getByRole("heading").textContent).toBe(
      "Free trial: 3 days left",
    );
    expect(screen.getByText("Day 5 of 7")).toBeTruthy();
    expect(screen.getByRole("meter").getAttribute("aria-valuenow")).toBe("5");
    expect(screen.getByRole("button", { name: "Buy a license" })).toBeTruthy();
    expect(
      screen.getByRole("button", { name: "Activate" }).hasAttribute("disabled"),
    ).toBe(true);
    expect(core.size).toHaveBeenCalled();
  });

  // KD-288: the last day said "until the end of day 7", as if at midnight.
  it.each([
    [{ daysLeft: 7 }, "Free trial: 7 days left"],
    [
      { daysLeft: 1, ends: "tomorrow at 10:42" },
      "Free trial: ends tomorrow at 10:42",
    ],
    [
      { daysLeft: 1, ends: "today at 18:40" },
      "Free trial: ends today at 18:40",
    ],
    [{ daysLeft: 1, ends: null }, "Free trial: 1 day left"],
  ])("says when the trial ends: %o", (part, title) => {
    const view = { ...trial, ...part };
    render(<LicenseWindow core={fakeCore(view)} view={view} />);
    expect(screen.getByRole("heading").textContent).toBe(title);
    expect(document.body.textContent).not.toMatch(/end of day 7/);
  });

  it("asks for a word where a clock ended the trial too early", () => {
    const { unmount } = render(
      <LicenseWindow core={fakeCore(ended)} view={ended} />,
    );
    expect(screen.queryByText(/too early/)).toBeNull();
    unmount();
    const jumped = { ...ended, clockJumped: true };
    render(<LicenseWindow core={fakeCore(jumped)} view={jumped} />);
    expect(screen.getByRole("heading").textContent).toBe("Your 7 days are up");
    expect(screen.getByText("If that’s too early, write to us.")).toBeTruthy();
  });

  // KD-282: the end is held back while a game has the screen.
  it("doesn't say that the taskbar is back while the dock still runs", () => {
    const held = { ...ended, gated: false };
    render(<LicenseWindow core={fakeCore(held)} view={held} />);
    expect(screen.queryByText(/already back/)).toBeNull();
  });

  // KD-289: "When the dock starts", with the dock right there.
  it("is done after paying while the dock runs", async () => {
    const core = fakeCore(trial);
    render(<LicenseWindow core={core} view={trial} />);
    await activate("kd-7q4m-2xrt-9hcp-mw3b");
    expect(screen.getByRole("heading").textContent).toBe("You’re all set");
    expect(screen.getByText("Kaleo Dock is active on this PC.")).toBeTruthy();
    expect(screen.queryByText(/When the dock starts/)).toBeNull();
    expect(
      screen.queryByRole("button", { name: "Start Kaleo Dock" }),
    ).toBeNull();
    const button = screen.getByRole("button", { name: "Done" });
    expect(document.activeElement).toBe(button);
    fireEvent.click(button);
    expect(core.close).toHaveBeenCalledTimes(1);
    expect(core.startDock).not.toHaveBeenCalled();
  });

  it("activates a key and offers to start the dock", async () => {
    const core = fakeCore(ended);
    render(<LicenseWindow core={core} view={ended} />);
    expect(screen.getByRole("heading").textContent).toBe("Your 7 days are up");
    expect(
      screen.getByText(/Your Windows taskbar is already back/),
    ).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Enter license key" }));
    expect(screen.getByRole("heading").textContent).toBe(
      "Enter your license key",
    );
    await activate("kd-7q4m-2xrt-9hcp-mw3b");
    expect(core.activate).toHaveBeenCalledWith("kd-7q4m-2xrt-9hcp-mw3b");
    expect(screen.getByRole("heading").textContent).toBe("You’re all set");
    fireEvent.click(screen.getByRole("button", { name: "Start Kaleo Dock" }));
    expect(core.startDock).toHaveBeenCalledTimes(1);
  });

  it.each([
    [
      "wrongKey",
      "That key didn’t work. Check it against your email and try again.",
    ],
    [
      "deviceLimit",
      "This key is already active on 3 PCs. Release a PC in its Kaleo Dock Settings, then try again. If you don’t have that PC any more, write to us: support@kaleodock.com",
    ],
    [
      // The key that is saved here: it worked once.
      "unconfirmed",
      "We couldn’t confirm your key. It’s still saved on this PC, and Kaleo Dock asks again by itself.",
    ],
    [
      "offline",
      "Can’t reach the license server. Check your connection and try again.",
    ],
    ["busy", "The license server is busy. Try again in a minute."],
    [
      "revoked",
      "This key is no longer active. If you think that is wrong, write to us: support@kaleodock.com",
    ],
    ["refunded", "This key was refunded, so it no longer works."],
    [
      // The trial runs, and so does the dock.
      "clockWrong",
      "This PC’s clock is wrong. Set the date and time, and Kaleo Dock activates your key within an hour. Your trial goes on until then.",
    ],
    [
      "notSaved",
      "Kaleo Dock can’t save your license. Check that the disk isn’t full.",
    ],
  ] as const)("shows why a key wasn't taken: %s", async (outcome, text) => {
    const core = fakeCore(trial, outcome);
    render(<LicenseWindow core={core} view={trial} />);
    await activate("KD-2222-3333-4444-5555");
    expect(screen.getByRole("alert").textContent).toBe(text);
    const invalid = ["wrongKey", "revoked", "refunded", "deviceLimit"].includes(
      outcome,
    );
    expect(
      screen.getByLabelText("License key").getAttribute("aria-invalid"),
    ).toBe(String(invalid));
    // The key stays in the field to fix or try again.
    expect(screen.getByLabelText<HTMLInputElement>("License key").value).toBe(
      "KD-2222-3333-4444-5555",
    );
  });

  it("says that the dock starts by itself only while it is off", async () => {
    const off = { ...ended, gated: true };
    render(<LicenseWindow core={fakeCore(off, "clockWrong")} view={off} />);
    fireEvent.click(screen.getByRole("button", { name: "Enter license key" }));
    await activate("KD-2222-3333-4444-5555");
    expect(screen.getByRole("alert").textContent).toBe(
      "This PC’s clock is wrong. Set the date and time, then Kaleo Dock starts by itself.",
    );
  });

  it("keeps the key when the server doesn't confirm the release", async () => {
    render(
      <LicenseWindow
        core={fakeCore(licensed, "done", "unconfirmed")}
        view={licensed}
      />,
    );
    fireEvent.click(screen.getByRole("button", { name: "Release this PC" }));
    fireEvent.click(screen.getByRole("button", { name: "Release" }));
    await settle();
    expect(screen.getByRole("alert").textContent).toBe(
      "The license server didn’t confirm the release. Try again in a minute. Your key stays here.",
    );
  });

  it("doesn't blame the connection when the server is busy", async () => {
    render(
      <LicenseWindow
        core={fakeCore(licensed, "done", "busy")}
        view={licensed}
      />,
    );
    fireEvent.click(screen.getByRole("button", { name: "Release this PC" }));
    fireEvent.click(screen.getByRole("button", { name: "Release" }));
    await settle();
    expect(screen.getByRole("alert").textContent).toBe(
      "The license server is busy. Try again in a minute.",
    );
  });

  it("shows the held key and frees this PC", async () => {
    const core = fakeCore(licensed, "done", "offline");
    render(<LicenseWindow core={core} view={licensed} />);
    expect(screen.getByText("KD-7Q4M-••••-••••-MW3B")).toBeTruthy();
    expect(screen.getByText("On 2 of 3 PCs")).toBeTruthy();
    expect(
      screen.getByText(
        "Your key works on up to 3 PCs, with every future update.",
      ),
    ).toBeTruthy();
    expect(
      screen.getByText(
        "The license check sends only your key and an anonymous device ID.",
      ),
    ).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Release this PC" }));
    fireEvent.click(screen.getByRole("button", { name: "Release" }));
    await settle();
    expect(core.free).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("alert").textContent).toMatch(
      /Can’t reach the license server/,
    );
  });

  it("opens the buy page and support, and closes on the button and Escape", () => {
    const core = fakeCore(ended);
    render(<LicenseWindow core={core} view={ended} />);
    fireEvent.click(screen.getByRole("button", { name: "Buy a license" }));
    fireEvent.click(screen.getByRole("button", { name: "Contact support" }));
    expect(core.open.mock.calls).toEqual([["buy"], ["support"]]);
    fireEvent.click(screen.getByRole("button", { name: "Close" }));
    fireEvent.keyDown(window, { key: "Escape" });
    expect(core.close).toHaveBeenCalledTimes(2);
  });

  it("stays open after Buy, with the cursor in the key box", () => {
    for (const view of [trial, ended]) {
      const core = fakeCore(view);
      const { unmount } = render(<LicenseWindow core={core} view={view} />);
      const link = screen.getByRole("button", { name: "Buy a license" });
      link.focus();
      fireEvent.click(link);
      expect(core.open.mock.calls).toEqual([["buy"]]);
      expect(core.close).not.toHaveBeenCalled();
      expect(document.activeElement).toBe(screen.getByLabelText("License key"));
      unmount();
    }
  });

  it("keeps the cursor in the key box when the card itself is clicked", () => {
    const core = fakeCore(trial);
    render(<LicenseWindow core={core} view={trial} />);
    const field = screen.getByLabelText("License key");
    // What the browser would do unless told not to: take the focus away.
    expect(fireEvent.mouseDown(screen.getByRole("heading"))).toBe(false);
    expect(document.activeElement).toBe(field);
    expect(fireEvent.mouseDown(field)).toBe(true);
    const close = screen.getByRole("button", { name: "Close" });
    expect(fireEvent.mouseDown(close)).toBe(true);
  });

  it("puts the cursor in the key box when Kaleo Dock is started again", async () => {
    for (const view of [trial, ended]) {
      const core = fakeCore(view);
      const { unmount } = render(<LicenseWindow core={core} view={view} />);
      await settle();
      screen.getByRole("button", { name: "Contact support" }).focus();
      act(() => {
        core.onStartedAgain.mock.calls[0]?.[0]();
      });
      expect(document.activeElement).toBe(screen.getByLabelText("License key"));
      unmount();
    }
  });

  it("reads the view from the core when none is given", async () => {
    const core = fakeCore(trial);
    render(<LicenseWindow core={core} />);
    await settle();
    expect(screen.getByRole("heading").textContent).toBe(
      "Free trial: 3 days left",
    );
  });

  it("says at once when a key has a character keys never use", () => {
    const core = fakeCore(trial);
    render(<LicenseWindow core={core} view={trial} />);
    const field = screen.getByLabelText<HTMLInputElement>("License key");
    const button = screen.getByRole("button", { name: "Activate" });
    fireEvent.change(field, { target: { value: "KD-7Q4M" } });
    expect(screen.queryByRole("alert")).toBeNull();
    fireEvent.change(field, { target: { value: "KD-7Q4M-2XRT-9HCP-LW3B" } });
    expect(screen.getByRole("alert").textContent).toBe(MISREAD);
    expect(field.getAttribute("aria-invalid")).toBe("true");
    expect(button.hasAttribute("disabled")).toBe(true);
    fireEvent.click(button);
    expect(core.activate).not.toHaveBeenCalled();
    // Pasted in lower case, it is caught too.
    fireEvent.change(field, { target: { value: "kd 7q4m 2xrt 9hcp mw3o" } });
    expect(screen.getByRole("alert").textContent).toBe(MISREAD);
    // Fixed, the note goes and Activate comes back.
    fireEvent.change(field, { target: { value: "kd 7q4m 2xrt 9hcp mw3b" } });
    expect(screen.queryByRole("alert")).toBeNull();
    expect(field.getAttribute("aria-invalid")).toBe("false");
    expect(button.hasAttribute("disabled")).toBe(false);
  });

  // The words the site's guide quotes.
  it("says the key is on all its PCs after a refusal for too many", async () => {
    const full = { ...trial, devices: { used: 3, max: 3 } };
    const core = fakeCore(full, "deviceLimit");
    render(<LicenseWindow core={core} view={full} />);
    await activate("KD-2222-3333-4444-5555");
    expect(screen.getByRole("alert").textContent).toBe(
      "This key is already active on 3 PCs. Release a PC in its Kaleo Dock Settings, then try again. If you don’t have that PC any more, write to us: support@kaleodock.com",
    );
  });

  it("shows how many PCs the key is on after activation", async () => {
    const after = { ...ended, devices: { used: 2, max: 3 } };
    const core = fakeCore(after);
    render(<LicenseWindow core={core} view={after} />);
    fireEvent.click(screen.getByRole("button", { name: "Enter license key" }));
    await activate("KD-2222-3333-4444-5555");
    expect(screen.getByText("Your key is on 2 of 3 PCs.")).toBeTruthy();
  });

  it("shows what is left on the key once this PC is freed", () => {
    const freed = { ...trial, devices: { used: 1, max: 3 } };
    render(<LicenseWindow core={fakeCore(freed)} view={freed} />);
    expect(screen.getByText("Your key is on 1 of 3 PCs.")).toBeTruthy();
  });
});

describe("a saved key the site has to check", () => {
  const check: LicenseView = {
    ...licensed,
    standing: "check",
    max: 0,
    gated: true,
  };
  const title = () => screen.getByRole("heading").textContent;
  /** Never "the trial is over", never Buy, never retype the key. */
  const onlyWaits = () => {
    expect(screen.queryByText(/days are up/)).toBeNull();
    expect(screen.queryByRole("button", { name: /Buy/ })).toBeNull();
    expect(screen.queryByLabelText("License key")).toBeNull();
    expect(
      screen.getByRole("button", { name: "Contact support" }),
    ).toBeTruthy();
  };

  it("is checked", () => {
    render(<LicenseWindow core={fakeCore(check)} view={check} />);
    expect(title()).toBe("Checking your license");
    expect(screen.getByText("Key KD-7Q4M-••••-••••-MW3B")).toBeTruthy();
    onlyWaits();
  });

  it("asks to connect once when the server wasn't reached", () => {
    const away = { ...check, trouble: "offline" as const };
    render(<LicenseWindow core={fakeCore(away)} view={away} />);
    expect(title()).toBe("Connect once to check your license");
    // A wrong date can be why it can't connect.
    expect(
      screen.getByText(/Connect to the internet once and check this PC’s date/),
    ).toBeTruthy();
    onlyWaits();
  });

  // Tester round 2H: a game holds the end back (KD-282), the dock runs, and
  // the window said that the dock starts by itself.
  it.each([
    [null, "check", "Checking your license"],
    ["offline", "check", "Connect once to check your license"],
    ["clockWrong", "check", "This PC’s clock is wrong"],
    ["unconfirmed", "check", "We couldn’t confirm your key"],
    ["revoked", "ended", "This key is no longer active"],
  ] as const)(
    "says what happens while the dock still runs: %s",
    (trouble, standing, heading) => {
      const off = { ...check, standing, trouble };
      const { container, unmount } = render(
        <LicenseWindow core={fakeCore(off)} view={off} />,
      );
      expect(title()).toBe(heading);
      expect(container.textContent).toMatch(/starts? by itself/);
      expect(container.textContent).not.toMatch(/The dock stays/);
      unmount();

      const held = { ...off, gated: false };
      const still = render(<LicenseWindow core={fakeCore(held)} view={held} />);
      expect(title()).toBe(heading);
      expect(still.container.textContent).not.toMatch(/by itself/);
      expect(still.container.textContent).toMatch(
        /The dock stays until no app has the whole screen\. .*your Windows taskbar comes back until/,
      );
    },
  );

  it("says the PC's clock is wrong", () => {
    const ahead = { ...check, trouble: "clockWrong" as const };
    render(<LicenseWindow core={fakeCore(ahead)} view={ahead} />);
    expect(title()).toBe("This PC’s clock is wrong");
    expect(
      screen.getByText(
        "Set the date and time, then Kaleo Dock starts by itself.",
      ),
    ).toBeTruthy();
    onlyWaits();
  });

  it.each(["check", "licensed"] as const)(
    "says a license that can't be saved, and never that all is set: %s",
    (standing) => {
      const full = { ...check, standing, trouble: "notSaved" as const };
      render(<LicenseWindow core={fakeCore(full)} view={full} />);
      expect(title()).toBe("Kaleo Dock can’t save your license");
      expect(screen.getByText("Check that the disk isn’t full.")).toBeTruthy();
      onlyWaits();
    },
  );

  it("on 3 other PCs, takes another key or tries again", async () => {
    const full = {
      ...check,
      trouble: "deviceLimit" as const,
      devices: { used: 3, max: 3 },
    };
    const core = fakeCore(full);
    render(<LicenseWindow core={core} view={full} />);
    expect(title()).toBe("Your key is on 3 other PCs");
    expect(screen.queryByText(/Connect once/)).toBeNull();
    const again = screen.getByRole("button", { name: "Try again" });
    again.focus();
    fireEvent.click(again);
    // At work it takes no second press, and keeps the keyboard's focus.
    expect(again.textContent).toBe("Trying");
    expect(again.getAttribute("aria-disabled")).toBe("true");
    fireEvent.click(again);
    expect(document.activeElement).toBe(again);
    await settle();
    expect(core.check).toHaveBeenCalledTimes(1);
    expect(again.textContent).toBe("Try again");
    expect(document.activeElement).toBe(again);
    await activate("KD-2222-3333-4444-5555");
    expect(core.activate).toHaveBeenCalledWith("KD-2222-3333-4444-5555");
  });
});

/** Nothing that sells, and nothing that says a trial ended. */
function neverSells() {
  expect(document.body.textContent).not.toMatch(
    /Buy|buy|refund after|7 days are up/,
  );
}

describe("a key the site doesn't know any more", () => {
  const lost = {
    ...licensed,
    standing: "check" as const,
    gated: true,
    trouble: "unconfirmed" as const,
  };

  it("couldn't be confirmed: the key stays, with Try again and where to write", async () => {
    const core = fakeCore(lost);
    render(<LicenseWindow core={core} view={lost} />);
    expect(screen.getByRole("heading").textContent).toBe(
      "We couldn’t confirm your key",
    );
    expect(screen.getByText("Key KD-7Q4M-••••-••••-MW3B")).toBeTruthy();
    expect(screen.getByText("support@kaleodock.com")).toBeTruthy();
    neverSells();
    fireEvent.click(screen.getByRole("button", { name: "Contact support" }));
    expect(core.open).toHaveBeenCalledWith("support");
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    await settle();
    expect(core.check).toHaveBeenCalledTimes(1);
  });

  it("takes another key, from support for one", async () => {
    const core = fakeCore(lost);
    render(<LicenseWindow core={core} view={lost} />);
    expect(screen.queryByLabelText("License key")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Enter another key" }));
    expect(document.activeElement).toBe(screen.getByLabelText("License key"));
    expect(screen.getByRole("button", { name: "Try again" })).toBeTruthy();
    neverSells();
    await activate("KD-2222-3333-4444-5555");
    expect(core.activate).toHaveBeenCalledWith("KD-2222-3333-4444-5555");
    expect(screen.getByRole("heading").textContent).toBe("You’re all set");
  });

  it("says so in the trial, and sells nothing", () => {
    const view = { ...trial, paid: true, trouble: "unconfirmed" as const };
    render(<LicenseWindow core={fakeCore(view)} view={view} />);
    expect(screen.getByRole("alert").textContent).toBe(
      "We couldn’t confirm your key. It’s still saved on this PC, and Kaleo Dock asks again by itself.",
    );
    neverSells();
  });
});

describe.each([
  [
    "takenOff",
    "This PC was taken off your license",
    "Enter your license key to use Kaleo Dock here again.",
  ],
  [
    "refunded",
    "Your license was refunded",
    "Its key no longer works. Enter another key to use Kaleo Dock here.",
  ],
  [
    "released",
    "You released this PC",
    "Its spot on your key is free. Enter a license key to use Kaleo Dock here again.",
  ],
] as const)("a key that is gone: %s", (trouble, off, text) => {
  it("asks for a key, never that the 7 days are up, and sells nothing", () => {
    const view = { ...ended, paid: true, trouble };
    render(<LicenseWindow core={fakeCore(view)} view={view} />);
    expect(screen.getByRole("heading").textContent).toBe(off);
    expect(screen.getByText(text)).toBeTruthy();
    expect(document.activeElement).toBe(screen.getByLabelText("License key"));
    neverSells();
  });

  it("says so in the trial too, until a key is tried", async () => {
    const view = { ...trial, paid: true, trouble };
    render(<LicenseWindow core={fakeCore(view, "wrongKey")} view={view} />);
    expect(screen.getByRole("alert").textContent).toBe(`${off}. ${text}`);
    neverSells();
    expect(
      screen.getByLabelText("License key").getAttribute("aria-invalid"),
    ).toBe("false");
    await activate("KD-2222-3333-4444-5555");
    expect(screen.getByRole("alert").textContent).toMatch(
      /That key didn’t work/,
    );
  });
});

describe("a key the site turned off", () => {
  const off = {
    ...ended,
    gated: true,
    paid: true,
    trouble: "revoked" as const,
    keyHint: "KD-7Q4M-••••-••••-MW3B",
  };

  it("says so and where to write, never of a refund, and sells nothing", async () => {
    const core = fakeCore(off);
    render(<LicenseWindow core={core} view={off} />);
    expect(screen.getByRole("heading").textContent).toBe(
      "This key is no longer active",
    );
    expect(
      screen.getByText("support@kaleodock.com").closest("p")?.textContent,
    ).toBe("If you think that is wrong, write to us: support@kaleodock.com");
    expect(screen.getByText("Key KD-7Q4M-••••-••••-MW3B")).toBeTruthy();
    expect(screen.queryByText(/refund/i)).toBeNull();
    neverSells();
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    await settle();
    expect(core.check).toHaveBeenCalledTimes(1);
  });

  it("takes another key", async () => {
    const core = fakeCore(off);
    render(<LicenseWindow core={core} view={off} />);
    fireEvent.click(screen.getByRole("button", { name: "Enter another key" }));
    await activate("KD-2222-3333-4444-5555");
    expect(core.activate).toHaveBeenCalledWith("KD-2222-3333-4444-5555");
    expect(screen.getByRole("heading").textContent).toBe("You’re all set");
  });

  it("promises nothing for a key an earlier version forgot", () => {
    const view = { ...off, keyHint: null };
    render(<LicenseWindow core={fakeCore(view)} view={view} />);
    expect(screen.getByRole("heading").textContent).toBe(
      "This key is no longer active",
    );
    expect(screen.getByLabelText("License key")).toBeTruthy();
    expect(screen.queryByText(/starts by itself/)).toBeNull();
    expect(screen.queryByRole("button", { name: "Try again" })).toBeNull();
  });

  it("says so in the trial, with the field ready for another key", () => {
    const view = { ...trial, paid: true, trouble: "revoked" as const };
    render(<LicenseWindow core={fakeCore(view)} view={view} />);
    expect(screen.getByRole("alert").textContent).toBe(
      "This key is no longer active. If you think that is wrong, write to us: support@kaleodock.com",
    );
    expect(
      screen.getByLabelText("License key").getAttribute("aria-invalid"),
    ).toBe("false");
    neverSells();
  });
});

describe("a license that can't be read", () => {
  const title = "Kaleo Dock can’t read your license on this PC";

  it.each([
    ["with the dock running", trial],
    ["after the 7 days in memory", ended],
  ])("asks for the key, %s", async (_, base) => {
    const view = {
      ...base,
      paid: true,
      trouble: "unreadable" as const,
    };
    const core = fakeCore(view);
    render(<LicenseWindow core={core} view={view} />);
    expect(screen.getByRole("heading").textContent).toBe(title);
    expect(
      screen.getByText("Enter your license key to save it again."),
    ).toBeTruthy();
    expect(screen.queryByText(/Day \d of 7|7 days are up/)).toBeNull();
    expect(document.activeElement).toBe(screen.getByLabelText("License key"));
    neverSells();
    await activate("KD-2222-3333-4444-5555");
    expect(screen.getByRole("heading").textContent).toBe("You’re all set");
  });

  it("says why a typed key didn't work", async () => {
    const view = { ...trial, trouble: "unreadable" as const };
    render(<LicenseWindow core={fakeCore(view, "wrongKey")} view={view} />);
    await activate("KD-2222-3333-4444-5555");
    expect(screen.getByRole("heading").textContent).toBe(title);
    expect(screen.getByRole("alert").textContent).toMatch(
      /That key didn’t work/,
    );
  });
});

it("keeps the key field in view where the middle scrolls", () => {
  const seen = vi.spyOn(Element.prototype, "scrollIntoView");
  render(<LicenseWindow core={fakeCore(trial)} view={trial} />);
  const field = screen.getByLabelText("License key");
  expect(document.activeElement).toBe(field);
  expect(seen.mock.contexts).toContain(field.parentElement);
  seen.mockRestore();
});

it("names no price anywhere in the app", () => {
  const sources = import.meta.glob<string>(
    ["../**/*.tsx", "!../**/*.test.tsx"],
    { query: "?raw", import: "default", eager: true },
  );
  expect(Object.keys(sources).length).toBeGreaterThan(50);
  const priced = Object.entries(sources)
    .filter(([, text]) => /\$\s?\d+\.\d\d/.test(text))
    .map(([path]) => path);
  expect(priced).toEqual([]);
});

describe("key characters", () => {
  it.each([
    ["KD-7Q4M-2XRT-9HCP-MW3B", false],
    ["kd-7q4m-2xrt-9hcp-mw3b", false],
    ["KD", false],
    ["kd-", false],
    ["", false],
    ["23456789ABCDEFGHJKMNPQRSTVWXYZ", false],
    ["KD-7Q4M-2XRT-9HCP-MW30", true],
    ["KD-7Q4M-2XRT-9HCP-MW31", true],
    ["KD-7Q4M-2XRT-9HCP-MW3I", true],
    ["kd-7q4m-2xrt-9hcp-mw3l", true],
    ["KD-7Q4M-2XRT-9HCP-MW3O", true],
    ["KD-7Q4M-2XRT-9HCP-MW3u", true],
    ["KL-7Q4M", true],
    ["KD\u20137Q4M\u20132XRT", false],
    // KD-169: marks nobody sees, and full-width letters.
    ["\u200eKD\u200b-7Q4M\ufeff-2XRT\u00ad", false],
    ["\uff2b\uff24\uff0d\uff17\uff31\uff14\uff2d", false],
    ["\uff2b\uff24\uff0d\uff17\uff31\uff14\uff2f", true],
    ["\u200bKD-7Q4M-2XRT-9HCP-MW3\uff10", true],
  ] as const)("%s has one keys never use: %s", (text, misread) => {
    expect(misreadKey(text)).toBe(misread);
  });

  it("takes a pasted key whole, with a mark behind every character", async () => {
    const pasted = "KD-7Q4M-2XRT-9HCP-MW3B".replace(/./g, "$&\u200b");
    const core = fakeCore(trial);
    render(<LicenseWindow core={core} view={trial} />);
    const field = screen.getByLabelText<HTMLInputElement>("License key");
    // A browser cuts what is pasted at the field's length.
    expect(field.maxLength).toBeGreaterThanOrEqual(pasted.length);
    await activate(pasted);
    expect(core.activate).toHaveBeenCalledWith(pasted);
  });

  it("counts PCs", () => {
    expect(pcs({ used: 1, max: 3 })).toBe("1 of 3 PCs");
  });
});

describe("the window's foot", () => {
  it("has its links in one colour, the ended trial's too (KD-260)", async () => {
    const { readFileSync } = await import("node:fs");
    const css = readFileSync("src/license/license.css", "utf8").replace(
      /\/\*[\s\S]*?\*\//g,
      "",
    );
    // The text colour, not background-color (KD-276).
    const links = [
      ...css.matchAll(/([^{}]*\.kd-lic-link[^{}]*)\{([^{}]*)\}/g),
    ].filter((rule) => /(^|\s)color:/.test(rule[2] ?? ""));
    expect(
      links.map((rule) => [
        rule[1]?.trim(),
        /(?:^|\s)color: ([^;]+)/.exec(rule[2] ?? "")?.[1],
      ]),
    ).toEqual([[".kd-lic-link", "var(--kd-accent-text)"]]);
  });
});
