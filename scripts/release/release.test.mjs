// The release scripts with stand-ins for CodeSignTool and pnpm: which files
// get signed, what stops a release, and that no secret is printed.
// Run: node --test scripts/release/release.test.mjs (not on Windows: the
// stand-ins are shell scripts).
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";
import { after, before, test } from "node:test";

const here = import.meta.dirname;
const version = "0.2.0";
const name = `Kaleo Dock_${version}_x64-setup.exe`;
const updateName = `KaleoDock_${version}_x64-setup.exe`;
const secrets = {
  ES_USERNAME: "user-SECRET",
  ES_PASSWORD: "pass SECRET&%",
  ES_CREDENTIAL_ID: "id-SECRET",
  ES_TOTP_SECRET: "totp-SECRET",
};
let dir;

const script = (path, lines) => writeFileSync(path, `#!/bin/sh\n${lines}\n`, { mode: 0o755 });

/** A repository of its own, so a test never touches the real target folder. */
function repository() {
  const root = mkdtempSync(join(dir, "repo-"));
  mkdirSync(join(root, "scripts/release"), { recursive: true });
  mkdirSync(join(root, "src-tauri"));
  mkdirSync(join(root, "bin"));
  for (const file of ["bundle.mjs", "sign.mjs", "update-manifest.mjs"]) {
    cpSync(join(here, file), join(root, "scripts/release", file));
  }
  writeFileSync(join(root, "src-tauri/tauri.conf.json"), JSON.stringify({ version }));
  writeFileSync(join(root, "Cargo.toml"), `[workspace.package]\nversion = "${version}"\n`);
  // `tauri bundle` makes an installer and keeps the config it was given;
  // `tauri signer sign` writes a .sig the way the signer does.
  script(
    join(root, "bin/pnpm"),
    `cd "${root}"
if [ "$2" = bundle ]; then
  echo "key:$TAURI_SIGNING_PRIVATE_KEY" > bundle-saw
  [ "$3" = --config ] && cat "$4" > config-seen
  mkdir -p target/release/bundle/nsis
  echo installer > "target/release/bundle/nsis/${name}"
else
  { echo "untrusted comment: x"; echo sig; printf 'trusted comment: timestamp:1\\tfile:%s\\n' "$(basename "$4")"; } | base64 -w0 > "$4.sig"
fi`,
  );
  return root;
}

function bundle(root, env) {
  return spawnSync(process.execPath, [join(root, "scripts/release/bundle.mjs")], {
    encoding: "utf8",
    env: { PATH: `${join(root, "bin")}${delimiter}${process.env.PATH}`, ...env },
  });
}

/** A CodeSignTool that runs `lines` with the file to sign in $file. */
function tool(lines) {
  const at = mkdtempSync(join(dir, "tool-"));
  mkdirSync(join(at, "jdk-11.0.2/bin"), { recursive: true });
  script(
    join(at, "jdk-11.0.2/bin/java"),
    `for arg in "$@"; do case "$arg" in -input_file_path=*) file="\${arg#*=}";; esac; done
echo "$file" >> "${at}/calls"
${lines}`,
  );
  return at;
}

function sign(at, file, env = secrets) {
  return spawnSync(process.execPath, [join(here, "sign.mjs"), file], {
    encoding: "utf8",
    env: { PATH: process.env.PATH, CODE_SIGN_TOOL_DIR: at, KALEO_SIGN_RETRY_MS: "1", ...env },
  });
}

before(() => {
  dir = mkdtempSync(join(tmpdir(), "kaleo-release-test-"));
});
after(() => {
  rmSync(dir, { recursive: true, force: true });
});

test("without secrets the release is unsigned and says so", () => {
  const root = repository();
  const { status, stdout } = bundle(root, { RELEASE_TAG: `v${version}` });
  assert.equal(status, 0);
  assert.match(stdout, /Unsigned/);
  assert.equal(existsSync(join(root, "config-seen")), false);
  assert.equal(existsSync(join(root, "release/latest.json")), false);
  assert.deepEqual(readdirSync(join(root, "release")).sort(), ["KaleoDock-Setup.exe", "SHA256SUMS.txt"]);
  assert.match(readFileSync(join(root, "release/SHA256SUMS.txt"), "utf8"), /^[0-9a-f]{64} {2}KaleoDock-Setup\.exe\n$/);
});

test("with the certificate's four secrets the bundler gets the signing command", () => {
  const root = repository();
  const { status, stdout, stderr } = bundle(root, secrets);
  assert.equal(status, 0, stderr);
  const { cmd, args } = JSON.parse(readFileSync(join(root, "config-seen"), "utf8")).bundle.windows.signCommand;
  assert.equal(cmd, "node");
  assert.deepEqual(args, [join(root, "scripts/release/sign.mjs"), "%1"]);
  assert.doesNotMatch(stdout + stderr, /SECRET/);
});

