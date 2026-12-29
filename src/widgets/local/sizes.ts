// Sizes the way Windows' own Explorer writes them: 1,024 to a unit, three digits.
import { localesOf } from "../../tray/clock";

/** Megabytes as "820 MB", "4.2 GB", "212 GB" or "1.82 TB". */
export function megaText(locale: string, mega: number): string {
  const write = (value: number, unit: string) => `${new Intl.NumberFormat(localesOf(locale), { maximumSignificantDigits: 3 }).format(value)} ${unit}`;
  if (mega < 999.5) return write(Math.round(mega), "MB");
  const giga = mega / 1024;
  return giga < 999.5 ? write(giga, "GB") : write(giga / 1024, "TB");
}

/** What is left or used, of all there is: "3.1 of 8 GB", or "820 MB of 8 GB". */
export function shareText(locale: string, part: number, whole: number): string {
  const [figure = "", unit = ""] = megaText(locale, part).split(" ");
  const all = megaText(locale, whole);
  return all.endsWith(` ${unit}`) ? `${figure} of ${all}` : `${figure} ${unit} of ${all}`;
}
