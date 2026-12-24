// What stops a release before it is built, with keys made here.
// Run: node --test scripts/release/check.test.mjs
import assert from "node:assert/strict";
import { createHash, generateKeyPairSync, randomBytes, sign } from "node:crypto";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { after, test } from "node:test";
import { fromSite, licenseKey, look, notInside, signedWith, updateKey } from "./check.mjs";

const at = mkdtempSync(join(tmpdir(), "kaleo-check-test-"));
after(() => rmSync(at, { recursive: true, force: true }));
mkdirSync(join(at, "src-tauri"));
writeFileSync(join(at, "src-tauri/tauri.conf.json"), JSON.stringify({ version: "1.0.0" }));
writeFileSync(join(at, "Cargo.toml"), '[workspace.package]\nedition = "2024"\nversion = "1.0.0"\n');

const pair = generateKeyPairSync("ed25519");
const spki = pair.publicKey.export({ type: "spki", format: "der" });
const raw = spki.subarray(12);
const base64 = (text) => Buffer.from(text).toString("base64");

/** A minisign pair as `tauri signer` writes it. */
function minisignPair() {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const id = randomBytes(8);
  const key = Buffer.concat([Buffer.from("Ed"), id, publicKey.export({ type: "spki", format: "der" }).subarray(12)]);
  return {
    text: base64(`untrusted comment: minisign public key: 1\n${key.toString("base64")}\n`),
    sign(file) {
      const mine = sign(null, createHash("blake2b512").update(file).digest(), privateKey);
      const line = Buffer.concat([Buffer.from("ED"), id, mine]).toString("base64");
      return base64(`untrusted comment: x\n${line}\ntrusted comment: file:x\nabc\n`);
    },
  };
}
const update = minisignPair();

const all = {
  RELEASE_TAG: "v1.0.0",
  KALEO_LICENSE_PUBLIC_KEY: raw.toString("base64url"),
  KALEO_UPDATE_URL: "https://example.com/releases/latest/download/latest.json",
  KALEO_UPDATE_PUBLIC_KEY: update.text,
  KALEO_GITHUB_CLIENT_ID: "github-id",
  KALEO_NETLIFY_CLIENT_ID: "netlify-id",
  TAURI_SIGNING_PRIVATE_KEY: "key-SECRET",
  TAURI_SIGNING_PRIVATE_KEY_PASSWORD: "pass-SECRET",
};
const live = { env: "live", publicKey: raw.toString("base64url") };
const looked = (more = {}, answer = live, why = null) =>
  look({ ...all, ...more }, { at, site: () => Promise.resolve(answer), sign: () => why });

test("with everything set nothing stops it, and unsigned is said", async () => {
  const { version, wrong, said } = await looked();
  assert.equal(version, "1.0.0");
  assert.deepEqual(wrong, []);
  assert.match(said.join("\n"), /unsigned/);
});

test("with nothing set every name is there at once", async () => {
  const { wrong } = await look({}, { at, site: () => Promise.resolve(live), sign: () => null });
  const names = Object.keys(all).filter((name) => name !== "RELEASE_TAG");
  assert.equal(wrong.length, names.length);
  for (const name of names) assert.ok(wrong.some((line) => line.startsWith(`${name} is not set`)), name);
});

