// Watcher for states that were hard to see: reads the rules as they are
// in the CSS and the tokens behind them, in both tones, and fails if one
// falls under WCAG's ratio again (3:1 for rings, marks and controls,
// 4.5:1 for text), in every Scene.
import { globSync, readFileSync } from "node:fs";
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

describe("a preview's title (KD-539)", () => {
  // The glass is as thin as the plain ink allows: that has 4.5 to 1 and 0.15
  // more of it (kaleo_core::glass, popup_look_drawn at 125%). On test Windows
  // the letters kept so much of that, at 125%.
  const LEAVES = 4.5 * 1.15;
  const KEPT = 0.86;
  const AIM = 4.7;

  it("reads as the screen shows it, in every Scene", () => {
    for (const scene of SCENES) {
      const map = tokens("dark", scene);
      const ground = (luminance(resolve(map, "var(--kd-ink-primary)")) + 0.05) / LEAVES;
      const ink = luminance(resolve(map, painted(rule("src/preview/Previews.css", "\n.preview-title"), "color")));
      expect(((ink + 0.05) / ground) * KEPT, scene).toBeGreaterThanOrEqual(AIM);
    }
  });
});

describe("Language settings and Notification settings (KD-539)", () => {
  // A panel's glass is as thin as accent/text allows, which Search's links
  // have: 5.4 to 1 worked out (kaleo_core::glass, FAINT_ON_LIGHT). On test
  // Windows 4.3 of that was left of the letters, at 125%.
  const LEAVES = 5.4;
  const KEPT = 4.3 / 5.4;
  const AIM = 4.7;

  it.each([
    ["src/language/language.css", "\n.language-settings"],
    ["src/notifications/notifications.css", "\n.note-link"],
  ])("reads as the screen shows it, in every Scene: %s", (sheet, link) => {
    for (const scene of SCENES) {
      const map = tokens("light", scene);
      const ground = (luminance(resolve(map, "var(--kd-accent-text)")) + 0.05) * LEAVES;
      const ink = luminance(resolve(map, painted(rule(sheet, link), "color")));
      expect((ground / (ink + 0.05)) * KEPT, scene).toBeGreaterThanOrEqual(AIM);
    }
  });
});

