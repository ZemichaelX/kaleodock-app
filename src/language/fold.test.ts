import { describe, expect, it } from "vitest";
import cases from "./fold.cases.json";
import { fold } from "./fold";

describe("fold", () => {
  // The core's fold is tested with the same list (crates/core/src/search.rs).
  it("folds every language as the core does", () => {
    for (const [text = "", folded = ""] of cases) {
      expect(fold(text), text).toBe(folded);
      expect(fold(folded), `${text}, twice`).toBe(folded);
    }
  });
});
