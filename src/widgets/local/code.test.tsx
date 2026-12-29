import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CalendarView } from "../../ipc/bindings";
import { Base64Widget } from "./Base64Widget";
import { JsonWidget } from "./JsonWidget";
import { UuidWidget } from "./UuidWidget";
import { convert, guess, length } from "./base64";
import type { LocalCore } from "./core";
import { coloured, countText, preview, readJson, sizeText } from "./json";
import { LocalTile } from "./tiles";
import { load, save } from "./store";
import { another, shortUuid, today, uuidStore } from "./uuids";
import { DAY, HOUR } from "./when";

const calendar = { locale: "en-GB", hour12: false, firstDay: 0, firstWeek: 2 } as CalendarView;
const NOW = new Date(2026, 11, 5, 21, 27).getTime();
const ID = "f5150555-c978-47f4-a733-e325d311b44c";
const OLD = "0a935c86-f579-44c2-b7c2-e10a8ee9a32b";

function core(onClipboard: string | null = null) {
  const copied: string[] = [];
  return {
    copied,
    takeKeyboard: vi.fn(),
    copyText: (text: string) => {
      copied.push(text);
      return Promise.resolve();
    },
    pasteText: vi.fn(() => Promise.resolve(onClipboard)),
  };
}

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(NOW);
  window.localStorage.clear();
});

afterEach(() => {
  vi.useRealTimers();
});

const settle = () => act(() => vi.advanceTimersByTimeAsync(5));
const press = async (name: string | RegExp) => {
  fireEvent.click(screen.getByRole("button", { name }));
  await settle();
};
const good = (text: string) => {
  const json = readJson(text);
  if (!json?.ok) throw new Error(`not read: ${JSON.stringify(json)}`);
  return json;
};

describe("reading JSON", () => {
  it.each([
    '{"name":"fieldnote-web","scripts":{"dev":"next dev","none":{}},"list":[1,[],[true,null]]}',
    "[]",
    "{}",
    '"only text"',
    "-0.5e+3",
    '{"a\\"b\\\\":"\\u00e9\\n"}',
    " \n[ 1 , 2 ]\t",
  ])("formats %s as JSON.stringify does", (text) => {
    const json = good(text);
    // -0.5e+3 is the one written another way.
    const value: unknown = JSON.parse(text);
    if (typeof value !== "number") {
      expect(JSON.stringify(JSON.parse(json.pretty))).toBe(JSON.stringify(value));
      if (!text.includes("\\u")) {
        expect(json.pretty).toBe(JSON.stringify(value, null, 2));
        expect(json.mini).toBe(JSON.stringify(value));
      }
    } else {
      expect(json.pretty).toBe(text);
    }
  });

  it("changes nothing but the spaces", () => {
    expect(good('{"id": 12345678901234567890, "a": 1.0, "a": 2}').mini).toBe('{"id":12345678901234567890,"a":1.0,"a":2}');
  });

  it.each(["{", "[1,]", '{"a":1,}', "{'a':1}", '{"a" 1}', "[1 2]", "01", "nul", '"open', '"a\nb"', "[1]]", "{,}", '{"a":}', "2.4.0", "[1}", "1 2", '"\\x"', "+1", ".5", "tru"])(
    "says no to %s, as JSON.parse does",
    (text) => {
      expect(() => {
        JSON.parse(text);
      }).toThrow();
      expect(readJson(text)?.ok).toBe(false);
    },
  );

  it("says where the mistake is and what was wanted", () => {
    expect(readJson('{\n  "a": 2.4.0\n}')).toEqual({ ok: false, line: 2, column: 11, wanted: "a comma or }" });
    expect(readJson('{"a":1')).toEqual({ ok: false, line: 1, column: 7, wanted: "a comma or }" });
    expect(readJson("[1,]")).toEqual({ ok: false, line: 1, column: 4, wanted: "a value" });
    expect(readJson('{"é":x}')).toMatchObject({ column: 6, wanted: "a value" });
  });

  it("takes empty text and a byte order mark for what they are", () => {
    expect(readJson(" \n")).toBeNull();
    expect(good("\uFEFF[1]").mini).toBe("[1]");
  });

  it("reads deep and long JSON without running out of room", () => {
    expect(good("[".repeat(5000) + "]".repeat(5000)).count).toBe(1);
    expect(good(JSON.stringify(Array.from({ length: 50_000 }, (_, at) => ({ at })))).count).toBe(50_000);
  });

  it("counts the outer keys and the bytes", () => {
    expect(countText(good('{"a":{"b":1},"c":2}'))).toBe("2 keys");
    expect(countText(good("[[1,2]]"))).toBe("1 item");
    expect(countText(good("3"))).toBe("One value");
    expect([sizeText("é"), sizeText("a".repeat(2048)), sizeText("a".repeat(3 * 1024 * 1024))]).toEqual(["2 B", "2.0 KB", "3.0 MB"]);
  });

  it("previews the start and says what is left", () => {
    expect(preview(good('{"a":1,"b":2,"c":3,"d":4}'), 4)).toEqual({ lines: ["{", '  "a": 1,', '  "b": 2,'], more: "  + 2 more keys" });
    expect(preview(good('{"a":1,"b":2}'), 4).more).toBeNull();
    expect(preview(good('{"a":[1,2,3]}'), 4).more).toBe("  + more");
  });

  it("colours names, text and plain values", () => {
    expect(coloured('  "a": "b", 1')).toEqual([
      { part: "  ", colour: null },
      { part: '"a"', colour: "key" },
      { part: ": ", colour: null },
      { part: '"b"', colour: "text" },
      { part: ", ", colour: null },
      { part: "1", colour: "word" },
    ]);
    expect(coloured('  "url": "a: \\"b\\""').map(({ part }) => part)).toEqual(["  ", '"url"', ": ", '"a: \\"b\\""']);
  });
});

