// The build's wallpapers, with a made-up release.
// Run: node --test scripts/release/wallpapers.test.mjs
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, test } from "node:test";
import { deflateRawSync } from "node:zlib";
import { NotThere, fill, unzip, uploaded } from "./wallpapers.mjs";

const dir = mkdtempSync(join(tmpdir(), "wallpapers-"));
after(() => rmSync(dir, { recursive: true, force: true }));

const SCENES = ["focus", "game", "stream", "chill", "night", "code", "create"];
const entry = (file, bytes) => ({
  file,
  bytes: bytes.length,
  sha256: createHash("sha256").update(bytes).digest("hex"),
});

/** A zip as any packer writes it: one packed file, one as it is. */
function zipped(files) {
  const parts = [];
  const central = [];
  let at = 0;
  for (const [index, [name, bytes]] of [...files].entries()) {
    const method = index % 2 ? 0 : 8;
    const data = method ? deflateRawSync(bytes) : bytes;
    const local = Buffer.alloc(30);
    local.writeUInt32LE(0x04034b50, 0);
    local.writeUInt16LE(name.length, 26);
    const head = Buffer.alloc(46);
    head.writeUInt32LE(0x02014b50, 0);
    head.writeUInt16LE(method, 10);
    head.writeUInt32LE(data.length, 20);
    head.writeUInt16LE(name.length, 28);
    head.writeUInt32LE(at, 42);
    parts.push(local, Buffer.from(name), data);
    central.push(head, Buffer.from(name));
    at += 30 + name.length + data.length;
  }
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(files.size, 10);
  end.writeUInt32LE(at, 16);
  return Buffer.concat([...parts, ...central, end]);
}

/** A repository without wallpapers, a picture an earlier build left, and the release. */
function bench() {
  const root = mkdtempSync(join(dir, "repo-"));
  const release = new Map();
  const small = new Map();
  const wallpapers = ["desktop", ...SCENES].map((scene) => {
    const bytes = Buffer.from(`the real ${scene}`);
    const file = `${scene}-01.jpg`;
    release.set(file, bytes);
    small.set(`small/${scene}-one.jpg`, Buffer.from(`small ${scene} `.repeat(9)));
    return { id: `${scene}/one`, variants: { "16:9": { jpg: entry(file, bytes) } } };
  });
  const manifest = {
    defaults: {
      desktop: { light: "desktop/one", dark: "desktop/two" },
      ...Object.fromEntries(SCENES.map((scene) => [scene, `${scene}/one`])),
    },
    wallpapers,
  };
  const zip = zipped(small);
  release.set("wallpapers-small.zip", zip);
  const lists = join(root, "scripts/release/wallpapers");
  const core = join(root, "crates/core/src/wallpapers");
  const folder = join(root, "src-tauri/wallpapers");
  for (const path of [lists, core, join(folder, "small")]) mkdirSync(path, { recursive: true });
  writeFileSync(join(lists, "manifest.json"), JSON.stringify(manifest));
  writeFileSync(
    join(lists, "small.json"),
    JSON.stringify({
      zip: entry("wallpapers-small.zip", zip),
      files: [...small].map(([name, bytes]) => entry(name.slice(6), bytes)),
    }),
  );
  writeFileSync(join(core, "library.json"), "an empty list");
  writeFileSync(join(folder, "README.txt"), "none here");
  writeFileSync(join(folder, "small/focus-test.jpg"), "left over");
  const get = (file) => {
    const bytes = release.get(file);
    return bytes ? Promise.resolve(bytes) : Promise.reject(new NotThere([file]));
  };
  const has = () => ({
    pictures: readdirSync(folder, { recursive: true }).sort(),
    list: readFileSync(join(core, "library.json"), "utf8"),
  });
  return { root, release, get, has, manifest };
}

test("the build has the owner's, and nothing else", async () => {
  const { root, get, has, manifest } = bench();
  assert.equal(await fill(root, get), 16);
  const { pictures, list } = has();
  assert.equal(pictures.length, 8 + 8 + 1);
  assert.ok(!pictures.some((name) => /test|README/.test(name)));
  assert.equal(list, JSON.stringify(manifest));
});

for (const [what, spoil, error] of [
  ["not uploaded yet", (release) => release.clear(), NotThere],
  ["the zip is missing", (release) => release.delete("wallpapers-small.zip"), NotThere],
  ["one is another picture", (r) => r.set("night-01.jpg", Buffer.from("the fake night")), /SHA-256/],
  ["one is cut short", (r) => r.set("night-01.jpg", Buffer.from("the")), /3 bytes/],
]) {
  test(`${what}: the build is as it was`, async () => {
    const { root, release, get, has } = bench();
    const before = has();
    spoil(release);
    await assert.rejects(fill(root, get), error);
    assert.deepEqual(has(), before);
  });
}

test("a release names every wallpaper that wasn't uploaded, or not whole", async () => {
  const { root, release, get } = bench();
  const size = async (file) => (await get(file)).length;
  assert.equal(await uploaded(root, size), 8);
  release.set("night-01.jpg", Buffer.from("the"));
  await assert.rejects(uploaded(root, size), /night-01\.jpg .*3 bytes/);
  release.delete("night-01.jpg");
  release.delete("code-01.jpg");
  await assert.rejects(uploaded(root, size), /wallpapers-v1 .*has no code-01\.jpg, night-01\.jpg/);
  release.clear();
  await assert.rejects(uploaded(root, size), /missing 8 files/);
});

test("what isn't a zip is not read", () => {
  assert.throws(() => unzip(Buffer.from("<html>no zip here, only a page</html>")), /not a zip/);
});
