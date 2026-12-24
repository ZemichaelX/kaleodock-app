import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { minutesOf } from "../settings/TimeRow";
import { MomentsPage } from "./MomentsPage";
import {
  clockOf,
  clockWords,
  DEFAULT_SWITCHES,
  SmartMoments,
} from "./SmartMoments";

describe("the Smart moments rows", () => {
  it("starts with every switch off", () => {
    render(
      <SmartMoments value={DEFAULT_SWITCHES} calendar onChange={vi.fn()} />,
    );
    const switches = screen.getAllByRole("switch");
    expect(switches).toEqual(
      ["Focus when a meeting starts", "Pause music when a call starts", "Quiet hours"].map((name) => screen.getByRole("switch", { name })),
    );
    expect(
      switches.every((each) => each.getAttribute("aria-checked") === "false"),
    ).toBe(true);
  });

  it("each switch changes only its own moment", () => {
    const onChange = vi.fn();
    render(
      <SmartMoments value={DEFAULT_SWITCHES} calendar onChange={onChange} />,
    );
    fireEvent.click(
      screen.getByRole("switch", { name: "Focus when a meeting starts" }),
    );
    expect(onChange).toHaveBeenLastCalledWith({
      ...DEFAULT_SWITCHES,
      meetingFocus: true,
    });
    fireEvent.click(
      screen.getByRole("switch", { name: "Pause music when a call starts" }),
    );
    expect(onChange).toHaveBeenLastCalledWith({
      ...DEFAULT_SWITCHES,
      pauseOnCall: true,
    });
    fireEvent.click(screen.getByRole("switch", { name: "Quiet hours" }));
    expect(onChange).toHaveBeenLastCalledWith({
      ...DEFAULT_SWITCHES,
      quietHours: true,
    });
  });

  it("turns a switch that is on off again", () => {
    const onChange = vi.fn();
    render(
      <SmartMoments
        value={{ ...DEFAULT_SWITCHES, quietHours: true }}
        calendar
        onChange={onChange}
      />,
    );
    const quiet = screen.getByRole("switch", { name: "Quiet hours" });
    expect(quiet.getAttribute("aria-checked")).toBe("true");
    fireEvent.click(quiet);
    expect(onChange).toHaveBeenLastCalledWith(DEFAULT_SWITCHES);
  });

  it("says where a meeting comes from, or that it needs a calendar", () => {
    const { rerender } = render(
      <SmartMoments value={DEFAULT_SWITCHES} calendar onChange={vi.fn()} />,
    );
    expect(screen.getByText(/Reads the calendar of your Next event widget\./)).toBeTruthy();
    rerender(
      <SmartMoments
        value={DEFAULT_SWITCHES}
        calendar={false}
        onChange={vi.fn()}
      />,
    );
    expect(
      screen.getByText(/Needs a calendar: add one in the Next event widget\./),
    ).toBeTruthy();
  });

  // KD-187: Narrator said the switch's name and nothing of what it does.
  it("each switch is read with its sentence, and with what it needs", () => {
    const said = () =>
      screen.getAllByRole("switch").map((one) =>
        (one.getAttribute("aria-describedby") ?? "")
          .split(" ")
          .map((id) => document.getElementById(id)?.textContent ?? "?")
          .join(" | "),
      );
    const { rerender } = render(<SmartMoments value={DEFAULT_SWITCHES} calendar={false} onChange={vi.fn()} />);
    expect(said()[0]).toBe(
      "Turns on Do not disturb for the length of the event, then turns it off. Needs a calendar: add one in the Next event widget.",
    );
    expect(said()[1]).toContain("Pauses the player in the Island");
    expect(said()[2]?.length).toBeGreaterThan(20);
    rerender(<SmartMoments value={DEFAULT_SWITCHES} calendar onChange={vi.fn()} />);
    expect(said()[0]).toContain("Reads the calendar of your Next event widget.");
  });

  // KD-234: a card inside a card, 520 px of the page's 680.
  it("is built of the rows every page of Settings has", () => {
    const { container } = render(<SmartMoments value={DEFAULT_SWITCHES} calendar onChange={vi.fn()} />);
    expect(container.querySelectorAll(".kd-set-rows > .kd-set-row")).toHaveLength(6);
    expect([...container.children].map((one) => one.className)).toEqual(["kd-set-rows", "kd-set-private"]);
  });

  it("the two that are not built yet say so and have no switch", () => {
    render(
      <SmartMoments value={DEFAULT_SWITCHES} calendar onChange={vi.fn()} />,
    );
    expect(screen.getAllByText("Coming soon")).toHaveLength(2);
    expect(screen.getAllByRole("switch")).toHaveLength(3);
    expect(screen.getByText("Warn before an AI limit runs out")).toBeTruthy();
    expect(
      screen.getByText("Remind before a subscription renews"),
    ).toBeTruthy();
  });

  it("quiet hours show their times, and a time is kept when its field is left", () => {
    const onChange = vi.fn();
    render(
      <SmartMoments value={DEFAULT_SWITCHES} calendar onChange={onChange} />,
    );
    const start = screen.getByLabelText("Quiet hours start");
    fireEvent.change(start, { target: { value: "23:30" } });
    fireEvent.blur(start);
    expect(onChange).toHaveBeenLastCalledWith({
      ...DEFAULT_SWITCHES,
      quietFrom: 23 * 60 + 30,
    });
    const end = screen.getByLabelText("Quiet hours end");
    fireEvent.change(end, { target: { value: "06:15" } });
    fireEvent.blur(end);
    expect(onChange).toHaveBeenLastCalledWith({
      ...DEFAULT_SWITCHES,
      quietTo: 6 * 60 + 15,
    });
    // What is not a time changes nothing.
    onChange.mockClear();
    fireEvent.change(end, { target: { value: "" } });
    fireEvent.blur(end);
    expect(onChange).not.toHaveBeenCalled();
  });

  it("a time is not kept at every key: typing 11 PM passes through 1 PM (KD-107)", () => {
    const onChange = vi.fn();
    render(
      <SmartMoments value={DEFAULT_SWITCHES} calendar onChange={onChange} />,
    );
    const start = screen.getByLabelText("Quiet hours start");
    // The field's value as the keys come: 1, then 11, then PM.
    fireEvent.change(start, { target: { value: "13:00" } });
    fireEvent.change(start, { target: { value: "23:00" } });
    expect(onChange).not.toHaveBeenCalled();
    // Enter keeps what is typed, once.
    fireEvent.keyDown(start, { key: "Enter" });
    expect(onChange.mock.calls).toEqual([
      [{ ...DEFAULT_SWITCHES, quietFrom: 23 * 60 }],
    ]);
  });

  it("a field left as it was keeps nothing", () => {
    const onChange = vi.fn();
    render(
      <SmartMoments value={DEFAULT_SWITCHES} calendar onChange={onChange} />,
    );
    const start = screen.getByLabelText("Quiet hours start");
    fireEvent.blur(start);
    fireEvent.keyDown(start, { key: "Enter" });
    expect(onChange).not.toHaveBeenCalled();
  });

  it("says the hours the way the PC's clock does (KD-111)", () => {
    const { rerender } = render(
      <SmartMoments value={DEFAULT_SWITCHES} calendar hour12 onChange={vi.fn()} />,
    );
    expect(screen.getByText("No notifications from 10:00 PM to 7:00 AM. Everything waits in the list.")).toBeTruthy();
    rerender(
      <SmartMoments value={DEFAULT_SWITCHES} calendar hour12={false} onChange={vi.fn()} />,
    );
    expect(screen.getByText("No notifications from 22:00 to 07:00. Everything waits in the list.")).toBeTruthy();
  });

  it("says it runs on this PC, and that Kaleo puts back what it turned on", () => {
    render(
      <SmartMoments value={DEFAULT_SWITCHES} calendar onChange={vi.fn()} />,
    );
    expect(
      screen.getByText(
        /All of it runs on this PC\. Nothing is sent anywhere\./,
      ),
    ).toBeTruthy();
    expect(screen.getByText(/unless you have switched it since/)).toBeTruthy();
  });
});

