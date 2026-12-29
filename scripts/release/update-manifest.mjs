// Writes latest.json, what the app's update check reads, next to a signed
// installer. Run after `tauri signer sign`:
//
//   node scripts/release/update-manifest.mjs <installer.exe> <folder URL>
//
// The URL is the public folder the installer and latest.json go to. This
// script holds no key: it reads the .exe.sig the signer wrote.
import { readFileSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";

function stop(reason) {
  console.error(`update-manifest: ${reason}`);
  process.exit(1);
}

const [installer, folder] = process.argv.slice(2);
if (!installer || !folder) stop("needs an installer and the URL of its folder");
const base = new URL(folder.endsWith("/") ? folder : `${folder}/`);
if (base.protocol !== "https:") stop("the app only takes updates over https");

const name = basename(installer);
const version = /_(\d+\.\d+\.\d+)_/.exec(name)?.[1];
if (!version) stop(`no version in the name ${name}`);

// The app refuses an installer whose signed name has another version, so a
// signature made before a rename is caught here and not on people's PCs.
const signature = readFileSync(`${installer}.sig`, "utf8").trim();
const signed = Buffer.from(signature, "base64").toString("utf8");
const comment = signed.split("\n").find((line) => line.startsWith("trusted comment:"));
const signedName = comment?.split("file:")[1]?.trim();
if (signedName !== name) stop(`signed as ${signedName}, but named ${name}`);

const manifest = {
  version,
  pub_date: new Date().toISOString(),
  platforms: {
    "windows-x86_64": {
      signature,
      url: new URL(encodeURIComponent(name), base).href,
    },
  },
};
const out = join(dirname(installer), "latest.json");
writeFileSync(out, `${JSON.stringify(manifest, null, 2)}\n`);
console.log(`${out}: ${version} at ${manifest.platforms["windows-x86_64"].url}`);
