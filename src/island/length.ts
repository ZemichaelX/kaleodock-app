// A length of time in words, the one way the app writes it (KD-255, the
// owner's ruling): under an hour "20 min", from an hour "1h 40m", and a
// whole number of hours "2h". The Island said "in 74 min" where the
// Battery widget said "1h 40m". Other languages write it the same way
// until the app has words of its own for them, as the Battery widget does.

/** `minutes` as "20 min", "2h" or "1h 40m". Whole minutes, never below 0. */
export function lengthText(minutes: number): string {
  const whole = Number.isFinite(minutes) ? Math.max(0, Math.round(minutes)) : 0;
  const hours = Math.floor(whole / 60);
  const rest = whole % 60;
  if (hours === 0) return `${String(rest)} min`;
  if (rest === 0) return `${String(hours)}h`;
  return `${String(hours)}h ${String(rest)}m`;
}