describe("states stay easy to see", () => {
  it("working hours stand out from the others in Time zones (KD-248)", () => {
    const seen = (state: string, tone: Tone, scene: Scene, ground: Rgba) => {
      const body = rule("src/widgets/local/local.css", `.kl-hours > span${state}`);
      const [r, g, b, a] = resolve(tokens(tone, scene), painted(body, "background"));
      const share = Number(/ (\d+)%, transparent/.exec(body)?.[1] ?? 100) / 100;
      return over([r, g, b, a * share], ground);
    };
    for (const scene of SCENES) {
      for (const tone of TONES) {
        for (const ground of SURFACES[tone]) {
          const work = seen('[data-state="work"]', tone, scene, ground);
          const rest = seen("", tone, scene, ground);
          // More than the rest does, and apart from the hour it is now.
          expect(ratio(work, ground), `${scene}, ${tone}, on the card`).toBeGreaterThan(ratio(rest, ground) * 1.25);
          expect(ratio(work, seen('[data-state="now"]', tone, scene, ground)), `${scene}, ${tone}, beside now`).toBeGreaterThan(1.5);
        }
      }
    }
  });

  it("a tile that waits for Windows keeps its words, only its glyph breathes (KD-501)", () => {
    const file = "src/control/ControlCenter.css";
    const css = readFileSync(file, "utf8").replace(/\/\*[^]*?\*\//g, "");
    const rules = [...css.matchAll(/([^{}]*\[data-pending\][^{}]*)\{([^{}]*)\}/g)].map(([, on = "", body = ""]) => ({ on: on.trim(), body }));
    const faded = rules.filter(({ body }) => /opacity|filter|animation/.test(body));
    // Its breath, and how it stands with reduced motion.
    expect(faded.map(({ on }) => on)).toEqual([".cc-tile[data-pending] > svg", ".cc-tile[data-pending] > svg"]);
    const breath = css.slice(css.indexOf("@keyframes cc-tile-waiting"), css.indexOf(".cc-tile-split"));
    const least = Math.min(...[...`${breath}${faded.map(({ body }) => body).join("")}`.matchAll(/opacity:\s*([\d.]+)/g)].map(([, share]) => Number(share)));
    const words = rules.find(({ on }) => on.includes(".cc-tile-name"))?.body ?? "";
    for (const tone of TONES) {
      const map = tokens(tone, design.sceneDefault);
      const quiet = resolve(map, painted(words, "color"));
      const [r, g, b, a] = resolve(map, painted(rule(file, ".cc-tile"), "color"));
      // The panel's glass has as much of the guard as its quietest words
      // need, 4.5:1. On every ground where they have that, the glyph has 3:1.
      let judged = 0;
      for (let grey = 0; grey < 256; grey++) {
        const ground: Rgba = [grey, grey, grey, 1];
        if (ratio(quiet, ground) < 4.5 || (tone === "light") !== grey > 127) continue;
        judged++;
        expect(ratio(over([r, g, b, a * least], ground), ground), `${tone} on ${String(grey)}`).toBeGreaterThanOrEqual(3);
      }
      expect(judged, tone).toBeGreaterThan(20);
    }
  });

  it("the words of a song on its way out are never faded, only its cover (KD-502)", () => {
    for (const file of ["src/island/Island.css", "src/widgets/widgets.css", "src/dock/DockWidgets.css"]) {
      const css = readFileSync(file, "utf8").replace(/\/\*[^]*?\*\//g, "");
      const rules = [...css.matchAll(/([^{}]*\[data-changing\][^{}]*)\{([^{}]*)\}/g)].map(([, on = "", body = ""]) => ({ on: on.trim(), body }));
      const words = rules.filter(({ on }) => on.endsWith("-title"));
      expect(words, file).toHaveLength(1);
      // The ink every glass is measured for, also where the words are small.
      expect(painted(words[0]?.body ?? "", "color"), file).toBe("var(--kd-ink-secondary)");
      const faded = rules.filter(({ body }) => /opacity|filter/.test(body)).flatMap(({ on }) => on.split(/,(?![^(]*\))/));
      expect(faded.length, file).toBeGreaterThan(0);
      for (const one of faded) expect(one, file).toMatch(/-art(?::has\([^)]*\))?$/);
    }
  });
});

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

// A tile's ring or bar in the dock while its texts have help (KD-545): its
// track was the glass's own colour, on a tile of that colour. The grounds are
// what test Windows showed there.
describe.each(SCENES)("a dock tile's track where the texts have help, in %s", (scene) => {
  const css = readFileSync("src/dock/DockWidgets.css", "utf8");
  const share = /:root\[data-help\] \.dock-w\.dock-w \{[^}]*--kd-fill-track: rgb\(from var\(--kd-ink-primary\) r g b \/ (\d+)%\)/.exec(css);

  it.each<[Tone, Rgba, number, string]>([
    ["dark", [13, 19, 31, 1], 2.5, "--kd-accent-hi"],
    ["light", [223, 213, 186, 1], 1.95, "--kd-accent-mark-on-light"],
  ])("%s", (tone, tile, seen, accent) => {
    const map = tokens(tone, scene);
    const ink = resolve(map, "var(--kd-ink-primary)");
    const track = over([ink[0], ink[1], ink[2], Number(share?.[1] ?? 0) / 100], tile);
    expect(ratio(track, tile), "an empty ring").toBeGreaterThanOrEqual(seen);
    // legible.css has the accent a step nearer to the ink there.
    const own = resolve(map, `var(${accent})`);
    const mark = over([own[0], own[1], own[2], 0.7], ink);
    expect(ratio(mark, track), "what is filled").toBeGreaterThanOrEqual(3);
  });
});

// Words in the light ink on an accent came out at 0.755 to 0.78 of what is
// worked out on test Windows: 4.3 of 5.63 (KD-548). The dark ink keeps more.
describe.each(SCENES)("words on the accent in the light look, in %s", (scene) => {
  const map = tokens("light", scene);
  const get = (name: string) => resolve(map, `var(${name})`);

  it.each([
    ["a tile or a main button", "--kd-accent-tile", "--kd-accent-on-tile"],
    ["what is picked", "--kd-accent-mark", "--kd-accent-on-mark"],
  ])("read as the screen shows them: %s", (_, fill, ink) => {
    const drawn = luminance(get(ink)) > luminance(get(fill)) ? 0.755 : 0.86;
    expect(ratio(get(ink), get(fill)) * drawn).toBeGreaterThanOrEqual(4.5);
  });
});

it("no words stand on the accent as Figma has it, which is lighter", () => {
  const found = globSync("src/**/*.css").filter((file) => !/tokens\.css|forced\.css/.test(file) && readFileSync(file, "utf8").includes("var(--kd-accent-chip)"));
  expect(found).toEqual([]);
});

/** A colour in CIELAB, under daylight (D65). */
function lab([r, g, b]: Rgba): [number, number, number] {
  const [lr, lg, lb] = [r, g, b].map((c) => {
    const s = c / 255;
    return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  }) as [number, number, number];
  const f = (t: number) =>
    t > 216 / 24389 ? Math.cbrt(t) : ((24389 / 27) * t + 16) / 116;
  const x = f((0.4124564 * lr + 0.3575761 * lg + 0.1804375 * lb) / 0.95047);
  const y = f(0.2126729 * lr + 0.7151522 * lg + 0.072175 * lb);
  const z = f((0.0193339 * lr + 0.119192 * lg + 0.9503041 * lb) / 1.08883);
  return [116 * y - 16, 500 * (x - y), 200 * (y - z)];
}

/** How far apart two colours look (CIEDE2000): about 2 is the least most
 * eyes tell. */
function apart(
  [l1, a1, b1]: [number, number, number],
  [l2, a2, b2]: [number, number, number],
): number {
  const rad = Math.PI / 180;
  const grey = (c: number) => Math.sqrt(c ** 7 / (c ** 7 + 25 ** 7));
  const stretch = 1.5 - grey((Math.hypot(a1, b1) + Math.hypot(a2, b2)) / 2) / 2;
  const [c1, c2] = [Math.hypot(a1 * stretch, b1), Math.hypot(a2 * stretch, b2)];
  const hue = (a: number, b: number) =>
    (Math.atan2(b, a * stretch) / rad + 360) % 360;
  const [h1, h2] = [hue(a1, b1), hue(a2, b2)];
  const turn = ((h2 - h1 + 540) % 360) - 180;
  const h = (h1 + turn / 2 + 360) % 360;
  const [l, c] = [(l1 + l2) / 2, (c1 + c2) / 2];
  const t =
    1 -
    0.17 * Math.cos((h - 30) * rad) +
    0.24 * Math.cos(2 * h * rad) +
    0.32 * Math.cos((3 * h + 6) * rad) -
    0.2 * Math.cos((4 * h - 63) * rad);
  const dl = (l2 - l1) / (1 + (0.015 * (l - 50) ** 2) / Math.sqrt(20 + (l - 50) ** 2));
  const dc = (c2 - c1) / (1 + 0.045 * c);
  const dh = (2 * Math.sqrt(c1 * c2) * Math.sin((turn / 2) * rad)) / (1 + 0.015 * c * t);
  const bend = -2 * grey(c) * Math.sin(60 * Math.exp(-(((h - 275) / 25) ** 2)) * rad);
  return Math.sqrt(dl ** 2 + dc ** 2 + dh ** 2 + bend * dc * dh);
}

describe("the Scenes in the light look", () => {
  // Each mark was made dark enough by itself, and Game and Chill came out
  // the same red (KD-275).
  it("have marks at least 10 apart, any two of them", () => {
    const marks = SCENES.map((scene): [Scene, [number, number, number]] => [
      scene,
      lab(resolve(tokens("light", scene), "var(--kd-accent-mark)")),
    ]);
    const close = marks.flatMap(([one, a], i) =>
      marks
        .slice(i + 1)
        .map(([other, b]) => ({ pair: `${one} and ${other}`, by: apart(a, b) }))
        .filter(({ by }) => by < 10),
    );
    expect(close).toEqual([]);
  });

  it("are measured as the CIEDE2000 paper does", () => {
    // Pairs 1, 7 and 25 of Sharma, Wu and Dalal's test data.
    expect(apart([50, 2.6772, -79.7751], [50, 0, -82.7485])).toBeCloseTo(2.0425, 4);
    expect(apart([50, 0, 0], [50, -1, 2])).toBeCloseTo(2.3669, 4);
    expect(apart([60.2574, -34.0099, 36.2677], [60.4626, -34.1751, 39.4387])).toBeCloseTo(1.2644, 4);
  });
});