for (const [what, more, answer, why, says] of [
  ["a tag for another version", { RELEASE_TAG: "v1.0.1" }, live, null, /tag is v1\.0\.1, but the app is 1\.0\.0/],
  ["the test key", { KALEO_LICENSE_PUBLIC_KEY: randomKey() }, live, null, /not the key kaleodock\.com signs with/],
  ["a site on test purchases", {}, { ...live, env: "sandbox" }, null, /sandbox key/],
  ["half a license key", { KALEO_LICENSE_PUBLIC_KEY: "abcd" }, live, null, /KALEO_LICENSE_PUBLIC_KEY can't be read/],
  ["an address without https", { KALEO_UPDATE_URL: "http://example.com/latest.json" }, live, null, /KALEO_UPDATE_URL has to be/],
  ["an address of a folder", { KALEO_UPDATE_URL: "https://example.com/updates" }, live, null, /KALEO_UPDATE_URL has to be/],
  ["a damaged update key", { KALEO_UPDATE_PUBLIC_KEY: "x" }, live, null, /KALEO_UPDATE_PUBLIC_KEY can't be read/],
  ["another key's private half", {}, live, "is not the other half", /TAURI_SIGNING_PRIVATE_KEY is not the other half/],
  ["part of the certificate", { ES_USERNAME: "user-SECRET" }, live, null, /not set: ES_PASSWORD, ES_CREDENTIAL_ID, ES_TOTP_SECRET/],
]) {
  test(`${what} stops it by name`, async () => {
    const { wrong } = await looked(more, answer, why);
    assert.equal(wrong.length, 1, wrong.join("\n"));
    assert.match(wrong[0], says);
    assert.doesNotMatch(wrong[0], /-SECRET/);
  });
}

function randomKey() {
  return generateKeyPairSync("ed25519").publicKey.export({ type: "spki", format: "der" }).toString("base64");
}

test("a site that doesn't give its key stops it", async () => {
  for (const [answer, says] of [
    [{ why: "it answered 503" }, /\(it answered 503\)/],
    [{ ok: false, error: "unavailable" }, /there is none in its answer/],
  ]) {
    // With no key of our own to compare, too: everything is named at once.
    for (const more of [{}, { KALEO_LICENSE_PUBLIC_KEY: "" }]) {
      const { wrong } = await looked(more, answer);
      const line = wrong.filter((one) => one.includes("api/license/public-key"));
      assert.equal(line.length, 1, wrong.join("\n"));
      assert.match(line[0], says);
      assert.match(line[0], /docs\/launch-day-app\.md, Add the license key/);
    }
  }
});

test("the site is asked again after a slow or bad answer, three times in all", async () => {
  let asked = 0;
  const second = () => {
    asked += 1;
    if (asked === 1) throw new Error("timed out");
    return Promise.resolve({ ok: true, json: () => Promise.resolve(live) });
  };
  assert.deepEqual(await fromSite(second, 0), live);
  assert.equal(asked, 2);
  asked = 0;
  const never = () => {
    asked += 1;
    return Promise.resolve({ ok: false, status: 503 });
  };
  assert.deepEqual(await fromSite(never, 0), { why: "it answered 503" });
  assert.equal(asked, 3);
});

test("the license key is read in both forms the site gives", () => {
  assert.deepEqual(licenseKey(raw.toString("base64url")), raw);
  assert.deepEqual(licenseKey(` ${spki.toString("base64")}\n`), raw);
  assert.equal(licenseKey(randomBytes(44).toString("base64")), null);
});

test("a signature is only good for its key and its file", () => {
  const key = updateKey(update.text);
  const file = Buffer.from("Kaleo Dock");
  assert.ok(signedWith(key, file, update.sign(file)));
  assert.ok(!signedWith(key, Buffer.from("other"), update.sign(file)));
  assert.ok(!signedWith(updateKey(minisignPair().text), file, update.sign(file)));
});

test("what the finished app doesn't hold is named", () => {
  const { KALEO_GITHUB_CLIENT_ID: _, ...others } = all;
  const program = Buffer.from(Object.values(others).join("\0"));
  assert.deepEqual(notInside(program, all), ["KALEO_GITHUB_CLIENT_ID"]);
});

// The site's list was put in another order once, and every number in ours was
// wrong (KD-267). A title stays right, or is missed at once.
test("the owner's lists name a step by its title, and the title is there", () => {
  const root = resolve(import.meta.dirname, "../..");
  const read = (path) => readFileSync(join(root, path), "utf8").replace(/\s+/g, " ");
  const page = readFileSync(join(root, "docs/launch-day-app.md"), "utf8").replaceAll("\r", "");
  const titles = [...page.matchAll(/^#{2,3} (.+)$/gm)].map(([, title]) => title);
  const readers = ["docs/launch-day-app.md", "docs/code-signing.md", "docs/updates.md", "scripts/release/check.mjs"];
  for (const file of readers) {
    assert.doesNotMatch(read(file), /\b[Ss]teps? ([A-Z]|\d+)\b/, file);
    for (const [, named] of read(file).matchAll(/docs\/launch-day-app\.md, ([A-Z][^.`):]+)/g)) {
      assert.ok(titles.includes(named), `${file} sends the owner to "${named}", which isn't there`);
    }
  }
  // What our own page sends the owner to: its own steps, or the site's.
  const theirs = [
    "Paddle account and website approval",
    "Redeploy, then check the public key",
    "Upload the wallpaper pack",
    "Set LAUNCH_AT",
    "Merge the launch PR",
    "When the deploy is Ready",
    "The test purchase",
  ];
  for (const title of theirs) assert.ok(read("docs/launch-day-app.md").includes(`**${title}**`) || page.includes(title), title);
  const bold = [...read("docs/launch-day-app.md").matchAll(/(?:in|the site's|of|with) \*\*([A-Z][^*]+)\*\*/g)].map(([, name]) => name);
  for (const name of bold) assert.ok([...titles, ...theirs, "Client ID"].includes(name), `there is no step "${name}"`);
});
