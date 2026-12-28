import { act, render } from "@testing-library/react";
import { lazy, Suspense, useEffect, useState } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { FirstWords, MOST, StillLoading, useWaits } from "./FirstWords";
import { useHeard } from "./local/useHeard";
import { useReading } from "./useReading";

const deaf = () => Promise.resolve(() => undefined);
/** A reading that answers when it is told to. */
function later<T>() {
  let give: (value: T) => void = () => undefined;
  const read = vi.fn(
    () =>
      new Promise<T>((settle) => {
        give = settle;
      }),
  );
  return { read, answer: (value: T) =>
      act(async () => {
        give(value);
        await Promise.resolve();
      }) };
}
const glass = () => document.querySelector("[data-widget='1']");
const unsaid = () => glass()?.hasAttribute("data-unsaid");
const on = (face: React.ReactNode) =>
  render(
    <div data-widget="1">
      <FirstWords on="[data-widget='1']">{face}</FirstWords>
    </div>,
  );

function Song({ from }: { from: { read: () => Promise<string | null>; listen: typeof deaf } }) {
  return <p>{useHeard(from, undefined) ?? "Nothing playing"}</p>;
}

beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
});

describe("a widget's first words", () => {
  it("wait for its first reading, so 'Nothing playing' never stands before a song", async () => {
    const { read, answer } = later<string | null>();
    on(<Song from={{ read, listen: deaf }} />);
    expect(glass()?.textContent).toBe("Nothing playing");
    expect(unsaid()).toBe(true);
    await answer("Low Tide Study");
    expect(glass()?.textContent).toBe("Low Tide Study");
    expect(unsaid()).toBe(false);
  });

  it("say that nothing plays once that is what was read", async () => {
    const { read, answer } = later<string | null>();
    on(<Song from={{ read, listen: deaf }} />);
    await answer(null);
    expect(glass()?.textContent).toBe("Nothing playing");
    expect(unsaid()).toBe(false);
  });

  it("wait for the shared readings too, an empty one is an answer", async () => {
    const { read, answer } = later<number | null>();
    const Cpu = () => <p>{useReading(read, null, () => null, undefined) ?? "–"}</p>;
    on(<Cpu />);
    expect(unsaid()).toBe(true);
    await answer(null);
    expect(unsaid()).toBe(false);
  });

  it("are there at once where nothing is read", () => {
    on(<p>12:30</p>);
    expect(unsaid()).toBe(false);
  });

  it("wait no longer than a second", () => {
    const { read } = later<string | null>();
    on(<Song from={{ read, listen: deaf }} />);
    act(() => {
      vi.advanceTimersByTime(MOST - 1);
    });
    expect(unsaid()).toBe(true);
    act(() => {
      vi.advanceTimersByTime(1);
    });
    expect(unsaid()).toBe(false);
  });

  it("wait for what the first answer has it ask for", async () => {
    const place = later<string>();
    const sky = later<string>();
    const Weather = () => {
      const waits = useWaits();
      const [where, setWhere] = useState<string | null>(null);
      const [what, setWhat] = useState("Reading the weather");
      useEffect(() => {
        void waits(place.read()).then(setWhere);
      }, [waits]);
      useEffect(() => {
        if (where) void waits(sky.read()).then(setWhat);
      }, [waits, where]);
      return <p>{what}</p>;
    };
    on(<Weather />);
    await place.answer("Addis Ababa");
    expect(unsaid()).toBe(true);
    await sky.answer("Sunny");
    expect(glass()?.textContent).toBe("Sunny");
    expect(unsaid()).toBe(false);
  });

  it("wait for a face whose code is still loading", async () => {
    const { read, answer } = later<string | null>();
    const code = later<{ default: () => React.ReactNode }>();
    const Late = lazy(code.read);
    on(
      <Suspense fallback={<StillLoading>–</StillLoading>}>
        <Late />
      </Suspense>,
    );
    expect(unsaid()).toBe(true);
    await code.answer({ default: () => <Song from={{ read, listen: deaf }} /> });
    expect(glass()?.textContent).toBe("Nothing playing");
    expect(unsaid()).toBe(true);
    await answer("Low Tide Study");
    expect(unsaid()).toBe(false);
  });

  it("leave no glass without words when the face goes", () => {
    const { read } = later<string | null>();
    const face = <Song from={{ read, listen: deaf }} />;
    const { rerender } = on(face);
    expect(unsaid()).toBe(true);
    rerender(<div data-widget="1">This widget couldn’t be shown.</div>);
    expect(unsaid()).toBe(false);
  });
});