describe("quiet hours' times", () => {
  it("reads minutes as a clock and back", () => {
    expect(clockWords(1320, true)).toBe("10:00 PM");
    expect(clockWords(0, true)).toBe("12:00 AM");
    expect(clockWords(12 * 60 + 5, true)).toBe("12:05 PM");
    expect(clockWords(1320, false)).toBe("22:00");
    expect(clockOf(1320)).toBe("22:00");
    expect(clockOf(420)).toBe("07:00");
    expect(clockOf(0)).toBe("00:00");
    expect(clockOf(1440)).toBe("00:00");
    expect(minutesOf("22:00")).toBe(1320);
    expect(minutesOf("noon")).toBeNull();
  });
});

describe("the Smart moments page", () => {
  const saved = { ...DEFAULT_SWITCHES, quietHours: true };

  it("shows what is saved and saves each change at once", async () => {
    const save = vi.fn();
    const moments = {
      read: () => Promise.resolve({ switches: saved, calendar: true }),
      save,
    };
    render(<MomentsPage moments={moments} />);
    const quiet = await screen.findByRole("switch", {
      name: "Quiet hours",
      checked: true,
    });
    expect(screen.getByText(/Reads the calendar of your Next event widget/)).toBeTruthy();
    fireEvent.click(
      screen.getByRole("switch", { name: "Focus when a meeting starts" }),
    );
    expect(save).toHaveBeenLastCalledWith({ ...saved, meetingFocus: true });
    fireEvent.click(quiet);
    expect(save).toHaveBeenLastCalledWith({
      ...saved,
      meetingFocus: true,
      quietHours: false,
    });
  });

  it("has its name once, as the page's heading", async () => {
    const moments = {
      read: () => Promise.resolve({ switches: saved, calendar: true }),
      save: vi.fn(),
    };
    render(<MomentsPage moments={moments} />);
    await screen.findByRole("switch", { name: "Quiet hours", checked: true });
    expect(screen.getAllByRole("heading").map((one) => one.textContent)).toEqual(["Smart moments"]);
  });

  it("marks what is not built yet with an hourglass and the words", () => {
    const moments = {
      read: () => new Promise<never>(() => undefined),
      save: vi.fn(),
    };
    render(<MomentsPage moments={moments} />);
    const soon = screen.getAllByText("Coming soon");
    expect(soon).toHaveLength(2);
    for (const chip of soon) {
      const icon = chip.querySelector("svg[data-icon='hourglass']");
      expect(icon?.getAttribute("width")).toBe("12");
      // Drawn for the eye only: the words say it.
      expect(icon?.getAttribute("aria-hidden")).toBe("true");
    }
  });

  it("takes no change before the saved switches are read", () => {
    const save = vi.fn();
    // Never answers: a click must not write "all off" over what is saved.
    const moments = { read: () => new Promise<never>(() => undefined), save };
    render(<MomentsPage moments={moments} />);
    fireEvent.click(screen.getByRole("switch", { name: "Quiet hours" }));
    expect(save).not.toHaveBeenCalled();
    expect(
      screen
        .getByRole("switch", { name: "Quiet hours" })
        .getAttribute("aria-checked"),
    ).toBe("false");
  });
  it("says the hours the way the PC's clock does, as the core tells it (KD-111)", async () => {
    const moments = {
      read: () => Promise.resolve({ switches: DEFAULT_SWITCHES, calendar: true, hour12: true }),
      save: vi.fn(),
    };
    render(<MomentsPage moments={moments} />);
    expect(
      await screen.findByText("No notifications from 10:00 PM to 7:00 AM. Everything waits in the list."),
    ).toBeTruthy();
  });

});
