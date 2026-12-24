import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { Side, breakable, useFigure } from "./side";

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
