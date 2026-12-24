// Rehearsal only: stands in for the wallpapers release on GitHub and for
// kaleodock.com's public key. node rehearsal/stand-in.mjs <pack> <key>
import { existsSync, readFileSync } from "node:fs";
import { createServer } from "node:http";
import { basename, join } from "node:path";
const [pack, publicKey] = process.argv.slice(2);
createServer((request, response) => {
  if (request.url === "/public-key") {
    response.end(JSON.stringify({ alg: "Ed25519", env: "live", publicKey }));
    return;
  }
  const file = join(pack, basename(request.url));
  if (!existsSync(file)) { response.writeHead(404).end(); return; }
  const bytes = readFileSync(file);
  response.writeHead(200, { "content-length": bytes.length });
  response.end(request.method === "HEAD" ? undefined : bytes);
}).listen(8098, "127.0.0.1");
