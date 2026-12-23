import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { MomentsPage } from "./MomentsPage";
import {
  clockOf,
  DEFAULT_SWITCHES,
  minutesOf,
  SmartMoments,
} from "./SmartMoments";

describe("the Smart moments card", () => {
  it("starts with every switch off", () => {
    render(
      <SmartMoments value={DEFAULT_SWITCHES} calendar onChange={vi.fn()} />,
    );
    const switches = screen.getAllByRole("switch");
    expect(switches.map((each) => each.getAttribute("aria-label"))).toEqual([
      "Focus when a meeting starts",
      "Pause music when a call starts",
      "Quiet hours",
    ]);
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
    expect(screen.getByText("From your calendar")).toBeTruthy();
    rerender(
      <SmartMoments
        value={DEFAULT_SWITCHES}
        calendar={false}
        onChange={vi.fn()}
      />,
    );
    expect(
      screen.getByText("Needs a calendar: add one in the Next event widget"),
    ).toBeTruthy();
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

  it("quiet hours show their times, and the times can be changed", () => {
    const onChange = vi.fn();
    render(
      <SmartMoments value={DEFAULT_SWITCHES} calendar onChange={onChange} />,
    );
    fireEvent.click(
      screen.getByRole("button", {
        name: "Quiet hours, 22:00 to 07:00. Change",
      }),
    );
    fireEvent.change(screen.getByLabelText("Quiet hours start"), {
      target: { value: "23:30" },
    });
    expect(onChange).toHaveBeenLastCalledWith({
      ...DEFAULT_SWITCHES,
      quietFrom: 23 * 60 + 30,
    });
    fireEvent.change(screen.getByLabelText("Quiet hours end"), {
      target: { value: "06:15" },
    });
    expect(onChange).toHaveBeenLastCalledWith({
      ...DEFAULT_SWITCHES,
      quietTo: 6 * 60 + 15,
    });
    // What is not a time changes nothing.
    onChange.mockClear();
    fireEvent.change(screen.getByLabelText("Quiet hours end"), {
      target: { value: "" },
    });
    expect(onChange).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Done" }));
    expect(screen.getByRole("button", { name: /^Quiet hours, / })).toBeTruthy();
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
    expect(clockOf(1320)).toBe("22:00");
    expect(clockOf(420)).toBe("07:00");
    expect(clockOf(0)).toBe("00:00");
    expect(clockOf(1440)).toBe("00:00");
    expect(minutesOf("22:00")).toBe(1320);
    expect(minutesOf("7:05")).toBe(425);
    expect(minutesOf("24:00")).toBeNull();
    expect(minutesOf("12:60")).toBeNull();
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
    expect(screen.getByText("From your calendar")).toBeTruthy();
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

  it("opens with the page's heading, above the card's own", async () => {
    const moments = {
      read: () => Promise.resolve({ switches: saved, calendar: true }),
      save: vi.fn(),
    };
    render(<MomentsPage moments={moments} />);
    await screen.findByRole("switch", { name: "Quiet hours", checked: true });
    expect(
      screen.getByRole("heading", { level: 1, name: "Smart moments" }),
    ).toBeTruthy();
    expect(
      screen.getByRole("heading", { level: 2, name: "Smart moments" }),
    ).toBeTruthy();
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
});
