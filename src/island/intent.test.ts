import { describe, expect, it } from "vitest";
import motion from "./island-motion.json";
import { expanded, nextIntent, timerFor, type Intent } from "./intent";

function run(from: Intent, ...events: Parameters<typeof nextIntent>[1][]) {
  return events.reduce(nextIntent, from);
}

describe("hover intent", () => {
  it("opens only after the pointer has stayed", () => {
    expect(run("idle", "enter")).toBe("waiting");
    expect(expanded("waiting")).toBe(false);
    expect(run("idle", "enter", "timer")).toBe("open");
    expect(expanded("open")).toBe(true);
  });

  it("a pass-over never opens it", () => {
    expect(run("idle", "enter", "leave")).toBe("idle");
    // The timer of a wait that was given up changes nothing.
    expect(run("idle", "enter", "leave", "timer")).toBe("idle");
  });

  it("stays open through the grace, and coming back cancels the close", () => {
    expect(run("open", "leave")).toBe("leaving");
    expect(expanded("leaving")).toBe(true);
    expect(run("open", "leave", "enter")).toBe("open");
    expect(run("open", "leave", "enter", "timer")).toBe("open");
    expect(run("open", "leave", "timer")).toBe("idle");
  });

  it("a tap opens at once, and a reset closes from anywhere", () => {
    expect(run("idle", "tap")).toBe("open");
    expect(run("waiting", "tap")).toBe("open");
    for (const from of ["idle", "waiting", "open", "leaving"] as const)
      expect(run(from, "reset")).toBe("idle");
  });

  it("waits Figma's 150 ms to open and 250 ms to close", () => {
    expect(timerFor("waiting", motion.hover)).toBe(150);
    expect(timerFor("leaving", motion.hover)).toBe(250);
    expect(timerFor("idle", motion.hover)).toBeNull();
    expect(timerFor("open", motion.hover)).toBeNull();
  });
});
