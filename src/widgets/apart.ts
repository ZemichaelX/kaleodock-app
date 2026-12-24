const RTL = /[\p{Script=Arabic}\p{Script=Hebrew}\p{Script=Syriac}\p{Script=Thaana}]/u;

/**
 * A name in a right-to-left script, kept apart from what follows it in an
 * English line: without this, "Rain الأحد, 60%" ends in the name, with the
 * number before it. Other names come back as they are.
 */
export const apart = (name: string): string => (RTL.test(name) ? `\u2068${name}\u2069` : name);
