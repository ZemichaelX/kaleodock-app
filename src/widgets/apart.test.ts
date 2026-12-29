import { describe, expect, it } from "vitest";
import { apart } from "./apart";

describe("a name in an English line", () => {
  it("is kept apart only when it runs from the right", () => {
    expect(apart("Harbor Post")).toBe("Harbor Post");
    expect(apart("週四")).toBe("週四");
    expect(apart("الأحد")).toBe("\u2068الأحد\u2069");
  });

  it("can't turn the words after it round", () => {
    // KD-175: "Harbor Post", with a right-to-left override in it, turned ", 11 min ago".
    expect(apart("Harbor \u202ePost")).toBe("Harbor Post");
    // Nor end its own stretch early.
    expect(apart("\u2069صحيفة\u202e")).toBe("\u2068صحيفة\u2069");
  });
});
