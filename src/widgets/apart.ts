const RTL = /[\p{Script=Arabic}\p{Script=Hebrew}\p{Script=Syriac}\p{Script=Thaana}]/u;
/** Marks that turn the text after them round, or set it apart, until another one ends it. */
const MARKS = /[\u202a-\u202e\u2066-\u2069]/gu;

/** Typed or pasted words without those marks. What comes from outside loses them in the core (`outside::words`). */
export const unmarked = (text: string): string => text.replace(MARKS, "");

/** Whether `text` runs from right to left. */
export const runsLeft = (text: string): boolean => RTL.test(text);

/**
 * A name in a right-to-left script, kept apart from what follows it in an
 * English line: without this, "Rain الأحد, 60%" ends in the name, with the
 * number before it. A mark in a name from outside that would turn our words
 * round with it is left out. Other names come back as they are.
 */
export function apart(name: string): string {
  const plain = unmarked(name);
  return runsLeft(plain) ? `\u2068${plain}\u2069` : plain;
}
