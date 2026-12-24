// Watcher for states that were hard to see: reads the rules as they are
// in the CSS and the tokens behind them, in both tones, and fails if one
// falls under WCAG's ratio again (3:1 for rings, marks and controls,
// 4.5:1 for text), in every Scene.
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { tokens as design } from "../design/tokens";

type Tone = "light" | "dark";

const SCENES = [design.sceneDefault, ...design.scenes];
type Scene = (typeof SCENES)[number];

const tokensCss = readFileSync("src/styles/tokens.css", "utf8");

/** The custom properties declared in the block that opens at `opener`. */
function block(opener: string): Map<string, string> {
  const start = tokensCss.indexOf(opener);
  if (start < 0) throw new Error(`no ${opener} in tokens.css`);
  return blockAt(start);
}

/** Every top-level `:root` block (alone or with `[data-tone]`), in file
 * order, merged. */
function rootBlocks(): Map<string, string> {
  const merged = new Map<string, string>();
  for (const m of tokensCss.matchAll(/^:root(?:, \[data-tone\])? \{/gm)) {
    for (const [k, v] of blockAt(m.index)) merged.set(k, v);
  }
  return merged;
}

function blockAt(index: number): Map<string, string> {
  const open = tokensCss.indexOf("{", index);
  let depth = 0;
  let end = open;
  for (; end < tokensCss.length; end++) {
    if (tokensCss[end] === "{") depth++;
    if (tokensCss[end] === "}" && --depth === 0) break;
  }
  const found = new Map<string, string>();
  for (const m of tokensCss
    .slice(open + 1, end)
    .matchAll(/(--kd-[\w-]+)\s*:\s*([^;]+);/g)) {
    found.set(m[1] ?? "", (m[2] ?? "").trim());
  }
  return found;
}

function tokens(tone: Tone, scene: Scene): Map<string, string> {
  const merged = rootBlocks();
  if (tone === "dark") {
    const media = tokensCss.indexOf("@media (prefers-color-scheme: dark)");
    const inner = blockAt(tokensCss.indexOf(":root", media));
    for (const [k, v] of inner) merged.set(k, v);
  }
  for (const [k, v] of block(`[data-scene="${scene}"] {`)) merged.set(k, v);
  return merged;
}

type Rgba = [number, number, number, number];

function resolve(map: Map<string, string>, value: string, depth = 0): Rgba {
  if (depth > 12) throw new Error(`a var() loop at ${value}`);
  const ref = /^var\((--kd-[\w-]+)\)$/.exec(value.trim());
  if (ref) {
    const next = map.get(ref[1] ?? "");
    if (next === undefined) throw new Error(`no token ${String(ref[1])}`);
    return resolve(map, next, depth + 1);
  }
  const hex = /^#([0-9a-f]{6})([0-9a-f]{2})?$/i.exec(value.trim());
  if (!hex) throw new Error(`not a plain colour: ${value}`);
  const n = parseInt(hex[1] ?? "", 16);
  const a = hex[2] === undefined ? 1 : parseInt(hex[2], 16) / 255;
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255, a];
}

function over(top: Rgba, under: Rgba): Rgba {
  const a = top[3];
  return [
    top[0] * a + under[0] * (1 - a),
    top[1] * a + under[1] * (1 - a),
    top[2] * a + under[2] * (1 - a),
    1,
  ];
}

function luminance([r, g, b]: Rgba): number {
  const lin = (c: number) => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
}

function ratio(a: Rgba, b: Rgba): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return ((hi ?? 0) + 0.05) / ((lo ?? 0) + 0.05);
}

/** The glass and the raised page as they land over the wallpaper's
 * stand-in for each tone (the blur left out). */
const SURFACES: Record<Tone, Rgba[]> = {
  light: [
    [245, 242, 235, 1],
    [248, 246, 241, 1],
  ],
  dark: [
    [20, 22, 26, 1],
    [24, 26, 31, 1],
  ],
};

/** The declarations of the rule whose selector list ends with `selector`. */
function rule(file: string, selector: string): string {
  const css = readFileSync(file, "utf8");
  const at = css.indexOf(`${selector} {`);
  if (at < 0) throw new Error(`no rule ${selector} in ${file}`);
  return css.slice(css.indexOf("{", at) + 1, css.indexOf("}", at));
}

/** The token a declaration of `rule` paints with. */
function painted(body: string, property: string): string {
  const m = new RegExp(
    `(?:^|;|\\s)${property}\\s*:[^;]*?var\\((--kd-[\\w-]+)\\)`,
  ).exec(body);
  if (!m) throw new Error(`no ${property} with a token in: ${body}`);
  return `var(${String(m[1])})`;
}

const TONES: Tone[] = ["light", "dark"];

