// Whether the app can be read and used in Windows' high contrast: every face
// the tests draw, and every window, as src/styles/forced.css colours it in
// each of Windows' own contrast themes.
//
// - Every text stands out from its ground, 4.5:1, and the browser lays no
//   plate behind it.
// - A bar, dot, icon or line that shows as we draw it shows there too.
// - A button or a field we draw with a fill or an edge has one there.
// - What says it is on, chosen, busy or today looks another way when it
//   isn't, wherever it does as we draw it.
// - Every colour is one of Windows', but for pictures and the user's own.
//
// Run by scripts/readable.mjs, on the same faces.

/** Windows 11's four contrast themes: ground, text, link, off, chosen, on chosen. */
const THEMES = {
  Aquatic: ["rgb(32, 32, 32)", "rgb(255, 255, 255)", "rgb(117, 233, 252)", "rgb(166, 166, 166)", "rgb(142, 227, 240)", "rgb(38, 59, 80)"],
  Desert: ["rgb(255, 250, 239)", "rgb(61, 61, 61)", "rgb(28, 94, 117)", "rgb(103, 103, 103)", "rgb(144, 57, 9)", "rgb(255, 245, 227)"],
  Dusk: ["rgb(45, 50, 54)", "rgb(255, 255, 255)", "rgb(112, 235, 222)", "rgb(166, 166, 166)", "rgb(161, 191, 222)", "rgb(33, 45, 59)"],
  "Night sky": ["rgb(0, 0, 0)", "rgb(255, 255, 255)", "rgb(128, 128, 255)", "rgb(166, 166, 166)", "rgb(214, 180, 253)", "rgb(43, 43, 43)"],
};
const NAMES = ["--hc-ground", "--hc-ink", "--hc-link", "--hc-off", "--hc-pick", "--hc-on-pick"];
const rgb = (css) => css.match(/\d+/g).map(Number);
/** What our own look is measured over: a wallpaper on which a light tint shows. */
const WALL = [178, 188, 184, 1];

