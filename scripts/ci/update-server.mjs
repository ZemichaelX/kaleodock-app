// The update's host for update-path.ps1: hands out one folder over https on
// localhost and writes each request down, so the script can say what the
// app asked for. Usage: node update-server.mjs <folder> <pfx> <password>
import { appendFileSync, readFileSync, statSync } from "node:fs";
import { createServer } from "node:https";
import { basename, join } from "node:path";

const [folder, pfx, passphrase] = process.argv.slice(2);
const requests = join(folder, "requests.jsonl");

createServer({ pfx: readFileSync(pfx), passphrase }, (request, response) => {
  const name = basename(decodeURIComponent(request.url ?? ""));
  appendFileSync(
    requests,
    `${JSON.stringify({ url: request.url, headers: request.headers })}\n`,
  );
  try {
    const file = join(folder, name);
    const { size } = statSync(file);
    response.writeHead(200, { "content-length": size });
    response.end(readFileSync(file));
  } catch {
    response.writeHead(404).end();
  }
}).listen(8443, "localhost", () => {
  console.log("ready");
});
