// Whether the letters on a widget's crisp panels have their air (KD-484): 5 px
// at least above and below them, and what is on a panel no more than 2 px
// nearer to one edge than to the other. Every widget in every size and state,
// at each of Windows' usual scales (src/readable/air.ts).
//
// Run by scripts/readable.mjs, on the same faces.

import { mkdtempSync } from "node:fs";
import { join } from "node:path";
import { browser } from "./faces.mjs";

const SCALES = [1, 1.25, 1.5, 1.75];
const SHARE = 40;

export async function aired(lines, folder, url) {
  const faces = [...lines].sort().map((line) => JSON.parse(line)).filter(({ place, kind, component }) => "SML".includes(place) && (kind ?? component));
  const found = new Set();
  let panels = 0;
  const chrome = await browser(mkdtempSync(join(folder, "air-")));
  try {
    const page = await chrome.open(url, "window.readable");
    for (const scale of SCALES) {
      await page.scale(scale);
      for (let from = 0; from < faces.length; from += SHARE) {
        const part = faces.slice(from, from + SHARE);
        const read = await page(`readable.draw(${JSON.stringify(part.map(({ place, html, root }) => ({ place, html, root })))}, "desktop"); readable.air()`);
        read.forEach(({ seen, faults }, at) => {
          panels += seen;
          const { kind, component, place } = part[at];
          for (const fault of faults) found.add(`${kind ?? component} ${place} at ${String(scale * 100)}%: ${fault}`);
        });
      }
    }
  } finally {
    await chrome.close();
  }
  // Nothing looked at is no pass.
  if (panels === 0) found.add("no panel was looked at");
  return { lines: [...found].sort(), said: `air on ${String(panels)} panels with words of the widgets, at ${SCALES.map((scale) => `${String(scale * 100)}%`).join(", ")}: ${String(found.size)} without` };
}
