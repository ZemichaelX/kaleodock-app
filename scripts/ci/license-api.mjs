// The site's license API as the app sees it, on this machine only, for
// license-uninstall.ps1. Never the real site: a made-up key must not be
// sent there. Answers as kaleodock-site's src/app/api/license does, with
// tokens signed by a key pair made here.
//
//   node license-api.mjs <folder>
//
// In <folder>: `ready.json` ({port, publicKey}) once it listens, `mode.txt`
// (read at each request: ok, full, unavailable or silent; full: other PCs
// have every spot) and
// `requests.jsonl`, one line a request.
import { createHash, generateKeyPairSync, sign } from "node:crypto";
import { appendFileSync, existsSync, readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { join } from "node:path";

const folder = process.argv[2];
const { publicKey, privateKey } = generateKeyPairSync("ed25519");
const DAY = 86_400;

const mode = () => {
  const path = join(folder, "mode.txt");
  return existsSync(path) ? readFileSync(path, "utf8").trim() : "ok";
};

function token(deviceId) {
  const now = Math.floor(Date.now() / 1000);
  const claims = {
    v: 1,
    lic: "ci",
    dev: createHash("sha256").update(`device:${deviceId}`).digest("hex"),
    env: "live",
    max: 3,
    iat: now,
    exp: now + 30 * DAY,
  };
  const body = Buffer.from(JSON.stringify(claims)).toString("base64url");
  return `${body}.${sign(null, Buffer.from(body), privateKey).toString("base64url")}`;
}

// Whether this PC has a spot on the key. As licenseStore.ts: `validate`
// never gives one, `activate` does while one is free.
let here = true;

function answer(action, deviceId) {
  const now = mode();
  if (now === "unavailable") return [503, { error: "unavailable" }];
  if (now === "full") here = false;
  const devices = () => ({ used: now === "full" ? 3 : Number(here), max: 3 });
  if (action === "deactivate") {
    const released = here;
    here = false;
    return [200, { ok: true, released, devices: devices() }];
  }
  if (action === "validate" && !here) return [404, { ok: false, error: "not_activated", devices: devices() }];
  if (!here && now === "full") return [409, { ok: false, error: "device_limit", devices: devices() }];
  here = true;
  return [200, { ok: true, token: token(deviceId), devices: devices() }];
}

const server = createServer((request, response) => {
  let text = "";
  request.on("data", (chunk) => (text += chunk));
  request.on("end", () => {
    const action = request.url.slice(1);
    let body = {};
    try {
      body = JSON.parse(text);
    } catch {
      // The line below then shows an empty body, which the test refuses.
    }
    appendFileSync(join(folder, "requests.jsonl"), `${JSON.stringify({ action, body })}\n`);
    // Silent: the connection stays open and no answer ever comes.
    if (mode() === "silent") return;
    const [status, reply] = answer(action, body.deviceId);
    response.writeHead(status, { "Content-Type": "application/json" });
    response.end(JSON.stringify(reply));
  });
});
server.listen(0, "127.0.0.1", () => {
  const raw = publicKey.export({ format: "jwk" }).x;
  writeFileSync(join(folder, "ready.json"), JSON.stringify({ port: server.address().port, publicKey: raw }));
});
