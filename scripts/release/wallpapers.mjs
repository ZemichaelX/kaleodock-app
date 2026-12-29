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
//
// A release also asks for every file the app downloads later, without
// downloading it: one that wasn't uploaded, or only in part, is named here
// and not found by a buyer.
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
const [REPOSITORY, TAG] = RELEASE.replace("https://github.com/", "").split("/releases/download/");
const NAMED = `the release ${TAG} in ${REPOSITORY}`;

/** The release doesn't have these files. */
export class NotThere extends Error {
  constructor(files) {
    const [first, ...more] = files;
    super(
      more.length > 4
        ? `${NAMED} is missing ${files.length} files, ${first} among them`
        : `${NAMED} has no ${files.join(", ")}`,
    );
    this.files = files;
  }
}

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

async function ask(file, method, take) {
  for (let left = 2; ; left -= 1) {
    try {
      const answer = await fetch(`${RELEASE}/${file}`, { method });
      if (answer.status === 404) throw new NotThere([file]);
      if (!answer.ok) throw new Error(`${file}: GitHub says ${answer.status}`);
      return await take(answer);
    } catch (err) {
      if (err instanceof NotThere || left === 0) throw err;
      await new Promise((again) => setTimeout(again, 5000));
    }
  }
}

const download = (file) =>
  ask(file, "GET", async (answer) => Buffer.from(await answer.arrayBuffer()));
const size = (file) =>
  ask(file, "HEAD", (answer) => Number(answer.headers.get("content-length")));

/** Every one of `files` through `get`; if any aren't there, all of them named. */
async function all(files, get) {
  const got = new Map();
  const missing = [];
  const waiting = [...files];
  const work = async () => {
    for (let file = waiting.shift(); file !== undefined; file = waiting.shift()) {
      try {
        got.set(file, await get(file));
      } catch (err) {
        if (!(err instanceof NotThere)) throw err;
        missing.push(...err.files);
      }
    }
  };
  await Promise.all(Array.from({ length: 8 }, work));
  if (missing.length > 0) throw new NotThere(missing.sort());
  return got;
}

/** Whether the release has all of the pack: the zip, and every picture the app downloads later, whole. */
export async function uploaded(root, get = size) {
  const { wallpapers } = json(join(root, "scripts/release/wallpapers/manifest.json"));
  const { zip } = json(join(root, "scripts/release/wallpapers/small.json"));
  const later = [zip, ...wallpapers.flatMap((one) => Object.values(one.variants).map(({ jpg }) => jpg))];
  const sizes = await all(later.map(({ file }) => file), get);
  for (const { file, bytes } of later) {
    if (sizes.get(file) !== bytes) {
      throw new Error(`${file} in ${NAMED} has ${sizes.get(file)} bytes, not ${bytes}: upload it again`);
    }
  }
  return later.length;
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
  const eight = carried(manifest);
  const got = await all([...eight.map(({ file }) => file), small.zip.file], get);
  for (const jpg of eight) pictures.set(jpg.file, fits(got.get(jpg.file), jpg));
  const unpacked = unzip(fits(got.get(small.zip.file), small.zip));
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
  const root = resolve(import.meta.dirname, "../..");
  try {
    if (must) console.log(`wallpapers: all ${await uploaded(root)} files of the pack are uploaded`);
    console.log(`wallpapers: the owner's, ${await fill(root)} pictures`);
  } catch (err) {
    if (must || !(err instanceof NotThere)) {
      // Each by name, for whoever uploads them.
      if (err instanceof NotThere) console.log(`Not there:\n${err.files.join("\n")}\n`);
      console.error(`${must ? "::error title=Wallpapers::" : ""}wallpapers: ${err.message} (docs/wallpapers.md)`);
      process.exit(1);
    }
    console.log(`wallpapers: none in this build, as ${err.message}`);
  }
}