test("some of the secrets stop it, and so does a tag for another version", () => {
  const root = repository();
  const partly = bundle(root, { ...secrets, ES_TOTP_SECRET: "" });
  assert.equal(partly.status, 1);
  assert.match(partly.stderr, /missing: ES_TOTP_SECRET/);
  const other = bundle(root, { RELEASE_TAG: "v0.3.0" });
  assert.equal(other.status, 1);
  assert.match(other.stderr, /v0\.3\.0, but the app is 0\.2\.0/);
});

test("the update key signs the finished installer and never reaches the bundler", () => {
  const root = repository();
  const { status, stderr } = bundle(root, {
    TAURI_SIGNING_PRIVATE_KEY: "key-SECRET",
    KALEO_UPDATE_URL: "https://example.com/updates/latest.json",
  });
  assert.equal(status, 0, stderr);
  assert.equal(readFileSync(join(root, "bundle-saw"), "utf8"), "key:\n");
  const manifest = JSON.parse(readFileSync(join(root, "release/latest.json"), "utf8"));
  assert.equal(manifest.version, version);
  assert.equal(
    manifest.platforms["windows-x86_64"].url,
    "https://example.com/updates/KaleoDock_0.2.0_x64-setup.exe",
  );
  // GitHub gives an uploaded file another name if it has anything else in it.
  for (const file of readdirSync(join(root, "release"))) assert.match(file, /^[\w.-]+$/);
  // The download and the update are one file under two names.
  const [download, update] = ["KaleoDock-Setup.exe", updateName].map((file) => readFileSync(join(root, "release", file), "utf8"));
  assert.equal(download, update);
  assert.equal(readFileSync(join(root, "release/SHA256SUMS.txt"), "utf8").trim().split("\n").length, 2);
});

test("a file is signed in place, the uninstaller's .tmp as an .exe", () => {
  const at = tool('echo " signed" >> "$file"');
  const file = join(dir, "nsu1234.tmp");
  writeFileSync(file, "uninstaller");
  assert.equal(sign(at, file).status, 0);
  assert.equal(readFileSync(file, "utf8"), "uninstaller signed\n");
  assert.match(readFileSync(join(at, "calls"), "utf8"), /uninstall\.exe\n$/);
});

test("a failed signature is tried again, then stops and leaves the file alone", () => {
  const once = tool(`[ -f "$0.tried" ] || { touch "$0.tried"; echo "bad code"; exit 1; }`);
  const file = join(dir, "kaleo-dock.exe");
  writeFileSync(file, "dock");
  assert.equal(sign(once, file).status, 0);
  const never = tool('echo half > "$file"; exit 1');
  const { status, stdout, stderr } = sign(never, file);
  assert.equal(status, 1);
  assert.equal(readFileSync(join(never, "calls"), "utf8").trim().split("\n").length, 3);
  assert.equal(readFileSync(file, "utf8"), "dock");
  assert.doesNotMatch(stdout + stderr, /SECRET/);
});

test("only CodeSignTool's last error line is shown, and never one with a secret", () => {
  const file = join(dir, "kaleo-watchdog.exe");
  writeFileSync(file, "watchdog");
  const wrong = sign(tool('echo "Request: user-SECRET"; echo "Error: first"; echo "Error: invalid otp" >&2; echo "Bye"; exit 1'), file);
  assert.match(wrong.stderr, /ended with 1: Error: invalid otp\n/);
  assert.doesNotMatch(wrong.stdout + wrong.stderr, /SECRET|first|Bye/);
  const leaky = sign(tool('echo "Error: pass SECRET&% is wrong"; exit 1'), file);
  assert.match(leaky.stderr, /holds a secret/);
  assert.doesNotMatch(leaky.stdout + leaky.stderr, /SECRET/);
});

test("a release is built with every public ID and address that CI's build gets", () => {
  const given = (file) =>
    new Set(
      Array.from(
        readFileSync(join(here, "../../.github/workflows", file), "utf8").matchAll(/^ *(KALEO_\w+): \$\{\{ vars\.\1 \}\}$/gm),
        ([, variable]) => variable,
      ),
    );
  const release = given("release.yml");
  const missing = [...given("ci.yml")].filter((variable) => !release.has(variable));
  // The sandbox is for the license test build only: a release must not have it.
  assert.deepEqual(missing, ["KALEO_LICENSE_SANDBOX_API"]);
});
