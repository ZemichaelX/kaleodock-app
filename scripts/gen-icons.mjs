// The app's icons. The design handoff (design/brand/app-icon, from the
// design-handoff branch) is the source: its kaleo-dock.ico (16 to 64 as
// 32-bit BMP, 256 as PNG; one-colour Fan at 16 and 20, as the brand asks
// below 24 px) is the exe, installer and uninstaller icon byte for byte,
// and its PNGs are used at the sizes it has. Only the sizes it has no file
// for (128 and the Microsoft Store logos, all 30 px or more, so the colour
// Fan) are rendered here from its kaleo-app-icon.svg.
//
// Chromium does the rasterising because the mark uses mix-blend-mode, which
// most SVG converters ignore.
//
// Run: node scripts/gen-icons.mjs   (needs the playwright package and Chromium)
import { copyFile, readFile, writeFile, mkdir } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const brand = join(root, 'design/brand/app-icon');
const source = join(brand, 'source/kaleo-app-icon.svg');
const out = join(root, 'src-tauri/icons');

// Taken from the handoff as they are.
const COPIED = {
  'icon.ico': 'kaleo-dock.ico',
  '32x32.png': 'app-icon/kaleo-dock-32.png',
  '128x128@2x.png': 'app-icon/kaleo-dock-256.png',
  'icon.png': 'app-icon/kaleo-dock-512.png',
};

// Rendered: sizes the handoff has no file for.
const PNGS = {
  '128x128.png': 128,
  // Microsoft Store package logos, named as Tauri expects them.
  'Square30x30Logo.png': 30,
  'Square44x44Logo.png': 44,
  'Square71x71Logo.png': 71,
  'Square89x89Logo.png': 89,
  'Square107x107Logo.png': 107,
  'Square142x142Logo.png': 142,
  'Square150x150Logo.png': 150,
  'Square284x284Logo.png': 284,
  'Square310x310Logo.png': 310,
  'StoreLogo.png': 50,
  // Partner Center listing logo (1:1, 300 x 300).
  'store/StoreListing300x300.png': 300,
};

for (const [name, from] of Object.entries(COPIED)) await copyFile(join(brand, from), join(out, name));

const svg = await readFile(source, 'utf8');
if (/#f{6}\b|#fff\b/i.test(svg)) {
  throw new Error('The icon uses pure white #FFFFFF, which the design rules forbid');
}

const require = createRequire(import.meta.url);
const { chromium } = require('playwright');
const browser = await chromium.launch();
const page = await browser.newPage();

/** Rasterises the SVG at size x size as a PNG. */
async function render(size) {
  const sized = svg.replace('<svg ', `<svg width="${size}" height="${size}" `);
  const result = await page.evaluate(
    async ({ markup, size }) => {
      const img = new Image();
      img.src = `data:image/svg+xml;base64,${btoa(markup)}`;
      await img.decode();
      const canvas = document.createElement('canvas');
      canvas.width = size;
      canvas.height = size;
      const ctx = canvas.getContext('2d');
      ctx.drawImage(img, 0, 0, size, size);
      return canvas.toDataURL('image/png').split(',')[1];
    },
    { markup: sized, size },
  );
  return Buffer.from(result, 'base64');
}

for (const [name, size] of Object.entries(PNGS)) {
  const file = join(out, name);
  await mkdir(dirname(file), { recursive: true });
  await writeFile(file, await render(size));
}

await browser.close();
console.log(`${Object.keys(COPIED).length} icons copied from the handoff, ${Object.keys(PNGS).length} PNGs rendered`);
