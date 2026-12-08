// Renders every app icon from design/brand/kaleo-app-icon.svg (copied from
// ZemichaelX/kaleodock-site, public/brand/kaleo-app-icon.svg).
//
// Chromium does the rasterising because the mark uses mix-blend-mode, which
// most SVG converters ignore. The .ico holds 32-bit BMP entries below 256 px
// (what NSIS and older shell code paths read reliably) and a PNG entry at 256.
//
// Run: node scripts/gen-icons.mjs   (needs the playwright package and Chromium)
import { readFile, writeFile, mkdir } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const source = join(root, 'design/brand/kaleo-app-icon.svg');
const out = join(root, 'src-tauri/icons');

// Every size Windows asks an .ico for, 16 to 256 (shell, title bar, Start,
// taskbar, Alt+Tab and Explorer views at 100% to 400% scale).
const ICO_SIZES = [16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 128, 256];

const PNGS = {
  '32x32.png': 32,
  '128x128.png': 128,
  '128x128@2x.png': 256,
  'icon.png': 512,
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

const svg = await readFile(source, 'utf8');
if (/#f{6}\b|#fff\b/i.test(svg)) {
  throw new Error('The icon uses pure white #FFFFFF, which the design rules forbid');
}

const require = createRequire(import.meta.url);
const { chromium } = require('playwright');
const browser = await chromium.launch();
const page = await browser.newPage();

/** Rasterises the SVG at size x size; returns raw RGBA (straight alpha) and a PNG. */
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
      const rgba = Array.from(ctx.getImageData(0, 0, size, size).data);
      const png = canvas.toDataURL('image/png').split(',')[1];
      return { rgba, png };
    },
    { markup: sized, size },
  );
  return { rgba: Uint8Array.from(result.rgba), png: Buffer.from(result.png, 'base64') };
}

/** A 32-bit BITMAPINFOHEADER + BGRA rows (bottom-up) + AND mask, as an .ico entry wants. */
function bmpEntry(size, rgba) {
  const maskStride = Math.ceil(size / 32) * 4;
  const buf = Buffer.alloc(40 + size * size * 4 + maskStride * size);
  buf.writeUInt32LE(40, 0);
  buf.writeInt32LE(size, 4);
  buf.writeInt32LE(size * 2, 8); // colour rows + mask rows
  buf.writeUInt16LE(1, 12);
  buf.writeUInt16LE(32, 14);
  buf.writeUInt32LE(size * size * 4 + maskStride * size, 20);
  let o = 40;
  for (let y = size - 1; y >= 0; y -= 1) {
    for (let x = 0; x < size; x += 1) {
      const i = (y * size + x) * 4;
      buf[o] = rgba[i + 2];
      buf[o + 1] = rgba[i + 1];
      buf[o + 2] = rgba[i];
      buf[o + 3] = rgba[i + 3];
      o += 4;
    }
  }
  for (let y = size - 1; y >= 0; y -= 1) {
    for (let x = 0; x < size; x += 1) {
      if (rgba[(y * size + x) * 4 + 3] === 0) buf[o + (x >> 3)] |= 0x80 >> (x & 7);
    }
    o += maskStride;
  }
  return buf;
}

const images = [];
for (const size of ICO_SIZES) {
  const { rgba, png } = await render(size);
  images.push({ size, data: size >= 256 ? png : bmpEntry(size, rgba) });
}
const header = Buffer.alloc(6 + 16 * images.length);
header.writeUInt16LE(0, 0);
header.writeUInt16LE(1, 2);
header.writeUInt16LE(images.length, 4);
let offset = header.length;
images.forEach(({ size, data }, n) => {
  const e = 6 + n * 16;
  header[e] = size >= 256 ? 0 : size;
  header[e + 1] = size >= 256 ? 0 : size;
  header.writeUInt16LE(1, e + 4);
  header.writeUInt16LE(32, e + 6);
  header.writeUInt32LE(data.length, e + 8);
  header.writeUInt32LE(offset, e + 12);
  offset += data.length;
});
await writeFile(join(out, 'icon.ico'), Buffer.concat([header, ...images.map((i) => i.data)]));

for (const [name, size] of Object.entries(PNGS)) {
  const file = join(out, name);
  await mkdir(dirname(file), { recursive: true });
  await writeFile(file, (await render(size)).png);
}

await browser.close();
console.log(`icon.ico (${ICO_SIZES.join(', ')}) and ${Object.keys(PNGS).length} PNGs written`);
