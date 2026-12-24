// Whether every face is laid out by the widgets' own rules
// (docs/widget-layout-rules.md, src/readable/layout.ts):
//
// - Every widget's title is on one line and its icon 16 px (KD-227, KD-236).
// - The big number stands right under it, a chip 8 px under the number
//   (KD-235, KD-237).
// - No word of ours alone on a last line (KD-245).
//
// Run by scripts/readable.mjs, on the same faces.

export async function crooked(lines, chrome, url) {
  const faces = [...lines].sort().map((line) => JSON.parse(line));
  const pages = await Promise.all([0, 1].map(() => chrome.open(url, "window.readable")));
  const share = 40;
  const found = new Set();
  let next = 0;
  await Promise.all(pages.map(async (page) => {
    while (next < faces.length) {
      const from = next;
      next += share;
      const part = faces.slice(from, from + share);
      const read = await page(`readable.draw(${JSON.stringify(part.map(({ place, html, root }) => ({ place, html, root })))}, "desktop"); readable.lay()`);
      read.forEach((faults, at) => {
        const { kind, component, place } = part[at];
        for (const [rule, what] of faults) {
          const name = kind ?? component ?? "a page";
          found.add(`${rule}: ${name} ${place}, ${what}`);
        }
      });
    }
  }));
  const all = [...found].sort();
  return { lines: all, said: `${faces.length} faces, ${all.length} laid out unlike the rest` };
}
