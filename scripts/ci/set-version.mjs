// Numbers the working copy, for a test build only (update-path in ci.yml):
//   node scripts/ci/set-version.mjs 98.0.0
import { readFileSync, writeFileSync } from "node:fs";

const [version] = process.argv.slice(2);
if (!/^\d+\.\d+\.\d+$/.test(version ?? "")) throw new Error("needs a version");

function replace(file, pattern) {
  const text = readFileSync(file, "utf8");
  if (!pattern.test(text)) throw new Error(`no version in ${file}`);
  writeFileSync(file, text.replace(pattern, `$1${version}$2`));
}

replace("Cargo.toml", /^(version = ")[^"]+(")/m);
replace("src-tauri/tauri.conf.json", /("version": ")[^"]+(")/);
