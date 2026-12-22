// Signs one file with the owner's certificate (SSL.com eSigner). The bundler
// runs it for each program it makes: node sign.mjs <file>. bundle.mjs sets it
// up, and only when the owner's four secrets are there.
//
// Reads ES_USERNAME, ES_PASSWORD, ES_CREDENTIAL_ID and ES_TOTP_SECRET, and
// CODE_SIGN_TOOL_DIR, where SSL.com's CodeSignTool was unpacked. Never prints
// them, nor the command they are on.
import { spawnSync } from "node:child_process";
import { copyFileSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, extname, join, resolve } from "node:path";
import { setTimeout as wait } from "node:timers/promises";

const SECRETS = ["ES_USERNAME", "ES_PASSWORD", "ES_CREDENTIAL_ID", "ES_TOTP_SECRET"];
const ATTEMPTS = 3;
// A one-time code is good for 30 s and once: the next try needs a new one.
const NEXT_CODE_MS = Number(process.env.KALEO_SIGN_RETRY_MS ?? 31_000);

function stop(reason) {
  console.error(`sign: ${reason}`);
  process.exit(1);
}

const secret = (name) => process.env[name] || stop(`${name} is not set`);

function codeSign(file) {
  const tool = resolve(secret("CODE_SIGN_TOOL_DIR"));
  const { status, stdout, stderr } = spawnSync(
    join(tool, "jdk-11.0.2", "bin", "java"),
    [
      "-jar",
      join(tool, "jar", "code_sign_tool-1.3.0.jar"),
      "sign",
      `-username=${secret("ES_USERNAME")}`,
      `-password=${secret("ES_PASSWORD")}`,
      `-credential_id=${secret("ES_CREDENTIAL_ID")}`,
      `-totp_secret=${secret("ES_TOTP_SECRET")}`,
      "-program_name=Kaleo Dock",
      `-input_file_path=${file}`,
      "-override",
    ],
    // It finds its conf folder from here.
    { cwd: tool, encoding: "utf8" },
  );
  if (status !== 0) {
    console.error(`sign: CodeSignTool ended with ${status}: ${lastError(`${stdout ?? ""}\n${stderr ?? ""}`)}`);
  }
  return status === 0;
}

/**
 * Only the tool's last error line: the rest of what it says isn't ours to
 * vouch for. Not even that line if it holds one of the secrets.
 */
function lastError(output) {
  const line = output.split(/\r?\n/).findLast((one) => /error|exception/i.test(one))?.trim();
  if (!line) return "it gave no error line";
  const held = SECRETS.some((name) => line.includes(process.env[name]));
  return held ? "its error line holds a secret, so it isn't shown" : line;
}

/** CodeSignTool can end well without signing, so Windows has the last word. */
function isSigned(file) {
  if (process.platform !== "win32") return true;
  const { stdout } = spawnSync(
    "powershell",
    [
      "-NoProfile",
      "-Command",
      "(Get-AuthenticodeSignature -LiteralPath $env:KALEO_SIGNED_FILE).Status",
    ],
    { env: { ...process.env, KALEO_SIGNED_FILE: file }, encoding: "utf8" },
  );
  const status = stdout?.trim();
  if (status !== "Valid") console.error(`sign: Windows says the signature is ${status}`);
  return status === "Valid";
}

const target = process.argv[2];
if (!target) stop("needs a file");
const dir = mkdtempSync(join(tmpdir(), "kaleo-sign-"));
let signed = false;
try {
  // The tool goes by the extension, and NSIS hands over the uninstaller as a
  // .tmp file. Signed aside, so a failed try never leaves half a program.
  const known = [".exe", ".dll"].includes(extname(target).toLowerCase());
  const aside = join(dir, known ? basename(target) : "uninstall.exe");
  for (let attempt = 1; attempt <= ATTEMPTS && !signed; attempt += 1) {
    if (attempt > 1) await wait(NEXT_CODE_MS);
    copyFileSync(target, aside);
    signed = codeSign(aside) && isSigned(aside);
  }
  if (signed) copyFileSync(aside, target);
} finally {
  rmSync(dir, { recursive: true, force: true });
}
if (!signed) stop(`${basename(target)} was not signed`);
console.log(`sign: ${basename(target)}`);
