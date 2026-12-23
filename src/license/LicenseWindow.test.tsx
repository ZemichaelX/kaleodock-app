import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { ActivateOutcome, LicenseView } from "../ipc/bindings";
import {
  LicenseWindow,
  MISREAD,
  misreadKey,
  pcs,
} from "./LicenseWindow";
import type { LicenseCore } from "./LicenseWindow";

const trial: LicenseView = {
  standing: "trial",
  day: 5,
  daysLeft: 2,
  keyHint: null,
  max: 0,
  devices: null,
  gated: false,
  unreached: false,
};
const ended: LicenseView = {
  ...trial,
  standing: "ended",
  day: 7,
  daysLeft: 0,
  gated: true,
  unreached: false,
};
const licensed: LicenseView = {
  standing: "licensed",
  day: 0,
  daysLeft: 0,
  keyHint: "KD-7Q4M-••••-••••-MW3B",
  max: 3,
  devices: { used: 2, max: 3 },
  gated: false,
  unreached: false,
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
  it("has the cursor in the key box as soon as the box shows", () => {
    const { unmount } = render(
      <LicenseWindow core={fakeCore(trial)} view={trial} />,
    );
    expect(document.activeElement).toBe(screen.getByLabelText("License key"));
    unmount();

    // The trial over: the box comes with "Enter key", and so does the cursor.
    render(<LicenseWindow core={fakeCore(ended)} view={ended} />);
    expect(document.activeElement).toBe(document.body);
    fireEvent.click(screen.getByRole("button", { name: "Enter key" }));
    expect(document.activeElement).toBe(screen.getByLabelText("License key"));
  });

  it("shows the trial's days, the meter and the key field", () => {
    const core = fakeCore(trial);
    render(<LicenseWindow core={core} view={trial} />);
    expect(screen.getByRole("heading").textContent).toBe(
      "Free trial: 2 days left",
    );
    expect(screen.getByText("Day 5 of 7")).toBeTruthy();
    expect(screen.getByRole("meter").getAttribute("aria-valuenow")).toBe("5");
    expect(screen.getByRole("button", { name: "Buy a license" })).toBeTruthy();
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
      "This key is already active on 3 PCs. Remove a PC in Kaleo Dock settings on one of them, or contact support.",
    ],
    [
      "offline",
      "Can’t reach the license server. Check your connection and try again. Your key stays here.",
    ],
  ] as const)("shows why a key was refused: %s", async (outcome, text) => {
    const core = fakeCore(trial, outcome);
    render(<LicenseWindow core={core} view={trial} />);
    await activate("KD-2222-3333-4444-5555");
    expect(screen.getByRole("alert").textContent).toBe(text);
    const invalid = outcome !== "offline";
    expect(
      screen.getByLabelText("License key").getAttribute("aria-invalid"),
    ).toBe(String(invalid));
    // The key stays in the field to fix or try again.
    expect(screen.getByLabelText<HTMLInputElement>("License key").value).toBe(
      "KD-2222-3333-4444-5555",
    );
  });

  it("shows the held key and frees this PC", async () => {
    const core = fakeCore(licensed, "done", false);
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
    fireEvent.click(screen.getByRole("button", { name: "Buy a license" }));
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

  it("shows how many PCs the key is on after a refusal for too many", async () => {
    const full = { ...trial, devices: { used: 3, max: 3 } };
    const core = fakeCore(full, "deviceLimit");
    render(<LicenseWindow core={core} view={full} />);
    await activate("KD-2222-3333-4444-5555");
    expect(screen.getByRole("alert").textContent).toBe(
      "This key is already active on 3 of 3 PCs. Remove a PC in Kaleo Dock settings on one of them, or contact support.",
    );
  });

  it("shows how many PCs the key is on after activation", async () => {
    const after = { ...ended, devices: { used: 2, max: 3 } };
    const core = fakeCore(after);
    render(<LicenseWindow core={core} view={after} />);
    fireEvent.click(screen.getByRole("button", { name: "Enter key" }));
    await activate("KD-2222-3333-4444-5555");
    expect(screen.getByText("Your key is on 2 of 3 PCs.")).toBeTruthy();
  });

  it("shows what is left on the key once this PC is freed", () => {
    const freed = { ...trial, devices: { used: 1, max: 3 } };
    render(<LicenseWindow core={fakeCore(freed)} view={freed} />);
    expect(screen.getByText("Your key is on 1 of 3 PCs.")).toBeTruthy();
  });
});

describe("a saved key whose token ran out", () => {
  const check: LicenseView = {
    ...licensed,
    standing: "check",
    max: 0,
    gated: true,
  };

  it("is checked, never called the trial's end, with no Buy and no key box", () => {
    render(<LicenseWindow core={fakeCore(check)} view={check} />);
    expect(screen.getByRole("heading").textContent).toBe(
      "Checking your license",
    );
    expect(screen.getByText("Key KD-7Q4M-••••-••••-MW3B")).toBeTruthy();
    expect(screen.queryByText(/days are up/)).toBeNull();
    expect(screen.queryByRole("button", { name: /Buy/ })).toBeNull();
    expect(screen.queryByLabelText("License key")).toBeNull();
    expect(screen.getByRole("button", { name: "Contact support" })).toBeTruthy();
  });

  it("asks to connect once when the server wasn't reached", () => {
    const away = { ...check, unreached: true };
    render(<LicenseWindow core={fakeCore(away)} view={away} />);
    expect(screen.getByRole("heading").textContent).toBe(
      "Connect once to check your license",
    );
    expect(screen.queryByRole("button", { name: /Buy/ })).toBeNull();
  });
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
  ] as const)("%s has one keys never use: %s", (text, misread) => {
    expect(misreadKey(text)).toBe(misread);
  });

  it("counts PCs", () => {
    expect(pcs({ used: 1, max: 3 })).toBe("1 of 3 PCs");
  });
});
