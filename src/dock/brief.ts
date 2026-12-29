/**
 * A number for a small tile, the longest first: to four digits, three and
 * two ("1.235M", "1.24M", "1.2M"). The tile's tooltip has it whole.
 */
export function brief(value: number, locales: string[]): string[] {
  const size = Math.abs(value);
  const notation = size !== 0 && (size >= 1e15 || size < 0.001) ? "scientific" : "compact";
  return [4, 3, 2].map((digits) => new Intl.NumberFormat(locales, { notation, maximumSignificantDigits: digits }).format(value));
}
