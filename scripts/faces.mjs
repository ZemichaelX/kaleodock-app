// What the checks of the app's looks share: the faces the tests draw, and a
// browser to draw them again in (readable.mjs, orders.mjs).
import { execFile, spawn } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import { promisify } from "node:util";

/**
 * `waited`, or an error that names `what` never came. Each wait on another
 * program goes through here: without a limit, one that is stuck looks like
 * one that is slow until CI's own limit ends the job without a word.
 */
export async function within(seconds, what, waited) {
  let timer;
  const late = new Promise((_, fail) => {
    timer = setTimeout(() => fail(new Error(`${what} didn't come in ${seconds} s`)), seconds * 1000);
  });
  try {
    return await Promise.race([waited, late]);
  } finally {
    clearTimeout(timer);
  }
}

/**
 * `text` on stderr, and no going on before all of it is there. Node doesn't
 * wait for that when it ends, with an error or by process.exit: of a longer
 * one, CI's log got the first 64 KB and not the name after them (KD-206).
 */
export const say = (text) => new Promise((done) => process.stderr.write(`${text}\n`, done));

/** The tests take a minute or two, a page's answer a few seconds at most. */
const TESTS = 600;
const ANSWER = 120;
const START = 60;

/** The most letters of one test's error, and of what the tests' run said itself. */
const MOST = 2000;

/** The tests that failed and why, from vitest's own report at `path`; "" without one. A file that didn't even load is one too. */
export function failed(path) {
  if (!existsSync(path)) return "";
  const why = (texts) => texts.join("\n").slice(0, MOST);
  return JSON.parse(readFileSync(path, "utf8")).testResults
    .flatMap(({ name, status, message, assertionResults }) => {
      const tests = assertionResults.filter((test) => test.status === "failed");
      if (tests.length === 0) return status === "failed" ? [`${name}\n${why([message])}`] : [];
      return tests.map((test) => `${name} > ${test.fullName}\n${why(test.failureMessages)}`);
    })
    .join("\n\n");
}

/** Every face the tests draw, as a line each. What else is being measured goes on meanwhile. */
export async function drawn(folder) {
  const out = mkdtempSync(join(folder, "states-"));
  const told = join(folder, "tests.json");
  const run = ["node_modules/vitest/vitest.mjs", "run", "--config", "src/readable/vitest.config.ts", "--reporter", "json", "--outputFile", told];
  // The second drawing must not read the first one's.
  rmSync(told, { force: true });
  try {
    // In one time zone, so a time is as wide on every computer.
    await promisify(execFile)(process.execPath, run, { env: { ...process.env, READABLE_OUT: out, TZ: "UTC" }, encoding: "utf8", maxBuffer: 2 ** 26, timeout: TESTS * 1000, killSignal: "SIGKILL" });
  } catch ({ stdout, stderr, message, killed, code, signal }) {
    // Their end only: an error of many lines is cut off in CI's log.
    const said = ([stdout, stderr].filter(Boolean).join("\n") || message).slice(-MOST);
    if (killed) throw new Error(`the widgets' tests didn't end in ${TESTS} s, so their faces aren't here:\n${said}`);
    // A process that is killed, as for want of memory, leaves no report.
    const how = `(code ${String(code)}, signal ${String(signal)})`;
    const why = existsSync(told) ? failed(told) || `no test failed, but their run did ${how}:\n${said}` : `the tests ended without a report ${how}:\n${said}`;
    await say(why);
    throw new Error("the widgets' tests didn't all pass, so their faces aren't all here: which and why is above");
  }
  return new Set(readdirSync(out).flatMap((name) => readFileSync(join(out, name), "utf8").trim().split("\n")));
}

