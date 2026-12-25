// What a release needs, looked at before anything is built, so the run says
// in its first minutes what is missing or wrong, all of it at once and by
// name:
//
//   node scripts/release/check.mjs            before the build
//   node scripts/release/check.mjs --built    the programs hold what they
//                                             were given
//
// In its environment, as release.yml has them: RELEASE_TAG, the five public
// values and the update key. It only ever prints names, never a secret.
// The owner's page for all of them: docs/launch-day-app.md.
import { spawnSync } from "node:child_process";
import { createHash, createPublicKey, verify } from "node:crypto";
import { appendFileSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

const root = resolve(import.meta.dirname, "../..");
const SITE_KEY = "https://kaleodock.com/api/license/public-key";
const PUBLIC = {
  KALEO_LICENSE_PUBLIC_KEY: "Without it no license key can be turned on.",
  KALEO_UPDATE_URL: "Without it this version can never update itself.",
  KALEO_UPDATE_PUBLIC_KEY: "Without it this version can never update itself.",
  KALEO_GITHUB_CLIENT_ID: "Without it the GitHub PRs and GitHub CI widgets aren't there.",
  KALEO_NETLIFY_CLIENT_ID: "Without it the Netlify deploys widget isn't there.",
};
const SECRET = {
  TAURI_SIGNING_PRIVATE_KEY: "Without it there is no update to upload.",
  TAURI_SIGNING_PRIVATE_KEY_PASSWORD: "The update key can't be used without it.",
};
const CERTIFICATE = ["ES_USERNAME", "ES_PASSWORD", "ES_CREDENTIAL_ID", "ES_TOTP_SECRET"];

/** An Ed25519 key in the form Node takes: this in front of its 32 bytes. */
const SPKI = Buffer.from("302a300506032b6570032100", "hex");
const ed25519 = (raw) =>
  createPublicKey({ key: Buffer.concat([SPKI, raw]), format: "der", type: "spki" });

/**
 * The 32 bytes of the license key, from both forms the site gives it in, as
 * the app reads it (`public_key` in crates/core/src/license.rs).
 */
export function licenseKey(text) {
  const bytes = Buffer.from(text.trim(), "base64");
  if (bytes.length === 32) return bytes;
  const wrapped = bytes.length === 44 && bytes.subarray(0, SPKI.length).equals(SPKI);
  return wrapped ? bytes.subarray(SPKI.length) : null;
}

/** The second line of a minisign file, which is base64 as a whole. */
function minisign(text, length) {
  const line = Buffer.from(text.trim(), "base64").toString("utf8").split("\n")[1] ?? "";
  const bytes = Buffer.from(line.trim(), "base64");
  return bytes.length === length ? bytes : null;
}

/** The update key's public half: its number and the key. */
export function updateKey(text) {
  const bytes = minisign(text, 42);
  return bytes && { id: bytes.subarray(2, 10), key: bytes.subarray(10) };
}

/** Whether `signature` (a .sig file's text) is `key`'s, for `file`. */
export function signedWith(key, file, signature) {
  const bytes = minisign(signature, 74);
  if (!bytes?.subarray(2, 10).equals(key.id)) return false;
  const digest = createHash("blake2b512").update(file).digest();
  return verify(null, digest, ed25519(key.key), bytes.subarray(10));
}

/** Signs a small file as the release will be, and checks it as the app does. */
function trySigning(key, env) {
  const dir = mkdtempSync(join(tmpdir(), "kaleo-check-"));
  const file = join(dir, "check.txt");
  try {
    writeFileSync(file, "Kaleo Dock");
    // pnpm is a script on Windows, which only a shell starts.
    const { status } = spawnSync("pnpm", ["tauri", "signer", "sign", `"${file}"`], {
      cwd: root,
      shell: true,
      timeout: 60_000,
      // Not shown: what it says isn't ours to vouch for.
      stdio: "ignore",
      env,
    });
    if (status !== 0) return "can't be used: the key is damaged, or its password is another one";
    const signature = readFileSync(`${file}.sig`, "utf8");
    return signedWith(key, readFileSync(file), signature)
      ? null
      : "is not the other half of KALEO_UPDATE_PUBLIC_KEY, so every PC would refuse the update";
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

/**
 * The key the site signs with, or why it can't be asked: tried a few times,
 * since a release stops without it and one slow answer is no reason.
 */
export async function fromSite(ask = fetch, wait = 10_000) {
  let why;
  for (let tries = 0; tries < 3; tries++) {
    if (tries > 0) await new Promise((done) => setTimeout(done, wait));
    try {
      const answer = await ask(SITE_KEY, { signal: AbortSignal.timeout(20_000) });
      if (answer.ok) return await answer.json();
      why = `it answered ${answer.status}`;
    } catch (err) {
      why = err.message;
    }
  }
  return { why };
}

function versions(at) {
  const read = (path) => readFileSync(join(at, path), "utf8");
  return {
    "src-tauri/tauri.conf.json": JSON.parse(read("src-tauri/tauri.conf.json")).version,
    "Cargo.toml": /\[workspace\.package\][^[]*?\nversion = "([^"]+)"/.exec(read("Cargo.toml"))?.[1],
  };
}

/** What stops this release, and what is only worth saying. */
export async function look(env, { at = root, site = fromSite, sign = trySigning } = {}) {
  const wrong = [];
  const said = [];
  const is = Object.fromEntries(
    [...Object.keys(PUBLIC), ...Object.keys(SECRET)].map((name) => [name, (env[name] ?? "").trim()]),
  );

  const has = versions(at);
  const version = has["src-tauri/tauri.conf.json"];
  for (const [file, one] of Object.entries(has)) {
    if (one !== version) wrong.push(`${file} has version ${one}, src-tauri/tauri.conf.json has ${version}.`);
  }
  if (env.RELEASE_TAG && env.RELEASE_TAG !== `v${version}`) {
    wrong.push(`The tag is ${env.RELEASE_TAG}, but the app is ${version}: the tag has to be v${version}.`);
  }

  for (const [name, why] of Object.entries(PUBLIC)) {
    const place = name.endsWith("_CLIENT_ID") ? "the repository" : 'the environment "release"';
    if (!is[name]) wrong.push(`${name} is not set (a variable of ${place}). ${why}`);
  }
  for (const [name, why] of Object.entries(SECRET)) {
    if (!is[name]) wrong.push(`${name} is not set (a secret of the environment "release"). ${why}`);
  }

  const license = is.KALEO_LICENSE_PUBLIC_KEY && licenseKey(is.KALEO_LICENSE_PUBLIC_KEY);
  if (is.KALEO_LICENSE_PUBLIC_KEY && !license) {
    wrong.push("KALEO_LICENSE_PUBLIC_KEY can't be read as a key.");
  }
  // Without the site's own word nobody knows whether a bought key would
  // turn on, so that stops it too.
  const answer = await site();
  if (!answer.publicKey) {
    wrong.push(`${SITE_KEY} doesn't give the site's key (${answer.why ?? "there is none in its answer"}), so nothing says that a bought key will turn on. It has to answer first: LICENSE_SIGNING_KEY in Vercel, then "Redeploy, then check the public key" on the site's list (docs/launch-day-app.md, Add the license key).`);
  } else if (answer.env !== "live") {
    wrong.push(`${SITE_KEY} gives a ${answer.env} key, so the site isn't set up for real purchases yet.`);
  } else if (license) {
    if (!licenseKey(answer.publicKey)?.equals(license)) {
      wrong.push(`KALEO_LICENSE_PUBLIC_KEY is not the key kaleodock.com signs with (${SITE_KEY}), so no buyer could turn on their key. The repository's own variable of that name is the test key: the real one goes into the environment "release".`);
    }
  }

  if (is.KALEO_UPDATE_URL) {
    const url = URL.parse(is.KALEO_UPDATE_URL);
    if (url?.protocol !== "https:" || !url.pathname.endsWith("/latest.json") || /\{\{|%7B%7B/i.test(url.href)) {
      wrong.push("KALEO_UPDATE_URL has to be an https address that ends in /latest.json.");
    }
  }
  const update = is.KALEO_UPDATE_PUBLIC_KEY && updateKey(is.KALEO_UPDATE_PUBLIC_KEY);
  if (is.KALEO_UPDATE_PUBLIC_KEY && !update) {
    wrong.push("KALEO_UPDATE_PUBLIC_KEY can't be read: it is all of the file kaleo-update.key.pub.");
  } else if (update && is.TAURI_SIGNING_PRIVATE_KEY && is.TAURI_SIGNING_PRIVATE_KEY_PASSWORD) {
    const why = sign(update, env);
    if (why) wrong.push(`TAURI_SIGNING_PRIVATE_KEY ${why}.`);
  }

  const missing = CERTIFICATE.filter((name) => !env[name]);
  if (missing.length === CERTIFICATE.length) {
    said.push("No certificate is set, so this release is unsigned: Windows says Unknown publisher (docs/code-signing.md).");
  } else if (missing.length > 0) {
    wrong.push(`Some of the certificate's secrets are not set: ${missing.join(", ")}.`);
  }
  return { version, wrong, said };
}

/** The values the finished program doesn't hold, by name. */
export function notInside(program, env) {
  return Object.keys(PUBLIC).filter((name) => {
    const value = env[name] ?? "";
    return !value || !program.includes(value);
  });
}

function report(title, wrong, said) {
  for (const line of said) console.log(`::notice title=Release::${line}`);
  for (const line of wrong) console.log(`::error title=Release::${line}`);
  const lines = [`### ${title}`, "", ...wrong.map((line) => `- **Stops the release:** ${line}`), ...said.map((line) => `- ${line}`), ""];
  if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, `${lines.join("\n")}\n`);
  if (wrong.length > 0) process.exit(1);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  if (process.argv.includes("--built")) {
    const exe = readFileSync(join(root, "target/release/kaleo-dock.exe"));
    const without = notInside(exe, process.env);
    if (without.length === 0) console.log("release: the app holds the license key, the update key and address, and both client IDs");
    report("What the app holds", without.map((name) => `The finished app doesn't hold ${name}.`), []);
  } else {
    const { version, wrong, said } = await look(process.env);
    if (wrong.length === 0) console.log(`release: ${version} has all it needs`);
    report(wrong.length > 0 ? `Kaleo Dock ${version} can't be released yet` : `Kaleo Dock ${version}: all set`, wrong, said);
  }
}
