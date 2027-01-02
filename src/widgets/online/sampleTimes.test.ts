import { afterEach, describe, expect, it, vi } from "vitest";
import { status } from "./fixtures/obs";
import { left } from "./RecordingWidget";
import { sampleOnlineCore } from "./sample";

afterEach(() => {
  vi.useRealTimers();
});

describe("the samples in the widget list", () => {
  it("move to today, and their lengths of time stay (KD-678: the longest stream grew by a day each day)", async () => {
    vi.useFakeTimers({ toFake: ["Date"] });
    for (const day of ["2027-01-02T09:00:00Z", "2028-06-30T21:00:00Z"]) {
      vi.setSystemTime(new Date(day));
      const reading = await sampleOnlineCore.obs.status();
      const sample = reading.value;
      expect(sample?.longestMs).toBe(status.longestMs);
      expect(sample?.recording?.durationMs).toBe(status.recording?.durationMs);
      expect(Date.now() - (sample?.stream?.startedMs ?? 0)).toBe(status.longestMs);
      expect(sample?.recording && left(sample.recording)).toBe("about 29h left");
    }
  });
});