describe("JSON formatter", () => {
  it("reads the clipboard only when pressed", async () => {
    const it = core('{"a":1}');
    render(<JsonWidget size="S" core={it} />);
    await settle();
    expect(it.pasteText).not.toHaveBeenCalled();
    await press("Paste");
    expect(screen.getByText("Valid")).toBeTruthy();
    expect(screen.getByText("1 key, 7 B")).toBeTruthy();
  });

  it("says when there is no text, and shows a mistake", async () => {
    const { unmount } = render(<JsonWidget size="M" core={core(null)} />);
    await press("Paste");
    expect(screen.getByText("No text on the clipboard")).toBeTruthy();
    unmount();
    render(<JsonWidget size="M" core={core("[1,]")} />);
    await press("Paste");
    expect(screen.getByText("Line 1, column 4: a value was expected")).toBeTruthy();
  });

  it("copies it formatted or on one line", async () => {
    const it = core('{"a": [1]}');
    render(<JsonWidget size="L" core={it} />);
    await press("Paste");
    await press("Copy");
    await press("Minify");
    await press(/Cop/);
    expect(it.copied).toEqual(['{\n  "a": [\n    1\n  ]\n}', '{"a":[1]}']);
  });
});

describe("Base64", () => {
  it("goes there and back, with any letters", () => {
    for (const text of ["fieldnote:preview", "Café 日本 🙂", "a", "line\r\nline\ttab"]) {
      const coded = convert(text, "encode");
      expect(coded.kind === "text" && convert(coded.text, "decode")).toEqual({ kind: "text", text });
    }
  });

  it("takes the ways people paste it", () => {
    const text = { kind: "text", text: "fieldnote:preview" };
    expect(convert("ZmllbGRub3RlOnByZXZpZXc", "decode")).toEqual(text);
    expect(convert("ZmllbGRub3Rl\nOnByZXZpZXc=\n", "decode")).toEqual(text);
    expect(convert("data:text/plain;base64,ZmllbGRub3RlOnByZXZpZXc=", "decode")).toEqual(text);
    expect(convert("8J-Zgg", "decode")).toEqual({ kind: "text", text: "🙂" });
    expect(convert("not base64!", "decode")).toEqual({ kind: "wrong" });
    expect(convert("iVBORw0KGgo=", "decode")).toEqual({ kind: "bytes", count: 8 });
  });

  it("guesses what was meant", () => {
    expect(["ZmllbGRub3RlOnByZXZpZXc=", "iVBORw0KGgoAAAANSUhEUgAAAAEAAAAB"].map(guess)).toEqual(["decode", "decode"]);
    expect(["password", "hello there", "test", "internationalisation"].map(guess)).toEqual(["encode", "encode", "encode", "encode"]);
    expect(length("🙂é")).toBe(2);
  });

  it("converts what is typed, and copies it", async () => {
    const it = core();
    render(<Base64Widget size="M" core={it} />);
    fireEvent.change(screen.getByRole("textbox"), { target: { value: "hi!" } });
    expect(screen.getByText("aGkh")).toBeTruthy();
    await press("Copy");
    expect(it.copied).toEqual(["aGkh"]);
    fireEvent.click(screen.getByRole("button", { name: "Decode" }));
    expect(screen.getByText("Not Base64")).toBeTruthy();
  });

  it("pastes at S, turns it round and copies", async () => {
    const it = core("ZmllbGRub3RlOnByZXZpZXc=");
    render(<Base64Widget size="S" core={it} />);
    await press("Paste");
    await press(/^fieldnote:preview/);
    expect(it.copied).toEqual(["fieldnote:preview"]);
    await press("Decoded");
    expect(screen.getByText("Encoded")).toBeTruthy();
  });

  it("keeps nothing on disk", async () => {
    render(<Base64Widget size="L" core={core("a secret of sorts")} />);
    await press("Paste");
    expect(window.localStorage.length).toBe(0);
  });
});

