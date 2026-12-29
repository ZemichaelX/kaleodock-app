// A stand-in for OBS' WebSocket server, for the Mic level widget's shots:
// it takes a password as OBS does, sends three sources' levels twenty times
// a second to whoever asks for them, and mutes what it is told to.
// node obs-stand-in.mjs <port> <password> <file each request is added to>
import { createHash, randomBytes } from "node:crypto";
import { appendFileSync } from "node:fs";
import { createServer } from "node:http";

const [port, password, asked] = process.argv.slice(2);
const METERS = 1 << 16;
const INPUTS = 1 << 3;
const LEVELS = { "Studio mic": 0.2512, "Desktop audio": 0.1, Music: 0.0398 };
const KINDS = {
  "Desktop audio": "wasapi_output_capture",
  "Studio mic": "wasapi_input_capture",
  Music: "wasapi_process_output_capture",
};
const muted = new Set();
const clients = new Set();

const hash = (text) => createHash("sha256").update(text).digest("base64");
const say = (line) => {
  appendFileSync(asked, `${line}\n`);
};

function answer(kind, data) {
  switch (kind) {
    case "GetSpecialInputs":
      return { desktop1: "Desktop audio", desktop2: null, mic1: "Studio mic", mic2: null, mic3: null, mic4: null };
    case "GetInputList":
      return { inputs: Object.entries(KINDS).map(([inputName, inputKind]) => ({ inputName, inputKind })) };
    case "GetInputMute":
      return { inputMuted: muted.has(data.inputName) };
    case "SetInputMute":
      if (data.inputMuted) muted.add(data.inputName);
      else muted.delete(data.inputName);
      tell(INPUTS, "InputMuteStateChanged", data);
      return {};
    default:
      return null;
  }
}

function frame(op, body) {
  const head =
    body.length < 126 ? Buffer.from([0x80 | op, body.length]) : Buffer.from([0x80 | op, 126, body.length >> 8, body.length & 255]);
  return Buffer.concat([head, body]);
}

const send = (client, op, d) => client.socket.write(frame(1, Buffer.from(JSON.stringify({ op, d }))));

function tell(intent, eventType, eventData) {
  for (const client of clients) {
    if (client.events & intent) send(client, 5, { eventType, eventIntent: intent, eventData });
  }
}

function hear(client, { op, d }) {
  if (op === 1) {
    if (d.authentication !== hash(hash(password + client.salt) + client.challenge)) {
      const body = Buffer.alloc(2);
      body.writeUInt16BE(4009);
      client.socket.end(frame(8, body));
      return;
    }
    client.events = d.eventSubscriptions ?? 0;
    if (client.events & METERS) say("levels asked for");
    send(client, 2, { negotiatedRpcVersion: 1 });
  } else if (op === 8) {
    const results = d.requests.map(({ requestType, requestData }) => {
      say(requestType);
      const responseData = answer(requestType, requestData);
      return { requestType, requestStatus: { result: responseData !== null, code: responseData ? 100 : 204 }, responseData };
    });
    send(client, 9, { requestId: d.requestId, results });
  }
}

/** The whole messages at the start of `bytes`, and what is left. */
function read(client, bytes) {
  for (;;) {
    if (bytes.length < 2) return bytes;
    const short = bytes[1] & 127;
    const at = short === 126 ? 4 : 2;
    if (bytes.length < at) return bytes;
    const length = short === 126 ? bytes.readUInt16BE(2) : short;
    if (bytes.length < at + 4 + length) return bytes;
    const mask = bytes.subarray(at, at + 4);
    const body = Buffer.from(bytes.subarray(at + 4, at + 4 + length)).map((byte, index) => byte ^ mask[index % 4]);
    const op = bytes[0] & 15;
    if (op === 8) client.socket.end(frame(8, body));
    else if (op === 1) hear(client, JSON.parse(body.toString()));
    bytes = bytes.subarray(at + 4 + length);
  }
}

const server = createServer();
server.on("upgrade", (request, socket) => {
  const accept = createHash("sha1").update(`${request.headers["sec-websocket-key"]}258EAFA5-E914-47DA-95CA-C5AB0DC85B11`).digest("base64");
  socket.write(`HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${accept}\r\n\r\n`);
  const client = { socket, events: 0, salt: randomBytes(16).toString("base64"), challenge: randomBytes(16).toString("base64") };
  clients.add(client);
  let rest = Buffer.alloc(0);
  socket.on("data", (data) => {
    rest = read(client, Buffer.concat([rest, data]));
  });
  socket.on("error", () => socket.destroy());
  socket.on("close", () => {
    clients.delete(client);
    if (client.events & METERS) say("levels let go of");
  });
  send(client, 0, { rpcVersion: 1, authentication: { salt: client.salt, challenge: client.challenge } });
});
server.listen(Number(port), "127.0.0.1", () => {
  say("open");
});

setInterval(() => {
  const inputs = Object.entries(LEVELS).map(([inputName, level]) => {
    const peak = muted.has(inputName) ? 0 : level;
    return { inputName, inputLevelsMul: [[peak / 2, peak, level], [peak / 2, peak, level]] };
  });
  tell(METERS, "InputVolumeMeters", { inputs });
}, 50);
