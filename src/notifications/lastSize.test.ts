import { beforeEach, describe, expect, it } from "vitest";
import { forgetLastSizes, keepLastSize, lastSize } from "./lastSize";

describe("a list's last size (KD-115)", () => {
  beforeEach(() => {
    forgetLastSizes();
    window.localStorage.clear();
  });

  it("is nothing until one was kept", () => {
    expect(lastSize("hidden-icons")).toBeNull();
  });

  it("is what was kept last, under its own name", () => {
    keepLastSize("hidden-icons", { height: 136, count: 9 });
    keepLastSize("hidden-icons", { height: 184, count: 12 });
    keepLastSize("other", { height: 40, count: 1 });
    expect(lastSize("hidden-icons")).toEqual({ height: 184, count: 12 });
    expect(lastSize("other")).toEqual({ height: 40, count: 1 });
  });

  it("is still there after the page was loaded again, from the page's storage", () => {
    window.localStorage.setItem("kaleo.last-size.hidden-icons", JSON.stringify({ height: 232, count: 15 }));
    expect(lastSize("hidden-icons")).toEqual({ height: 232, count: 15 });
  });

  it("keeps only a height and a count, nothing of what the list held", () => {
    keepLastSize("hidden-icons", { height: 136, count: 9 });
    expect(window.localStorage.getItem("kaleo.last-size.hidden-icons")).toBe('{"height":136,"count":9}');
    expect(window.localStorage.length).toBe(1);
  });

  it("takes a damaged or senseless entry as none", () => {
    for (const text of ["", "[]", "null", "7", '{"height":"tall","count":1}', '{"height":-4,"count":1}', '{"height":99999,"count":1}']) {
      window.localStorage.setItem("kaleo.last-size.hidden-icons", text);
      expect(lastSize("hidden-icons")).toBeNull();
    }
  });
});
