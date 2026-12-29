import { render } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { Side, breakable, useFigure, useFirstThatFits } from "./side";

function Figure({ text }: { text: string }) {
  return <b>{useFigure(text)}</b>;
}

describe("a figure on a small tile", () => {
  it("breaks between words only", () => {
    expect(breakable("9:41\u202fPM")).toBe("9:41 PM");
    expect(breakable("12,4\u00a0MB/s")).toBe("12,4 MB/s");
    expect(breakable("No to-dos")).toBe("No to\u2011dos");
  });

  it("is written as it is on a top or bottom dock", () => {
    const text = "9:41\u202fPM";
    expect(render(<Figure text={text} />).container.textContent).toBe(text);
    const side = render(
      <Side value={true}>
        <Figure text={text} />
      </Side>,
    );
    expect(side.container.textContent).toBe("9:41 PM");
  });
});

function DateLine({ forms }: { forms: readonly string[] }) {
  return <i ref={useFirstThatFits(forms)}>{forms[0]}</i>;
}

describe("a text that is written as long as it has room", () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });
  // 6 px a letter, in a box of `room` px.
  const within = (room: number) => {
    vi.spyOn(Range.prototype, "getBoundingClientRect").mockImplementation(function (this: Range) {
      return new DOMRect(0, 0, this.toString().length * 6, 14);
    });
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(() => new DOMRect(0, 0, room, 14));
  };

  it("keeps the longest form that fits, by its width alone", () => {
    const forms = ["Thu 24th", "Thu 24", "T 24", "24"];
    for (const [room, said] of [[48, "Thu 24th"], [42, "Thu 24"], [35, "T 24"], [12, "24"], [5, "24"]] as const) {
      within(room);
      const { container, unmount } = render(<DateLine forms={forms} />);
      expect(container.textContent).toBe(said);
      unmount();
      vi.restoreAllMocks();
    }
  });

  it("looks again when the text changes", () => {
    within(36);
    const { container, rerender } = render(<DateLine forms={["Thursday 24", "T 24"]} />);
    expect(container.textContent).toBe("T 24");
    rerender(<DateLine forms={["Fri 25", "F 25"]} />);
    expect(container.textContent).toBe("Fri 25");
  });
});