describe.each(SCENES)("states stay easy to see in %s", (scene) => {
  // The ring, and what it is drawn over: the glass, or the row's own
  // highlight where the ring sits inside it (menu rows, offset -2 px).
  const rings: [string, string, string | null][] = [
    ["src/dock/Apps.css", ".apps[data-keys] .app:focus", null],
    ["src/menu/Menu.css", ".menu-row:focus-visible", ".menu-row:focus"],
    ["src/control/ControlCenter.css", ".cc-slider:focus-visible", null],
    ["src/preview/Previews.css", ".preview-pick:focus-visible", null],
    ["src/preview/Previews.css", ".preview-close:focus-visible", null],
  ];
  for (const [file, selector, underRule] of rings) {
    it(`the keyboard ring on ${selector} is 3:1 on what it sits on`, () => {
      const token = painted(rule(file, selector), "outline");
      for (const tone of TONES) {
        const map = tokens(tone, scene);
        for (const surface of SURFACES[tone]) {
          const under =
            underRule === null
              ? surface
              : over(
                  resolve(map, painted(rule(file, underRule), "background")),
                  surface,
                );
          const ring = over(resolve(map, token), under);
          expect(ratio(ring, under), `${tone} ${token}`).toBeGreaterThanOrEqual(
            3,
          );
        }
      }
    });
  }

  it("the open clock tile keeps its 2 px ring, after the shared open rule", () => {
    const css = readFileSync("src/tray/Tray.css", "utf8");
    const shared = css.indexOf('.dock-band .tray .tile[data-panel="open"] {');
    const clock = css.indexOf(
      '.dock-band .tray .tile-clock[data-panel="open"] {',
    );
    expect(shared).toBeGreaterThan(0);
    expect(clock).toBeGreaterThan(shared);
    const body = rule(
      "src/tray/Tray.css",
      '.dock-band .tray .tile-clock[data-panel="open"]',
    );
    expect(body).toMatch(/inset 0 0 0 2px var\(--kd-accent-tile\)/);
    for (const tone of TONES) {
      const map = tokens(tone, scene);
      const raised = resolve(map, "var(--kd-page-raised)");
      expect(
        ratio(resolve(map, "var(--kd-accent-tile)"), raised),
        tone,
      ).toBeGreaterThanOrEqual(3);
    }
  });

  it("an off toggle's track has a 3:1 ring on the widget", () => {
    const token = painted(
      rule("src/design/switch.css", '.kd-toggle[aria-checked="false"]'),
      "box-shadow",
    );
    for (const tone of TONES) {
      const map = tokens(tone, scene);
      for (const surface of SURFACES[tone]) {
        expect(
          ratio(over(resolve(map, token), surface), surface),
          tone,
        ).toBeGreaterThanOrEqual(3);
      }
    }
  });

  it("the accent icon button's glyph is 3:1 on its fill", () => {
    const body = rule("src/widgets/widgets.css", ".kd-ibtn[data-accent]");
    for (const tone of TONES) {
      const map = tokens(tone, scene);
      for (const surface of SURFACES[tone]) {
        const fill = over(resolve(map, painted(body, "background")), surface);
        const ink = over(resolve(map, painted(body, "color")), fill);
        expect(ratio(ink, fill), tone).toBeGreaterThanOrEqual(3);
      }
    }
  });

  it("a past day in the week reads 4.5:1 on its fill", () => {
    const gone = rule(
      "src/widgets/widgets.css",
      '.kd-week-cell[data-state="gone"]',
    );
    for (const tone of TONES) {
      const map = tokens(tone, scene);
      for (const surface of SURFACES[tone]) {
        const fill = over(resolve(map, painted(gone, "background")), surface);
        const ink = over(resolve(map, painted(gone, "color")), fill);
        expect(ratio(ink, fill), tone).toBeGreaterThanOrEqual(4.5);
      }
    }
  });

  it("a dock widget's running dot is 3:1 from its stopped dot", () => {
    const off = painted(
      rule("src/dock/DockWidgets.css", ".dock-w-dot"),
      "background",
    );
    const on = painted(
      rule("src/dock/DockWidgets.css", ".dock-w-dot[data-on]"),
      "background",
    );
    for (const tone of TONES) {
      const map = tokens(tone, scene);
      for (const surface of SURFACES[tone]) {
        const a = over(resolve(map, off), surface);
        const b = over(resolve(map, on), surface);
        expect(ratio(a, b), tone).toBeGreaterThanOrEqual(3);
      }
    }
  });
});

// The middle colour of the seven light wallpapers that KD-263 was measured
// on, and what a widget's glass lays over it. A mark is told from its track,
// or from the row that is chosen, not only from the glass.
const WALLPAPERS: Record<string, string> = {
  "Four petals": "#d8d0c5",
  "Glass sunrise": "#d2d2da",
  Focus: "#d8d3c2",
  Chill: "#f8c193",
  "Sea balcony": "#f0cca6",
  Create: "#eebbbf",
  "Sunny studio": "#fcbdb1",
};

describe.each(SCENES)("marks over a light wallpaper in %s", (scene) => {
  const map = tokens("light", scene);
  const get = (name: string) => resolve(map, `var(${name})`);
  const mark = get("--kd-accent-mark");

  it.each(Object.entries(WALLPAPERS))("%s", (_, wallpaper) => {
    for (const style of ["clear", "prism", "frost", "solid"]) {
      const glass = over(get(`--kd-glass-${style}`), resolve(map, wallpaper));
      const track = over(get("--kd-fill-track"), glass);
      const chosen = over(get("--kd-fill-well-strong"), glass);
      expect(ratio(mark, glass), `${style}: a switch that is on`).toBeGreaterThanOrEqual(3);
      expect(ratio(mark, track), `${style}: a bar on its track`).toBeGreaterThanOrEqual(3);
      expect(ratio(mark, chosen), `${style}: the dot of a chosen row`).toBeGreaterThanOrEqual(3);
    }
  });

  it("can be written on, and holds the switch's knob", () => {
    expect(ratio(get("--kd-accent-on-mark"), mark)).toBeGreaterThanOrEqual(4.5);
    expect(ratio(get("--kd-control-knob"), mark)).toBeGreaterThanOrEqual(3);
  });
});
