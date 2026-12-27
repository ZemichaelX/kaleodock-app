// Whether every face is laid out by the widgets' own rules
// (docs/widget-layout-rules.md, src/readable/layout.ts):
//
// - Every widget's title is on one line and its icon 16 px (KD-227, KD-236).
// - A widget with a title at one size has it at every size (KD-250, KD-256).
// - The big number stands right under it, a chip 8 px under the number
//   (KD-235, KD-237).
// - Rows are 0, 4 or more px apart, and tabs fill their bar (KD-251, KD-257).
// - One thing has one sign: a title has the same at S, M and L (KD-278). What
//   comes after the name's first word is its state, as in wifi-off.
// - No word of ours alone on a last line (KD-245), none cut, and no line
//   taller than its box (KD-231, KD-239, KD-244).
// - A line trimmed to its capitals leaves room for tails where it is cut.
// - A button looks different under the pointer, and again while it is
//   pressed (KD-230).
// - Over a desktop icon every text of a widget lies on one of its covers
//   (KD-462, src/glass/cover.ts).
//
// Run by scripts/readable.mjs, on the same faces.

/** Why a look may stay as it is. */
const MAY = {
  "hover: .app": "it grows under the pointer (src/dock/magnify.ts)",
  "hover: .app.app-more": "as the apps beside it",
  "hover: .app.app-search": "as the apps beside it",
  "hover: .app.app-start": "as the apps beside it",
  "hover: .menu-row": "the pointer takes the keyboard's place there with it (Menu.tsx)",
};

/** Faces that say what they are without a title, and how. */
const UNTITLED = {
  "calculator.L": "its keys",
  "month.S": "the month's own name",
  "quoteOfTheDay.S": "the quote",
  "search.L": "its field",
  "search.M": "its field",
  "stickyNote.M": "it is a piece of paper",
  "stickyNote.S": "it is a piece of paper",
  "waveform.L": "the song",
  "waveform.M": "the song",
};

/** Whose number stands on the line its chart does, with the calm area above both (docs/widget-layout-rules.md, "Chart row"; Figma 171:1204, size M). */
const ON_THE_CHART = new Set(["sun.M"]);

/** Whose sign says how things stand: the weather itself, and what the sound comes from. */
const SAYS = new Set(["weather", "WeatherWidget", "audioOutput", "OutputWidget"]);

export async function crooked(lines, chrome, url) {
  const faces = [...lines].sort().map((line) => JSON.parse(line));
  const pages = await Promise.all([0, 1].map(() => chrome.open(url, "window.readable")));
  const share = 40;
  const found = new Set();
  const titles = new Map();
  const signs = new Map();
  const looks = new Map();
  let next = 0;
  await Promise.all(pages.map(async (page) => {
    while (next < faces.length) {
      const from = next;
      next += share;
      const part = faces.slice(from, from + share);
      const read = await page(`readable.draw(${JSON.stringify(part.map(({ place, html, root }) => ({ place, html, root })))}, "desktop"); [readable.lay(), readable.signs(), readable.bare()]`);
      read[1].forEach((one, at) => {
        const { kind, component, place } = part[at];
        if (!one || SAYS.has(kind ?? component)) return;
        const [title, sign] = one;
        const key = `${kind ?? component ?? "a page"}, "${title}"`;
        if (!signs.has(key)) signs.set(key, new Map());
        const places = signs.get(key);
        const thing = sign.split("-")[0];
        if (!places.has(thing)) places.set(thing, `${sign} at ${place}`);
      });
      read[2].forEach((words, at) => {
        const { kind, component, place } = part[at];
        for (const text of words) found.add(`cover: ${kind ?? component ?? "a page"} ${place}, "${text}" lies on no box, so a desktop icon's name would run through it`);
      });
      read[0].forEach(({ titled, faults }, at) => {
        const { kind, component, place } = part[at];
        if (kind && "SML".includes(place)) {
          if (!titles.has(kind)) titles.set(kind, new Map());
          titles.get(kind).set(place, titles.get(kind).get(place) || titled);
        }
        for (const [rule, what] of faults) {
          if (rule === "number" && ON_THE_CHART.has(`${kind}.${place}`)) continue;
          const name = kind ?? component ?? "a page";
          // One line for a look, however many buttons have it.
          const look = /^(?:hover|press)$/.test(rule) ? what.split(" (")[0] : null;
          if (look !== null) {
            const at = `${rule}: ${look}`;
            if (MAY[at]) continue;
            if (!looks.has(at)) looks.set(at, new Set());
            looks.get(at).add(`${name} ${place}${what.slice(look.length).replace(/: the same .*$/, "")}`);
            continue;
          }
          found.add(`${rule}: ${name} ${place}, ${what}`);
        }
      });
    }
  }));
  for (const [kind, at] of titles) {
    if (![...at.values()].includes(true)) continue;
    for (const [place, has] of at) if (!has && !UNTITLED[`${kind}.${place}`]) found.add(`header: ${kind} ${place} has no title, and its other sizes do`);
  }
  for (const [title, things] of signs) if (things.size > 1) found.add(`sign: ${title} has two, ${[...things.values()].sort().join(" and ")}`);
  const all = [
    ...found,
    ...[...looks].map(([look, on]) => {
      const [one, ...more] = [...on].sort();
      return `${look} looks the same as at rest, as in ${one}${more.length > 0 ? ` and ${String(more.length)} more` : ""}`;
    }),
  ].sort();
  return { lines: all, said: `${faces.length} faces, ${all.length} laid out unlike the rest` };
}