describe("tidy JSON at M", () => {
  it("copies all of it tidy, not only the lines it shows", async () => {
    const it = core('{"a":1,"b":[2,3],"c":{"d":null}}');
    render(<JsonWidget size="M" core={it} />);
    await press("Paste");
    await press("Copy it tidy");
    expect(it.copied).toEqual([JSON.stringify({ a: 1, b: [2, 3], c: { d: null } }, null, 2)]);
    expect(screen.getByRole("button", { name: "Copied" })).toBeTruthy();
  });

  it("has nothing to copy when it isn't valid", async () => {
    render(<JsonWidget size="M" core={core("[1,]")} />);
    await press("Paste");
    expect(screen.queryByRole("button", { name: "Copy it tidy" })).toBeNull();
  });
});

describe("UUID", () => {
  it("makes version 4 ones and keeps today's", () => {
    let uuids = { id: OLD, copied: NOW, earlier: [{ id: ID, at: NOW - DAY }] as { id: string; at: number }[] };
    uuids = { ...another(uuids, NOW), copied: NOW, earlier: [...another(uuids, NOW).earlier] };
    expect(uuids.id).toMatch(/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/);
    expect(uuids.earlier).toEqual([{ id: OLD, at: NOW }]);
    expect(today(uuids, NOW + 3 * HOUR)).toEqual([]);
    expect(shortUuid(ID)).toBe("f515…b44c");
  });

  it("shows the same one everywhere from the start", () => {
    render(<UuidWidget id={3} size="S" calendar={calendar} core={core()} />);
    const id = load(uuidStore, 3).id;
    expect(load(uuidStore, 3).id).toBe(id);
    expect(screen.getByText(id)).toBeTruthy();
  });

  it("copies, says when, and makes a new one", async () => {
    save(uuidStore, 1, { id: ID, copied: null, earlier: [] });
    const it = core();
    render(<UuidWidget id={1} size="L" calendar={calendar} core={it} />);
    await press("Copy");
    expect(it.copied).toEqual([ID]);
    expect(screen.getByText("Copied 21:27")).toBeTruthy();
    await press("New");
    expect(screen.queryByText("Copied 21:27")).toBeNull();
    await press(`${ID}. Copy`);
    expect(it.copied).toEqual([ID, ID]);
  });

  it("throws out a broken save", () => {
    expect(uuidStore.read({ id: "nope" })).toBeNull();
    expect(uuidStore.read({ id: ID, copied: "x", earlier: [{ id: OLD }, { id: OLD, at: 1 }] })).toEqual({ id: ID, copied: null, earlier: [{ id: OLD, at: 1 }] });
  });
});

describe("the dock tiles", () => {
  const tile = (kind: "jsonFormatter" | "base64" | "uuid", with_: ReturnType<typeof core>) =>
    render(
      <LocalTile
        kind={kind}
        id={1}
        calendar={calendar}
        core={with_ as unknown as LocalCore}
        frame={({ label, onPress, children }) => (
          <button type="button" aria-label={label} onClick={onPress}>
            {children}
          </button>
        )}
      />,
    );

  it("checks the clipboard's JSON", async () => {
    tile("jsonFormatter", core('{"a":1,"b":2}'));
    await press(/^JSON formatter/);
    expect(screen.getByRole("button").getAttribute("aria-label")).toBe("JSON formatter, Valid, 2 keys. Check the clipboard");
  });

  it("converts the clipboard in place", async () => {
    const it = core("ZmllbGRub3RlOnByZXZpZXc=");
    tile("base64", it);
    await press(/^Base64/);
    expect(it.copied).toEqual(["fieldnote:preview"]);
    expect(screen.getByRole("button").textContent).toContain("Decoded");
  });

  it("copies the UUID", async () => {
    save(uuidStore, 1, { id: ID, copied: null, earlier: [] });
    const it = core();
    tile("uuid", it);
    await press(/^UUID/);
    expect(it.copied).toEqual([ID]);
    // It has no New: the next press copies another one.
    await press(`UUID ${ID}, copied. Copy a new one`);
    expect(it.copied).toHaveLength(2);
    expect(it.copied[1]).not.toBe(ID);
    const { id, copied, earlier } = load(uuidStore, 1);
    expect([id, copied === null, earlier.map((one) => one.id)]).toEqual([it.copied[1], false, [ID]]);
  });
});
