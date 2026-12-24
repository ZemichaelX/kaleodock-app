/** What the license window and Settings both say. */

/** Neither license file can be read: perhaps a paid key, so no trial words. */
export const UNREADABLE = {
  title: "Kaleo Dock can’t read your license on this PC",
  text: "Enter your license key to save it again.",
};
export const OFFLINE =
  "Can’t reach the license server. Check your connection and try again.";
export const BUSY = "The license server is busy. Try again in a minute.";
/** An answer to "Release this PC" that doesn't say it was. */
export const NOT_RELEASED =
  "The license server didn’t confirm the release. Try again in a minute.";
export const SUPPORT = "support@kaleodock.com";

/** What "Release this PC" asks before it does it. */
export const RELEASE = {
  title: "Release this PC?",
  text: "It forgets the key, and the spot is free for another PC.",
};

/** The trial's days left, as the core counts them: rounded up. */
export function daysLeft(left: number): string {
  return `${String(left)} ${left === 1 ? "day" : "days"} left`;
}
