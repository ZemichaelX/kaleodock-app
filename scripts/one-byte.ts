import type { Plugin } from "vite";

// Writes every built script in ASCII: a character beyond it becomes a
// \uXXXX escape, which reads the same in a string, a template and a pattern.
// The browser holds a script's text while its page is open, at one byte a
// character only if every character is in Latin-1. A single curly quote in
// the start-up script doubled the whole of it, in every window.

/** `code` with every character beyond ASCII escaped. */
export function ascii(code: string): string {
  return code.replace(/[^\0-\x7f]/g, (unit) => `\\u${unit.charCodeAt(0).toString(16).padStart(4, "0")}`);
}

/** The Vite plugin. It runs on the finished files, as the minifier turns escapes back into characters. */
export function oneByte(): Plugin {
  return {
    name: "kaleo-one-byte",
    apply: "build",
    generateBundle: {
      order: "post",
      handler(_options, bundle) {
        for (const file of Object.values(bundle)) if (file.type === "chunk") file.code = ascii(file.code);
      },
    },
  };
}