const linear = (c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
const light = ([r, g, b]) => 0.2126 * linear(r / 255) + 0.7152 * linear(g / 255) + 0.0722 * linear(b / 255);
function contrast(one, other) {
  const [hi, lo] = [light(one), light(other)].sort((a, b) => b - a);
  return (hi + 0.05) / (lo + 0.05);
}
/** Two colours one tells apart, by their light or by their hue. */
const unlike = (one, other) => [0, 1, 2].some((at) => Math.abs(one[at] - other[at]) >= 40);
const most = (list) => Math.max(1, ...list);
/** How far a part stands out from what is under it. */
const stands = (part) => most(part.paints.map((paint) => contrast(paint, part.under)));

/** States the words or the shape of the thing say too, and not only its colour. */
const SAID = new Set([
  "data-failed", // "Couldn't be read"
  "data-wrong", // the same, of an answer
  "data-sign", // a calculator's plus is a plus
  "data-quarter", // a dial's longer line
  "data-up", // "Up to date"
  "data-primary", // the button we'd press, by its words
  "data-empty", // "Write a note"
  "data-guarded", // how see-through our glass is
  "data-help", // how much of it is right behind the texts
]);
/** Shows a colour of the user's, or how warm a light is. */
const COLOURS = /^\.kl-(?:swatch|slider)\b/;

/** A text in the user's own colours: the same in every look. */
const users = (ours, theirs) => ours?.ink.join() === theirs.ink.join() && ours.ground.join() === theirs.ground.join();

/** How much a face changes when a state is turned over. */
function change({ is, other, words, inks }) {
  if (words[0] !== words[1]) return 21;
  const others = new Map(other.map((part) => [part.nth, part]));
  const moved = [];
  for (const part of is) {
    const now = others.get(part.nth);
    others.delete(part.nth);
    if (!now) moved.push(stands(part));
    else {
      if (Math.abs(part.box[0] - now.box[0]) >= 2 || Math.abs(part.box[1] - now.box[1]) >= 2) moved.push(stands(now));
      if (Math.abs(part.wide - now.wide) >= 1) moved.push(stands(part.wide > now.wide ? part : now));
      const [few, many] = part.paints.length < now.paints.length ? [part, now] : [now, part];
      many.paints.forEach((paint, at) => moved.push(contrast(paint, few.paints[at] ?? few.under)));
    }
  }
  for (const part of others.values()) moved.push(stands(part));
  inks[0].forEach((ink, at) => moved.push(inks[1][at] ? contrast(ink, inks[1][at]) : 1));
  return most(moved);
}

const ASKS = (faces, ground, theme) =>
  `readable.draw(${JSON.stringify(faces.map(({ place, html, root }) => ({ place, html, root })))}, "desktop"); readable.stand(${JSON.stringify(ground)}, ${JSON.stringify(theme)})`;

/** One line for each kind of thing that can't be read, seen or told apart. */
export async function hidden(lines, chrome, url) {
  const faces = [...lines].sort().map((line) => JSON.parse(line));
  const found = new Map();
  const cards = new Set();
  const say = (face, theme, name, what) => {
    cards.add(face);
    const key = `${name} ${what.replace(/[\d.]+:1/, "")}`;
    const { kind, component, place } = faces[face];
    if (!found.has(key)) found.set(key, `${kind ?? component ?? "the tray"} ${place}, ${name}: ${what} (${theme})`);
  };
  const looks = [["ours", WALL, {}, false], ...Object.entries(THEMES).map(([name, colours]) => [name, [...rgb(colours[0]), 1], Object.fromEntries(colours.map((colour, at) => [NAMES[at], colour])), true])];
  const pages = await Promise.all(looks.map(([, , , forced]) => chrome.open(url, "window.readable", { forced })));
  for (let from = 0; from < faces.length; from += 20) {
    const some = faces.slice(from, from + 20);
    const [ours, ...themes] = await Promise.all(looks.map(([, ground, theme], at) => pages[at](ASKS(some, ground, theme))));
    ours.forEach((mine, nth) => {
      themes.forEach((all, which) => {
        const theme = looks[which + 1][0];
        const theirs = all[nth];
        const tell = (name, what) => say(from + nth, theme, name, what);
        if (theirs.plates > 0) tell("a text", "has a plate behind it");
        for (const [at, { words, ink, ground }] of theirs.texts.entries()) {
          if (users(mine.texts[at], theirs.texts[at])) continue;
          const best = contrast(ink, ground);
          if (best < 4.5) tell(`"${words.slice(0, 30)}"`, `reads at ${best.toFixed(1)}:1`);
        }
        const now = new Map(theirs.parts.map((part) => [part.nth, part]));
        for (const part of mine.parts) {
          const other = now.get(part.nth);
          const [before, after] = [stands(part), other ? stands(other) : 1];
          if (part.leaf && before >= 1.15 && after < (before >= 2 ? 3 : Math.min(1.3, before * 0.95)) && !COLOURS.test(part.name)) tell(part.name, `stands out at ${after.toFixed(1)}:1 and at ${before.toFixed(1)}:1 as we draw it`);
          if (part.control && part.paints.length > 0 && before >= 1.05 && after < 3) tell(part.name, `has no edge or fill, ${after.toFixed(1)}:1`);
        }
        // Beside each other, as the parts of a bar and its key are.
        const marks = mine.parts.filter((part) => part.leaf && part.paints.length > 0 && now.has(part.nth));
        for (const [at, part] of marks.entries()) {
          const next = marks.slice(at + 1).find((other) => other.parent === part.parent && other.name === part.name && !part.name.endsWith(" line") && !COLOURS.test(part.name) && unlike(other.paints[0], part.paints[0]));
          if (!next) continue;
          const [one, other] = [now.get(part.nth), now.get(next.nth)];
          if (Math.abs(one.wide - other.wide) >= 1 || part.box.some((size, side) => Math.abs(size - next.box[side]) >= 3)) continue;
          const apart = contrast(one.paints[0] ?? one.under, other.paints[0] ?? other.under);
          if (apart < 1.3) tell(part.name, `looks like the one beside it, ${apart.toFixed(1)}:1`);
        }
        const turned = new Map(theirs.states.map((state) => [`${state.nth} ${state.attribute}`, state]));
        for (const state of mine.states) {
          if (SAID.has(state.attribute) || (state.off && state.attribute.startsWith("data-"))) continue;
          const same = turned.get(`${state.nth} ${state.attribute}`);
          if (state.held) {
            const held = `${state.name}:${state.attribute}`;
            for (const [at, { words, ink, ground }] of same.texts.entries()) if (contrast(ink, ground) < 4.5 && !users(state.texts[at], same.texts[at])) tell(held, `"${words.slice(0, 30)}" reads at ${contrast(ink, ground).toFixed(1)}:1`);
            const [seen, there] = [change(state), change(same)];
            if (seen >= 1.05 && there < (state.attribute === "focus" ? 3 : 1.2)) tell(held, `doesn't show, ${there.toFixed(1)}:1 and ${seen.toFixed(1)}:1 as we draw it`);
            continue;
          }
          const [before, after] = [change(state), same ? change(same) : 1];
          if (before >= 1.5 && after < (before >= 2.5 ? Math.min(3, before * 0.9) : 1.4)) tell(`${state.name}[${state.attribute}]`, `looks alike on and off, ${after.toFixed(1)}:1 and ${before.toFixed(1)}:1 as we draw it`);
        }
      });
      // The same in every theme: a colour of ours.
      const [first, ...rest] = themes.map((all) => all[nth]);
      first.parts.forEach((part) => {
        const others = rest.map(({ parts }) => parts.find((other) => other.nth === part.nth));
        part.paints.forEach((paint, at) => {
          // The browser's own button is drawn in its own system colours here.
          if (paint.slice(0, 3).every((one) => one === 0) || paint.slice(0, 3).every((one) => one === 255)) return;
          if (others.every((other) => other?.paints[at]?.join() === paint.join()) && !COLOURS.test(part.name)) say(from + nth, "all", part.name, `is in our colour ${paint.slice(0, 3).map(Math.round).join(" ")}`);
        });
      });
    });
  }
  return { lines: [...found.values()], said: `${faces.length} faces in ${Object.keys(THEMES).length} contrast themes, ${cards.size} with something that can't be made out` };
}
