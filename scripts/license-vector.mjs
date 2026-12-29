// Writes crates/core/tests/license-vector.json: one activation token made
// exactly the way the site makes it (kaleodock-site,
// src/lib/server/license.ts, activationToken and deviceHash), so the app's
// tests fail if the two drift. Run: node scripts/license-vector.mjs
//
// The key is a TEST key from a fixed, public seed (bytes 1 to 32). It is
// not the site's key and can't sign anything a real build accepts. Ed25519
// is deterministic, so running this again gives the same file.

import { createHash, createPrivateKey, createPublicKey, sign } from "node:crypto";
import { writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const seed = Buffer.from(Array.from({ length: 32 }, (_, i) => i + 1));
// PKCS#8 for a raw Ed25519 seed: the fixed prefix, then the 32 bytes.
const pkcs8 = Buffer.concat([
  Buffer.from("302e020100300506032b657004220420", "hex"),
  seed,
]);
const privateKey = createPrivateKey({ key: pkcs8, format: "der", type: "pkcs8" });
const publicKey = createPublicKey(privateKey).export({ format: "jwk" }).x;

// As the site: the anonymous device ID the app sends, stored as a hash.
const deviceId = "5f2b8c1e9a7d4e3f8b6a0c2d4e6f8a1b";
const sha256 = (s) => createHash("sha256").update(s).digest("hex");
const dev = sha256(`device:${deviceId}`);

// As the site's activationToken, with a fixed time.
const iat = 1_790_000_000;
const payload = {
  v: 1,
  lic: "7d4f2c1a-3b5e-4f6a-8c9d-0e1f2a3b4c5d",
  dev,
  env: "live",
  max: 3,
  iat,
  exp: iat + 30 * 86_400,
};
const b64url = (b) => b.toString("base64url");
const body = b64url(Buffer.from(JSON.stringify(payload)));
const sig = sign(null, Buffer.from(body), privateKey);
const token = `${body}.${b64url(sig)}`;

const vector = {
  about:
    "Made by scripts/license-vector.mjs with the site's algorithm and a public test key. Never a real key.",
  publicKey,
  deviceId,
  token,
  nowS: iat + 60,
  claims: payload,
};
const out = join(
  dirname(fileURLToPath(import.meta.url)),
  "..",
  "crates",
  "core",
  "tests",
  "license-vector.json",
);
writeFileSync(out, `${JSON.stringify(vector, null, 2)}\n`);
console.log(`wrote ${out}`);
