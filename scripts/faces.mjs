// What the checks of the app's looks share: the faces the tests draw, and a
// browser to draw them again in (readable.mjs, orders.mjs).
import { execFile, spawn } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { promisify } from "node:util";

/** Every face the tests draw, as a line each. What else is being measured goes on meanwhile. */
export async function drawn(folder) {
  const out = mkdtempSync(join(folder, "states-"));
  const run = ["node_modules/vitest/vitest.mjs", "run", "--config", "src/readable/vitest.config.ts", "--reporter", "dot"];
  try {
    // In one time zone, so a time is as wide on every computer.
    await promisify(execFile)(process.execPath, run, { env: { ...process.env, READABLE_OUT: out, TZ: "UTC" }, encoding: "utf8", maxBuffer: 2 ** 26 });
  } catch ({ stdout, message }) {
    throw new Error(`a widget's own test failed, so its faces aren't all here:\n${stdout || message}`);
  }
  return new Set(readdirSync(out).flatMap((name) => readFileSync(join(out, name), "utf8").trim().split("\n")));
}

/** A browser page, over Chrome's own protocol. */
export async function browser(folder) {
  const found = [process.env.CHROME, "/opt/pw-browsers/chromium", "/usr/bin/google-chrome", "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe"].find((path) => path && existsSync(path));
  if (!found) throw new Error("no Chrome or Edge was found: say where with CHROME");
  const chrome = spawn(found, ["--headless=new", "--no-sandbox", "--no-first-run", "--disable-background-networking", "--disable-component-update", "--disable-sync", "--remote-debugging-port=0", `--user-data-dir=${join(folder, "chrome")}`, "about:blank"], { stdio: ["ignore", "ignore", "pipe"] });
  const address = await new Promise((done, fail) => {
    let said = "";
    chrome.stderr.on("data", (part) => {
      said += part;
      const at = /DevTools listening on ws:\/\/([^/]+)\//.exec(said);
      if (at) done(at[1]);
    });
    chrome.once("exit", () => fail(new Error(`the browser ended: ${said}`)));
  });
  /** A page at `url`, ready once `until` holds in it; `first` runs before its own scripts, and `forced` is Windows' high contrast. */
  const open = async (url, until, { first = "", forced = false } = {}) => {
    const { webSocketDebuggerUrl } = await (await fetch(`http://${address}/json/new?about:blank`, { method: "PUT" })).json();
    const socket = new WebSocket(webSocketDebuggerUrl);
    await new Promise((done, fail) => { socket.onopen = done; socket.onerror = fail; });
    const waits = new Map();
    let turn = 0;
    socket.onmessage = ({ data }) => {
      const { id, result, error } = JSON.parse(data);
      if (id) waits.get(id)?.({ result, error });
      waits.delete(id);
    };
    const send = (method, params) => new Promise((done, fail) => {
      waits.set(++turn, ({ result, error }) => (error ? fail(new Error(error.message)) : done(result)));
      socket.send(JSON.stringify({ id: turn, method, params }));
    });
    const run = async (expression) => {
      const { result, exceptionDetails } = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
      if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
      return result.value;
    };
    await send("Emulation.setDeviceMetricsOverride", { width: 1500, height: 2400, deviceScaleFactor: 1, mobile: false });
    if (forced) await send("Emulation.setEmulatedMedia", { features: [{ name: "forced-colors", value: "active" }] });
    if (first) {
      await send("Page.enable", {});
      await send("Page.addScriptToEvaluateOnNewDocument", { source: first });
    }
    await send("Page.navigate", { url });
    await run(`new Promise((done) => { const wait = () => (${until} ? Promise.all([...document.fonts].map((font) => font.load())).then(() => done()) : setTimeout(wait, 50)); wait(); })`);
    return run;
  };
  const ended = new Promise((done) => chrome.once("exit", done));
  return {
    open,
    // Its helpers let go of the folder a moment after it.
    close: async () => {
      chrome.kill();
      await ended;
    },
  };
}
