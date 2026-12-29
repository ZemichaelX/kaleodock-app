// Makes the installer of a release from programs that are already built, and
// signs what it has the owner's secrets for:
//
//   pnpm tauri build --no-bundle        (no secrets in its environment)
//   node scripts/release/bundle.mjs     (secrets, but no build scripts run)
//
// - ES_USERNAME, ES_PASSWORD, ES_CREDENTIAL_ID, ES_TOTP_SECRET: the
//   certificate. With all four every program is signed. With none the build
//   is unsigned, and says so. With some of them it stops.
// - TAURI_SIGNING_PRIVATE_KEY (and its _PASSWORD) with KALEO_UPDATE_URL: the
//   update key. With both, the installer gets its .sig and latest.json.
// - RELEASE_TAG: the tag being released; it has to name the version.
//
// The result is in the folder `release`: KaleoDock-Setup.exe, the name the
// site's download link has, and with the update key the same file once more
// under a name with its version, for the app's updates. How the owner sets this up:
// docs/code-signing.md and docs/updates.md.
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  appendFileSync,
  copyFileSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const root = resolve(import.meta.dirname, "../..");
const out = join(root, "release");
const { env } = process;

function stop(reason) {
  console.error(`release: ${reason}`);
  process.exit(1);
}

function run(command, args, more = {}) {
  // pnpm is a script on Windows, which only a shell starts. Every argument
  // is ours; the one with spaces is quoted.
  const shell = process.platform === "win32" && command === "pnpm";
  const given = shell ? args.map((arg) => (arg.includes(" ") ? `"${arg}"` : arg)) : args;
  const { status } = spawnSync(command, given, {
    cwd: root,
    stdio: "inherit",
    shell,
    env: { ...env, ...more },
  });
  if (status !== 0) stop(`${command} ${args[0]} failed`);
}

const read = (path) => readFileSync(join(root, path), "utf8");
const { version } = JSON.parse(read("src-tauri/tauri.conf.json"));
const inCargo = /\[workspace\.package\][^[]*?\nversion = "([^"]+)"/.exec(read("Cargo.toml"))?.[1];
if (inCargo !== version) stop(`Cargo.toml has ${inCargo}, tauri.conf.json has ${version}`);
if (env.RELEASE_TAG && env.RELEASE_TAG !== `v${version}`) {
  stop(`the tag is ${env.RELEASE_TAG}, but the app is ${version}`);
}

const certificate = ["ES_USERNAME", "ES_PASSWORD", "ES_CREDENTIAL_ID", "ES_TOTP_SECRET"];
const missing = certificate.filter((name) => !env[name]);
if (missing.length > 0 && missing.length < certificate.length) {
  stop(`some of the certificate's secrets are missing: ${missing.join(", ")}`);
}
const signing = missing.length === 0;
const updates = Boolean(env.TAURI_SIGNING_PRIVATE_KEY && env.KALEO_UPDATE_URL);

const temp = mkdtempSync(join(tmpdir(), "kaleo-release-"));
try {
  const args = ["tauri", "bundle"];
  if (signing) {
    // Whole paths with forward slashes: NSIS runs the command for the
    // uninstaller from a folder of its own.
    const script = join(import.meta.dirname, "sign.mjs").replaceAll("\\", "/");
    const config = join(temp, "signing.json");
    writeFileSync(
      config,
      JSON.stringify({
        bundle: { windows: { signCommand: { cmd: "node", args: [script, "%1"] } } },
      }),
    );
    args.push("--config", config);
  }
  // The update key isn't the bundler's business.
  run("pnpm", args, { TAURI_SIGNING_PRIVATE_KEY: "", TAURI_SIGNING_PRIVATE_KEY_PASSWORD: "" });
} finally {
  rmSync(temp, { recursive: true, force: true });
}

const nsis = join(root, "target/release/bundle/nsis");
const name = `Kaleo Dock_${version}_x64-setup.exe`;
if (!readdirSync(nsis).includes(name)) stop(`no ${name} in ${nsis}`);
// What people download. The same for every version: the site links to it
// (INSTALLER_FILE in kaleodock-site).
const download = "KaleoDock-Setup.exe";
rmSync(out, { recursive: true, force: true });
mkdirSync(out);
copyFileSync(join(nsis, name), join(out, download));

const files = [download];
// The version stays in this one's name: the update signature covers the
// name, so an older installer can't be passed off as a newer one. Without
// the space the bundler puts in it: GitHub turns one into a dot as the file
// is uploaded, and latest.json would name a file that isn't there.
const update = `KaleoDock_${version}_x64-setup.exe`;
if (updates) {
  // After the certificate, so it is the same file people download.
  const installer = join(out, update);
  copyFileSync(join(nsis, name), installer);
  files.push(update);
  run("pnpm", ["tauri", "signer", "sign", installer]);
  const folder = new URL(".", env.KALEO_UPDATE_URL).href;
  run("node", ["scripts/release/update-manifest.mjs", installer, folder]);
}

const sum = createHash("sha256").update(readFileSync(join(out, download))).digest("hex");
writeFileSync(join(out, "SHA256SUMS.txt"), files.map((file) => `${sum}  ${file}\n`).join(""));
const report = [
  `### Kaleo Dock ${version}`,
  "",
  signing
    ? "- Signed with the owner's certificate."
    : "- **Unsigned**: the certificate's secrets aren't set (docs/code-signing.md).",
  `- ${download} is the file for the site's download link.`,
  updates
    ? `- Updates: ${update} and latest.json. All the files go into one release, still a draft, and are published together (docs/launch-day-app.md).`
    : "- No update files: the update key or its address isn't set (docs/updates.md).",
  `- SHA-256 \`${sum}\``,
  "",
].join("\n");
console.log(report);
if (env.GITHUB_STEP_SUMMARY) appendFileSync(env.GITHUB_STEP_SUMMARY, report);
