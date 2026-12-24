// Text as every search in Kaleo compares it, so what is typed finds a name
// however either is written. The core has the same (crates/core/src/search.rs,
// where the why stands), and both are tested with fold.cases.json.

/** Marks on a letter, once they stand apart from it, and what isn't seen. */
const MARKS: readonly (readonly [number, number])[] = [
  // Accents.
  [0x300, 0x36f],
  // Hebrew points.
  [0x591, 0x5bd],
  [0x5bf, 0x5bf],
  [0x5c1, 0x5c2],
  [0x5c4, 0x5c5],
  [0x5c7, 0x5c7],
  // Arabic vowel signs and its stretched line.
  [0x610, 0x61a],
  [0x640, 0x640],
  [0x64b, 0x65f],
  [0x670, 0x670],
  // A soft hyphen, the Catalan dot, and marks that turn a line's direction.
  [0xad, 0xad],
  [0xb7, 0xb7],
  [0x61c, 0x61c],
  [0xfeff, 0xfeff],
  [0x200b, 0x200f],
  [0x202a, 0x202e],
  [0x2060, 0x2069],
];
const LEFT_OUT = new RegExp(
  `[${MARKS.map(([first, last]) => `\\u{${first.toString(16)}}-\\u{${last.toString(16)}}`).join("")}]`,
  "gu",
);

/** Letters that aren't one with a mark, in their usual spelling. */
const PLAIN: Readonly<Record<string, string>> = {
  đ: "d",
  ð: "d",
  ħ: "h",
  ı: "i",
  ł: "l",
  ø: "o",
  ŧ: "t",
  ß: "ss",
  æ: "ae",
  œ: "oe",
  þ: "th",
  ς: "σ",
};
const TO_PLAIN = new RegExp(`[${Object.keys(PLAIN).join("")}]`, "g");

/**
 * `text` in lower case and without accents, whatever the PC's language:
 * toLocaleLowerCase makes "Instagram" another word on a Turkish one.
 */
export function fold(text: string): string {
  return text
    .replaceAll("™", "")
    .normalize("NFKD")
    .toLowerCase()
    .replace(LEFT_OUT, "")
    .normalize("NFC")
    // Katakana as hiragana: "メモ帳" is typed "めも" at first.
    .replace(/[ァ-ヶヽヾ]/gu, (letter) => String.fromCodePoint((letter.codePointAt(0) ?? 0) - 0x60))
    .replace(TO_PLAIN, (letter) => PLAIN[letter] ?? letter);
}
