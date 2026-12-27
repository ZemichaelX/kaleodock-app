// Whether the help a widget's texts get right behind them is as strong as the
// core reckons it (KD-484, src/glass/patch.ts, kaleo_core::glass,
// TextLook::help): measured on the pixels a browser draws, not on the colours
// the styles name. The shade it had before followed the letters, was a
// quarter of that at most, and the texts it was for couldn't be read.
//
// Run by scripts/readable.mjs, on the same faces.

import { mkdtempSync } from "node:fs";
import { join } from "node:path";
import { browser } from "./faces.mjs";

/** What the core asked for over the pictures it was wrong on: 23 to 42%. */
const ASKED = 40;
/** Each in a browser of its own: one draws only the page in front. */
const BROWSERS = 2;
/** Faces of any size, on one screen of the browser's page. */
const SHARE = 24;

export async function helped(lines, folder, url) {
  const faces = [...lines].sort().map((line) => JSON.parse(line)).filter(({ place, kind, component }) => "SML".includes(place) && (kind ?? component));
  const found = new Set();
  const shares = [];
  let next = 0;
  await Promise.all(Array.from({ length: BROWSERS }, async () => {
    const chrome = await browser(mkdtempSync(join(folder, "help-")));
    try {
      const page = await chrome.open(url, "window.readable");
      while (next < faces.length) {
        const part = faces.slice(next, next + SHARE);
        next += SHARE;
        await page(`readable.draw(${JSON.stringify(part.map(({ place, html, root }) => ({ place, html, root })))}, "desktop")`);
        for (const [tone, crisp] of [["light", true], ["dark", true], ["light", false], ["dark", false]]) {
          await page(`readable.help(${String(ASKED)}, "${tone}", ${String(crisp)})`);
          // Only on Auto: a panel's colours are mixed with the ink for it.
          for (const [at, words] of crisp ? [] : (await page("readable.coloured()")).entries()) {
            const { kind, component, place } = part[at];
            for (const word of words) found.add(`${kind ?? component} ${place}, "${word.slice(0, 30)}", ${tone}: in a colour of its own where it has help, and the core reckons it in the full ink`);
          }
          const read = await page(`readable.arrives("${await page.shot()}")`);
          read.forEach((texts, at) => {
            const { kind, component, place } = part[at];
            for (const { words, share } of texts) {
              shares.push(share);
              if (share < ASKED) found.add(`${kind ?? component} ${place}, "${words.slice(0, 30)}", ${tone}, ${crisp ? "on its panel" : "with its patch"}: ${share.toFixed(0)}% of the glass's colour behind it where ${String(ASKED)}% was asked for`);
            }
          });
        }
      }
    } finally {
      await chrome.close();
    }
  }));
  // Nothing measured is no pass.
  if (shares.length === 0) found.add("no text was measured");
  return { lines: [...found].sort(), said: `help behind ${String(shares.length)} spots of the widgets' texts: ${String(ASKED)}% asked, ${shares.reduce((least, one) => Math.min(least, one), Infinity).toFixed(0)}% at least` };
}
