import { expect, it } from "vitest";
import { LOCAL_NAMES } from "./local/dock";
import { LOCAL } from "./local/registry";

it("the dock calls each local widget what the desktop does", () => {
  expect(LOCAL_NAMES).toEqual(Object.fromEntries(Object.entries(LOCAL).map(([kind, { name }]) => [kind, name])));
});
