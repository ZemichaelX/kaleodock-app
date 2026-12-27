// The three free services the look round's widgets ask, answered on this
// machine from the recorded files (crates/core/src/online/fixtures), so no
// test asks the real ones. The hosts file leads their names here.
// Usage: node recorded-answers.mjs <fixtures> <pfx> <password>
import { readFileSync } from "node:fs";
import { createServer } from "node:https";
import { join } from "node:path";

const [folder, pfx, passphrase] = process.argv.slice(2);
const read = (name) => readFileSync(join(folder, name), "utf8");
const day = 86_400_000;
const iso = (at) => new Date(at).toISOString().slice(0, 10);

// The ECB's days, moved by whole weeks until the last one is this week's.
function rates() {
  const xml = read("ecb-90d.xml");
  const days = [...xml.matchAll(/time='(\d{4}-\d\d-\d\d)'/g)].map((found) => Date.parse(found[1]));
  const weeks = Math.max(0, Math.floor((Date.now() - Math.max(...days)) / (7 * day)));
  return xml.replace(/time='(\d{4}-\d\d-\d\d)'/g, (_, was) => `time='${iso(Date.parse(was) + weeks * 7 * day)}'`);
}

// The forecast's hours, moved so that its first one is now.
function forecast() {
  const said = JSON.parse(read("met-new-york.json"));
  const hours = said.properties.timeseries;
  const by = Math.floor((Date.now() - Date.parse(hours[0].time)) / 3_600_000) * 3_600_000;
  for (const hour of hours) hour.time = `${new Date(Date.parse(hour.time) + by).toISOString().slice(0, 19)}Z`;
  return JSON.stringify(said);
}

const answers = {
  "www.ecb.europa.eu": ["text/xml", rates],
  "api.met.no": ["application/json", forecast],
  "en.wikipedia.org": ["application/json", () => read("onthisday-12-05.json")],
};

createServer({ pfx: readFileSync(pfx), passphrase }, (request, response) => {
  const host = (request.headers.host ?? "").split(":")[0];
  const known = answers[host];
  console.log(`asked ${host} ${known ? 200 : 404}`);
  if (!known) return response.writeHead(404).end();
  response.writeHead(200, { "content-type": known[0] });
  response.end(known[1]());
}).listen(443, "127.0.0.1", () => {
  console.log("ready");
});
