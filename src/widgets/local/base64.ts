// Base64's reading and writing (Figma 272:28148), text as UTF-8.

export type Mode = "encode" | "decode";

export type Coded =
  | { kind: "text"; text: string }
  /** It decodes, but not to text. */
  | { kind: "bytes"; count: number }
  | { kind: "wrong" };

function bytesOf(text: string): Uint8Array | null {
  // A data link's start, line breaks, the web's alphabet and a missing end are all common.
  const plain = text.replace(/^\s*data:[^,]*;base64,/i, "").replace(/\s+/g, "").replace(/-/g, "+").replace(/_/g, "/").replace(/=+$/, "");
  if (!/^[A-Za-z0-9+/]*$/.test(plain) || plain.length % 4 === 1) return null;
  return Uint8Array.from(atob(plain), (one) => one.charCodeAt(0));
}

export function convert(text: string, mode: Mode): Coded {
  if (mode === "encode") {
    let binary = "";
    for (const byte of new TextEncoder().encode(text)) binary += String.fromCharCode(byte);
    return { kind: "text", text: btoa(binary) };
  }
  const bytes = bytesOf(text);
  if (!bytes) return { kind: "wrong" };
  try {
    const decoded = new TextDecoder("utf-8", { fatal: true }).decode(bytes);
    // Text has tabs and line breaks, and no other control characters.
    return bytes.some((one) => one < 9 || (one > 13 && one < 32)) ? { kind: "bytes", count: bytes.length } : { kind: "text", text: decoded };
  } catch {
    return { kind: "bytes", count: bytes.length };
  }
}

/** What someone who copied `text` wants done: Base64 is decoded, anything else encoded. Words can pass for Base64, so what doesn't decode to text has to look like it. */
export function guess(text: string): Mode {
  const plain = text.trim();
  if (plain.length < 8) return "encode";
  const { kind } = convert(plain, "decode");
  if (kind === "text") return "decode";
  const looks = plain.length >= 24 && /[a-z]/.test(plain) && /[A-Z]/.test(plain) && /[0-9+/=]/.test(plain);
  return kind === "bytes" && looks ? "decode" : "encode";
}

export const length = (text: string): number => Array.from(text).length;
