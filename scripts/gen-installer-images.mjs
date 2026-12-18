// Renders the installer's Welcome/Finish side image and page header: the Fan
// mark on a soft Four petals backdrop, off-white #F7F5F0 with ink #16181B.
// One of each per display scale, at the exact pixel size the installer shows
// it (src-tauri/nsis/images/sizes.json, measured on Windows), so Windows
// never stretches them. Writes 24-bit BMPs, which is what NSIS reads, and
// images.nsh, which picks the right ones when the installer starts.
//
// Sources: the Fan mark is the scene fan from design/brand/app-icon/source/kaleo-app-icon.svg
// without its dark tile; the backdrop is the "Four petals" desktop wallpaper
// (Figma, Wallpapers page, "Desktop - 01 - Four petals"): its full-size image
// fill, design/brand/four-petals-1920x1080.png, so even the 300% images take
// the petals at about their own size.
//
// Run: node scripts/gen-installer-images.mjs   (needs playwright and Chromium)
import { readFile, writeFile, mkdir } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const out = join(root, 'src-tauri/nsis/images');
const paper = '#F7F5F0';
const ink = '#16181B';

// The fan: the icon's five scene bars around their pivot, for a light ground.
const icon = await readFile(join(root, 'design/brand/app-icon/source/kaleo-app-icon.svg'), 'utf8');
const fanDefs = icon.match(/<g transform="translate\(9 9\) scale\(\.82\)"><defs>([\s\S]*?)<\/defs>/)?.[1];
const fanBars = icon.match(/<g style="isolation:isolate">([\s\S]*?)<\/g><circle/)?.[1];
if (!fanDefs || !fanBars) throw new Error('The Fan mark was not found in kaleo-app-icon.svg');
const fan = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="9 2 82 89"><defs>${fanDefs}</defs>${fanBars.replaceAll(
  'mix-blend-mode:screen',
  'mix-blend-mode:normal',
)}<circle cx="22.5" cy="77.5" r="3.4" fill="${ink}"/></svg>`;
const fanUri = `data:image/svg+xml;base64,${Buffer.from(fan).toString('base64')}`;
const petals = await readFile(join(root, 'design/brand/four-petals-1920x1080.png'));
const petalsUri = `data:image/png;base64,${petals.toString('base64')}`;
// The designs below were drawn on the 480 x 300 wallpaper frame, which shows
// the 1920 x 1080 image scaled to cover it (by 300 / 1080) and cropped at the
// sides. FRAME converts frame sizes to image sizes; PETALS is where the petals
// sit in the image.
const FRAME = 300 / 1080;
const PETALS = { x: (305 + (1920 * FRAME - 480) / 2) / FRAME, y: 214 / FRAME };

/**
 * One image: the petals scaled and softened, washed toward the paper colour
 * where the mark sits, and the mark on top. Positions in image pixels.
 */
function page({ width, height, petalsScale, petalsAt, petalsOpacity, blur, wash, mark }) {
  const fit = petalsScale * FRAME;
  const bgW = 1920 * fit;
  const bgH = 1080 * fit;
  const bgX = petalsAt.x - PETALS.x * fit;
  const bgY = petalsAt.y - PETALS.y * fit;
  return `<!doctype html><html><head><style>
    html, body { margin: 0; width: ${width}px; height: ${height}px; overflow: hidden; background: ${paper}; }
    .petals { position: absolute; inset: 0; background: url(${petalsUri}) no-repeat;
      background-size: ${bgW}px ${bgH}px; background-position: ${bgX}px ${bgY}px;
      opacity: ${petalsOpacity}; filter: blur(${blur}px) saturate(0.9); }
    .wash { position: absolute; inset: 0; background: ${wash}; }
    .mark { position: absolute; left: ${mark.x}px; top: ${mark.y}px; width: ${mark.size}px; height: ${mark.size}px; }
  </style></head><body>
    <div class="petals"></div><div class="wash"></div>
    <img class="mark" src="${fanUri}" alt="">
  </body></html>`;
}

// The design at 100%. Other scales place everything by the same proportions.
const DESIGNS = {
  // Welcome and Finish pages, left column.
  side: {
    width: 164,
    height: 314,
    petalsScale: 1.25,
    petalsAt: { x: 92, y: 252 },
    petalsOpacity: 0.55,
    wash: `linear-gradient(180deg, ${paper} 0%, ${paper}E6 38%, ${paper}00 70%)`,
    mark: { x: 36, y: 60, size: 92 },
  },
  // Header of the other pages.
  header: {
    width: 150,
    height: 57,
    petalsScale: 0.42,
    petalsAt: { x: 118, y: 34 },
    petalsOpacity: 0.5,
    wash: `linear-gradient(90deg, ${paper} 0%, ${paper}CC 45%, ${paper}00 75%)`,
    mark: { x: 10, y: 7, size: 43 },
  },
};

/** The design laid out for a control of `width` x `height` pixels. */
function scaled(design, width, height) {
  const sx = width / design.width;
  const sy = height / design.height;
  const k = Math.min(sx, sy);
  return {
    ...design,
    width,
    height,
    petalsScale: design.petalsScale * sy,
    petalsAt: { x: design.petalsAt.x * sx, y: design.petalsAt.y * sy },
    blur: 0.6 * k,
    mark: { x: Math.round(design.mark.x * sx), y: Math.round(design.mark.y * sy), size: Math.round(design.mark.size * k) },
  };
}

const sizes = JSON.parse(await readFile(join(out, 'sizes.json'), 'utf8')).scales;
const scales = Object.keys(sizes)
  .map(Number)
  .sort((a, b) => a - b);
const IMAGES = {};
for (const scale of scales) {
  for (const kind of ['side', 'header']) {
    const [width, height] = sizes[scale][kind];
    IMAGES[`${kind}-${scale}.bmp`] = scaled(DESIGNS[kind], width, height);
  }
}

/**
 * NSIS code that extracts, for the control size in pixels, the smallest image
 * at least that big: the exact one at a measured scale, otherwise one Windows
 * shrinks to fit. Only above the largest scale is there nothing to shrink.
 */
function picker(kind, target) {
  const lines = [`!macro KALEO_PICK_${kind.toUpperCase()} WIDTH HEIGHT`];
  scales.forEach((scale, i) => {
    const [w, h] = sizes[scale][kind];
    const file = `"/oname=${target}" "\${TAURIDIR}\\nsis\\images\\${kind}-${scale}.bmp"`;
    if (i === scales.length - 1) {
      lines.push('  ${Else}', `    File ${file}`, '  ${EndIf}');
    } else {
      lines.push(`  \${${i === 0 ? 'If' : 'ElseIf'}} \${WIDTH} <= ${w}`, `  \${AndIf} \${HEIGHT} <= ${h}`, `    File ${file}`);
    }
  });
  lines.push('!macroend');
  return lines.join('\n');
}

/** A 24-bit, bottom-up BMP: BITMAPFILEHEADER + BITMAPINFOHEADER + BGR rows. */
function bmp(width, height, rgba) {
  const stride = Math.ceil((width * 3) / 4) * 4;
  const size = 54 + stride * height;
  const buf = Buffer.alloc(size);
  buf.write('BM', 0, 'ascii');
  buf.writeUInt32LE(size, 2);
  buf.writeUInt32LE(54, 10);
  buf.writeUInt32LE(40, 14);
  buf.writeInt32LE(width, 18);
  buf.writeInt32LE(height, 22);
  buf.writeUInt16LE(1, 26);
  buf.writeUInt16LE(24, 28);
  buf.writeUInt32LE(stride * height, 34);
  buf.writeInt32LE(2835, 38); // 72 dpi
  buf.writeInt32LE(2835, 42);
  for (let y = 0; y < height; y += 1) {
    const row = 54 + (height - 1 - y) * stride;
    for (let x = 0; x < width; x += 1) {
      const i = (y * width + x) * 4;
      buf[row + x * 3] = rgba[i + 2];
      buf[row + x * 3 + 1] = rgba[i + 1];
      buf[row + x * 3 + 2] = rgba[i];
    }
  }
  return buf;
}

const require = createRequire(import.meta.url);
const { chromium } = require('playwright');
const browser = await chromium.launch();
await mkdir(out, { recursive: true });
for (const [name, spec] of Object.entries(IMAGES)) {
  const tab = await browser.newPage({ viewport: { width: spec.width, height: spec.height }, deviceScaleFactor: 1 });
  await tab.setContent(page(spec));
  await tab.waitForLoadState('load');
  const png = await tab.screenshot({ type: 'png' });
  const rgba = await tab.evaluate(async (b64) => {
    const img = new Image();
    img.src = `data:image/png;base64,${b64}`;
    await img.decode();
    const canvas = document.createElement('canvas');
    canvas.width = img.width;
    canvas.height = img.height;
    const ctx = canvas.getContext('2d');
    ctx.drawImage(img, 0, 0);
    return Array.from(ctx.getImageData(0, 0, img.width, img.height).data);
  }, png.toString('base64'));
  for (let i = 0; i < rgba.length; i += 4) {
    if (rgba[i] === 255 && rgba[i + 1] === 255 && rgba[i + 2] === 255) {
      throw new Error(`${name} has a pure white #FFFFFF pixel, which the design rules forbid`);
    }
  }
  await writeFile(join(out, name), bmp(spec.width, spec.height, rgba));
  // PNG copies to look at, only when asked for.
  if (process.env.KALEO_PREVIEW_DIR) {
    await writeFile(join(process.env.KALEO_PREVIEW_DIR, name.replace('.bmp', '.png')), png);
  }
  await tab.close();
}
await browser.close();

await writeFile(
  join(out, 'images.nsh'),
  [
    '; Generated by scripts/gen-installer-images.mjs from sizes.json. Do not edit.',
    '; Each macro extracts, for a control size in pixels, the smallest image at',
    '; least that big, under the name Modern UI loads it from.',
    picker('side', '$PLUGINSDIR\\modern-wizard.bmp'),
    picker('header', '$PLUGINSDIR\\modern-header.bmp'),
    '',
  ].join('\n'),
);
console.log(`${Object.keys(IMAGES).length} images and images.nsh written to src-tauri/nsis/images`);
