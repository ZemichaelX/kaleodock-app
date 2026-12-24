// Puts the owner's wallpapers into a build. This repository has none: it is
// public, so they never go in it.
//
//   node scripts/release/wallpapers.mjs          any build
//   node scripts/release/wallpapers.mjs --must   a release
//
// They come from the release the app downloads from: the eight the installer
// carries, and wallpapers-small.zip with a small picture of every one. Each
// is kept only if its size and SHA-256 fit the owner's lists in
// scripts/release/wallpapers/ (branch design-handoff-wallpapers).
//
// Until the owner has uploaded them, any build has no library and
// says so, and a release stops. Anything else that is wrong stops both.
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { inflateRawSync } from "node:zlib";

/** The app's own address of them: it stands in one place. */
const [, RELEASE] =
  /const RELEASE: &str =\s*"(https:\/\/[^"]+)";/.exec(
    readFileSync(new URL("../../crates/core/src/wallpapers/library.rs", import.meta.url), "utf8"),
  ) ?? [];
if (!RELEASE) throw new Error("library.rs has no address of the wallpapers");

/** The release doesn't have the file. */
export class NotThere extends Error {}

const json = (path) => JSON.parse(readFileSync(path, "utf8"));

function fits(bytes, { file, bytes: size, sha256 }) {
  if (bytes.length !== size) throw new Error(`${file} has ${bytes.length} bytes, not ${size}`);
  if (createHash("sha256").update(bytes).digest("hex") !== sha256) {
    throw new Error(`${file} is not the owner's: another SHA-256`);
  }
  return bytes;
}

/** The eight: the light desktop and each Scene's own, at 16:9. */
function carried(manifest) {
  const { desktop, ...scenes } = manifest.defaults;
  return [desktop.light, ...Object.values(scenes)].map((id) => {
    const one = manifest.wallpapers.find((wallpaper) => wallpaper.id === id);
    if (!one) throw new Error(`the list has no ${id}`);
    return one.variants["16:9"].jpg;
  });
}

/** The files of a zip by name. Only the wanted ones are ever written. */
export function unzip(zip) {
  let at = zip.length - 22;
  while (at >= 0 && zip.readUInt32LE(at) !== 0x06054b50) at -= 1;
  if (at < 0) throw new Error("not a zip");
  const files = new Map();
  let entry = zip.readUInt32LE(at + 16);
  for (let left = zip.readUInt16LE(at + 10); left > 0; left -= 1) {
    const [method, packed] = [zip.readUInt16LE(entry + 10), zip.readUInt32LE(entry + 20)];
    const name = zip.readUInt16LE(entry + 28);
    const more = zip.readUInt16LE(entry + 30) + zip.readUInt16LE(entry + 32);
    const local = zip.readUInt32LE(entry + 42);
    const start = local + 30 + zip.readUInt16LE(local + 26) + zip.readUInt16LE(local + 28);
    const data = zip.subarray(start, start + packed);
    if (method !== 0 && method !== 8) throw new Error(`a zip method this can't read: ${method}`);
    files.set(
      zip.toString("utf8", entry + 46, entry + 46 + name).split("/").at(-1),
      method === 8 ? inflateRawSync(data) : data,
    );
    entry += 46 + name + more;
  }
  return files;
}

async function download(file) {
  for (let left = 2; ; left -= 1) {
    try {
      const answer = await fetch(`${RELEASE}/${file}`);
      if (answer.status === 404) throw new NotThere(`the release has no ${file}`);
      if (!answer.ok) throw new Error(`${file}: GitHub says ${answer.status}`);
      return Buffer.from(await answer.arrayBuffer());
    } catch (err) {
      if (err instanceof NotThere || left === 0) throw err;
      await new Promise((again) => setTimeout(again, 5000));
    }
  }
}

/**
 * Fills `root`'s build with the real ones. Everything is there and checked
 * before anything is written, so a build has one kind or the other.
 */
export async function fill(root, get = download) {
  const lists = join(root, "scripts/release/wallpapers");
  const manifest = json(join(lists, "manifest.json"));
  const small = json(join(lists, "small.json"));
  const pictures = new Map();
  for (const jpg of carried(manifest)) pictures.set(jpg.file, fits(await get(jpg.file), jpg));
  const unpacked = unzip(fits(await get(small.zip.file), small.zip));
  for (const one of small.files) {
    const bytes = unpacked.get(one.file);
    if (!bytes) throw new Error(`the zip has no ${one.file}`);
    pictures.set(join("small", one.file), fits(bytes, one));
  }
  const folder = join(root, "src-tauri/wallpapers");
  rmSync(folder, { recursive: true, force: true });
  mkdirSync(join(folder, "small"), { recursive: true });
  for (const [name, bytes] of pictures) writeFileSync(join(folder, name), bytes);
  const found = readdirSync(folder, { recursive: true, withFileTypes: true });
  if (found.filter((entry) => entry.isFile()).length !== pictures.size) {
    throw new Error("another picture is still in the build");
  }
  // The app's own list: what it downloads later is checked against it.
  writeFileSync(
    join(root, "crates/core/src/wallpapers/library.json"),
    readFileSync(join(lists, "manifest.json")),
  );
  return pictures.size;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const must = process.argv.includes("--must");
  try {
    const count = await fill(resolve(import.meta.dirname, "../.."));
    console.log(`wallpapers: the owner's, ${count} pictures`);
  } catch (err) {
    if (must || !(err instanceof NotThere)) {
      console.error(`wallpapers: ${err.message}`);
      process.exit(1);
    }
    console.log(`wallpapers: none in this build, as ${err.message}`);
  }
}