/** A browser page, over Chrome's own protocol. */
export async function browser(folder) {
  const found = [process.env.CHROME, "/opt/pw-browsers/chromium", "/usr/bin/google-chrome", "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe"].find((path) => path && existsSync(path));
  if (!found) throw new Error("no Chrome or Edge was found: say where with CHROME");
  const chrome = spawn(found, ["--headless=new", "--no-sandbox", "--no-first-run", "--disable-background-networking", "--disable-component-update", "--disable-sync", "--remote-debugging-port=0", `--user-data-dir=${join(folder, "chrome")}`, "about:blank"], { stdio: ["ignore", "ignore", "pipe"] });
  let said = "";
  const listening = new Promise((done, fail) => {
    chrome.stderr.on("data", (part) => {
      said += part;
      const at = /DevTools listening on ws:\/\/([^/]+)\//.exec(said);
      if (at) done(at[1]);
    });
    chrome.once("exit", () => fail(new Error(`the browser ended: ${said}`)));
  });
  const ended = new Promise((done) => chrome.once("exit", done));
  const close = async () => {
    chrome.kill();
    // One that is stuck doesn't end when asked to.
    const force = setTimeout(() => chrome.kill("SIGKILL"), 5000);
    await ended;
    clearTimeout(force);
  };
  const address = await within(START, "the browser's address", listening).catch(async (error) => {
    await close();
    throw error;
  });
  /** A page at `url`, ready once `until` holds in it; `first` runs before its own scripts, and `forced` is Windows' high contrast. */
  const open = async (url, until, { first = "", forced = false } = {}) => {
    const { webSocketDebuggerUrl } = await within(START, "a new page of the browser", fetch(`http://${address}/json/new?about:blank`, { method: "PUT" }).then((answer) => answer.json()));
    const socket = new WebSocket(webSocketDebuggerUrl);
    await within(START, "the line to a page", new Promise((done, fail) => { socket.onopen = done; socket.onerror = () => fail(new Error("a page of the browser can't be reached")); }));
    const waits = new Map();
    let turn = 0;
    // A page that is gone answers nothing any more: what waits for it hears so.
    let gone = null;
    const lost = (why) => {
      gone ??= `the page ${url} ${why}`;
      for (const answer of waits.values()) answer({ error: { message: gone } });
      waits.clear();
    };
    socket.onclose = () => lost("closed before it answered");
    socket.onmessage = ({ data }) => {
      const { id, method, result, error } = JSON.parse(data);
      if (method === "Inspector.targetCrashed") lost("crashed (out of memory, or of /dev/shm)");
      if (id) waits.get(id)?.({ result, error });
      waits.delete(id);
    };
    const send = (method, params) => {
      const answer = new Promise((done, fail) => {
        if (gone) return fail(new Error(gone));
        waits.set(++turn, ({ result, error }) => (error ? fail(new Error(error.message)) : done(result)));
        socket.send(JSON.stringify({ id: turn, method, params }));
      });
      return within(ANSWER, `an answer of ${url} to ${method} ${(params.expression ?? "").slice(0, 60)}`, answer);
    };
    const run = async (expression) => {
      const { result, exceptionDetails } = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
      if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
      return result.value;
    };
    await send("Inspector.enable", {});
    await send("Emulation.setDeviceMetricsOverride", { width: 1500, height: 2400, deviceScaleFactor: 1, mobile: false });
    if (forced) await send("Emulation.setEmulatedMedia", { features: [{ name: "forced-colors", value: "active" }] });
    if (first) {
      await send("Page.enable", {});
      await send("Page.addScriptToEvaluateOnNewDocument", { source: first });
    }
    await send("Page.navigate", { url });
    const ready = await run(`new Promise((done) => { const end = performance.now() + ${START * 1000}; const wait = () => (${until} ? Promise.all([...document.fonts].map((font) => font.load())).then(() => done("")) : performance.now() > end ? done(document.readyState) : setTimeout(wait, 50)); wait(); })`);
    /** What the page shows, as a PNG in base64. */
    run.shot = async () => (await send("Page.captureScreenshot", { format: "png" })).data;
    /** Draws at another of Windows' scales, 1.25 for 125%. */
    run.scale = (scale) => send("Emulation.setDeviceMetricsOverride", { width: 1500, height: 2400, deviceScaleFactor: scale, mobile: false });
    if (ready) throw new Error(`${url} didn't get to ${until} in ${START} s; the page itself is ${ready}`);
    return run;
  };
  // Its helpers let go of the folder a moment after it.
  return { open, close };
}
