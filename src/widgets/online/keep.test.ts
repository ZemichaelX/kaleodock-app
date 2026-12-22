import { afterEach, expect, it } from "vitest";
import { load, save } from "./keep";

const any = (value: unknown): value is unknown => value !== null;

afterEach(() => {
  window.localStorage.clear();
});

it("keeps a widget's choice by its id, and nothing of the library's previews", () => {
  save(3, { host: "example.com" });
  save(0, { host: "example.com" });
  expect(load(3, any)).toEqual({ host: "example.com" });
  expect(Object.keys(window.localStorage)).toEqual(["kaleo.online.3"]);
});
