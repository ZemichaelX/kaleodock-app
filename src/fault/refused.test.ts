import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { refusedCall, tellRefused } from "./refused";
import { sendFaults } from "./tell";

// As tauri 2.13 words them.
const HELP = "invalid args `look` for command `panel_drawn`: missing field `help`";

describe("refusedCall", () => {
  it("names the call, the argument and the field it lacks", () => {
    expect(refusedCall(HELP)).toEqual({ what: "call panel-drawn", why: "refused for look, missing help" });
    const key = "invalid args `seq` for command `panel_drawn`: command panel_drawn missing required key seq";
    expect(refusedCall(key)).toEqual({ what: "call panel-drawn", why: "refused for seq, missing seq" });
  });

  it("passes on nothing of what was sent", () => {
    const sent = 'invalid args `kind` for command `open_tile`: unknown variant `Lunch with "Ann"\n`, expected `a` or `b`';
    expect(refusedCall(sent)).toEqual({ what: "call open-tile", why: "refused for kind" });
  });

  it("knows a call that this window may not make, and one that isn't there", () => {
    expect(refusedCall("Command get_solid not allowed by ACL")).toEqual({
      what: "call get-solid",
      why: "not allowed by ACL",
    });
    expect(refusedCall("Command get_solid not found")?.why).toBe("not found");
  });

  it("leaves everything else alone", () => {
    for (const other of ["Lunch with Ann", "", undefined, null, new Error(HELP), { message: HELP }]) {
      expect(refusedCall(other)).toBeNull();
    }
  });
});

describe("tellRefused", () => {
  const log = vi.fn();
  let refuse: (reason: unknown) => void = () => undefined;
  beforeEach(() => {
    log.mockClear();
    sendFaults(log);
    const page = new EventTarget();
    tellRefused(page);
    refuse = (reason) => {
      page.dispatchEvent(Object.assign(new Event("unhandledrejection"), { reason }));
    };
  });
  afterEach(() => {
    sendFaults(null);
  });

  it("puts a refused call in the log, and one that comes back all the time only three times", () => {
    for (let at = 0; at < 20; at += 1) refuse(HELP);
    expect(log).toHaveBeenCalledTimes(3);
    expect(log).toHaveBeenLastCalledWith("call panel-drawn", "refused for look, missing help");
  });

  it("says nothing of a refusal that isn't a call's", () => {
    refuse(new Error("Lunch with Ann"));
    refuse("Lunch with Ann");
    expect(log).not.toHaveBeenCalled();
  });
});
