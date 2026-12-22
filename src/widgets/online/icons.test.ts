import { expect, it } from "vitest";
import { fileFor } from "../../design/Icon";

it("adds the online widgets' icons, and sizes, to the app's", async () => {
  expect(fileFor("rss", 20).marks).toEqual([]);
  expect(fileFor("globe", 20).file).toBe(16);
  await import("./icons");
  expect(fileFor("rss", 20).marks).not.toEqual([]);
  expect(fileFor("globe", 20).file).toBe(20);
  expect(fileFor("globe", 16).file).toBe(16);
});
