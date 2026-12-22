import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { ActivateOutcome, LicenseView } from "../ipc/bindings";
import { LicenseWindow, PRICE } from "./LicenseWindow";
import type { LicenseCore } from "./LicenseWindow";

const trial: LicenseView = {
  standing: "trial",
  day: 5,
  daysLeft: 2,
  keyHint: null,
  max: 0,
  gated: false,
};
const ended: LicenseView = {
  ...trial,
  standing: "ended",
  day: 7,
  daysLeft: 0,
  gated: true,
};
const licensed: LicenseView = {
  standing: "licensed",
  day: 0,
  daysLeft: 0,
  keyHint: "KD-7Q4M-••••-••••-LW3B",
  max: 3,
  gated: false,
};

function fakeCore(
  view: LicenseView,
  outcome: ActivateOutcome = "done",
  freed = true,
) {
  return {
    read: vi.fn(() => Promise.resolve(view)),
    listen: vi.fn(() => Promise.resolve(() => undefined)),
    activate: vi.fn(() => Promise.resolve(outcome)),
    free: vi.fn(() => Promise.resolve(freed)),
    size: vi.fn(),
    close: vi.fn(),
    startDock: vi.fn(),
    open: vi.fn(),
  } satisfies LicenseCore;
}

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
  it("shows the trial's days, the meter and the key field", () => {
    const core = fakeCore(trial);
    render(<LicenseWindow core={core} view={trial} />);
    expect(screen.getByRole("heading").textContent).toBe(
      "Free trial: 2 days left",
    );
    expect(screen.getByText("Day 5 of 7")).toBeTruthy();
    expect(screen.getByRole("meter").getAttribute("aria-valuenow")).toBe("5");
    expect(screen.getByRole("button", { name: `Buy, ${PRICE}` })).toBeTruthy();
    expect(
      screen.getByRole("button", { name: "Activate" }).hasAttribute("disabled"),
    ).toBe(true);
    expect(core.size).toHaveBeenCalled();
  });

  it("says when it is the trial's last day", () => {
    const last = { ...trial, day: 7, daysLeft: 0 };
    render(<LicenseWindow core={fakeCore(last)} view={last} />);
    expect(screen.getByRole("heading").textContent).toBe(
      "Free trial: last day",
    );
  });

  it("activates a key and offers to start the dock", async () => {
    const core = fakeCore(ended);
    render(<LicenseWindow core={core} view={ended} />);
    expect(screen.getByRole("heading").textContent).toBe("Your 7 days are up");
    expect(
      screen.getByText(/Your Windows taskbar is already back/),
    ).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Enter key" }));
    expect(screen.getByRole("heading").textContent).toBe(
      "Enter your license key",
    );
    await activate("kd-7q4m-2xrt-9hcp-lw3b");
    expect(core.activate).toHaveBeenCalledWith("kd-7q4m-2xrt-9hcp-lw3b");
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
      "This key is already active on 3 PCs. Remove a PC in Kaleo Dock settings on one of them, or contact support.",
    ],
    [
      "offline",
      "Can’t reach the license server. Check your connection and try again. Your key stays here.",
    ],
  ] as const)("shows why a key was refused: %s", async (outcome, text) => {
    const core = fakeCore(trial, outcome);
    render(<LicenseWindow core={core} view={trial} />);
    await activate("KD-0000-0000-0000-0000");
    expect(screen.getByRole("alert").textContent).toBe(text);
    const invalid = outcome !== "offline";
    expect(
      screen.getByLabelText("License key").getAttribute("aria-invalid"),
    ).toBe(String(invalid));
    // The key stays in the field to fix or try again.
    expect(screen.getByLabelText<HTMLInputElement>("License key").value).toBe(
      "KD-0000-0000-0000-0000",
    );
  });

  it("shows the held key and frees this PC", async () => {
    const core = fakeCore(licensed, "done", false);
    render(<LicenseWindow core={core} view={licensed} />);
    expect(screen.getByText("KD-7Q4M-••••-••••-LW3B")).toBeTruthy();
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
    fireEvent.click(screen.getByRole("button", { name: "Free this PC" }));
    await settle();
    expect(core.free).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("alert").textContent).toMatch(
      /Can’t reach the license server/,
    );
  });

  it("opens the buy page and support, and closes on the button and Escape", () => {
    const core = fakeCore(ended);
    render(<LicenseWindow core={core} view={ended} />);
    fireEvent.click(screen.getByRole("button", { name: `Buy, ${PRICE}` }));
    fireEvent.click(screen.getByRole("button", { name: "Contact support" }));
    expect(core.open.mock.calls).toEqual([["buy"], ["support"]]);
    fireEvent.click(screen.getByRole("button", { name: "Close" }));
    fireEvent.keyDown(window, { key: "Escape" });
    expect(core.close).toHaveBeenCalledTimes(2);
  });

  it("reads the view from the core when none is given", async () => {
    const core = fakeCore(trial);
    render(<LicenseWindow core={core} />);
    await settle();
    expect(screen.getByRole("heading").textContent).toBe(
      "Free trial: 2 days left",
    );
  });
});
