// Sunrise and sunset, worked out on the PC (NOAA's solar equations, good
// to about a minute away from the poles). Nothing goes online.

const DAY = 86_400_000;
const RAD = Math.PI / 180;
/** The sun's upper edge at the horizon, with the air bending its light. */
const HORIZON = 90.833;
/** Civil twilight: light enough to see by. */
export const TWILIGHT = 96;

export type Sun =
  | { kind: "day"; rise: number; set: number }
  /** The sun doesn't set, or doesn't rise, that day. */
  | { kind: "up" }
  | { kind: "down" };

/** The sun's declination in radians and the equation of time in minutes at `ms`. */
function position(ms: number): { declination: number; equation: number } {
  const century = (ms / DAY + 2440587.5 - 2451545) / 36525;
  const mean = 280.46646 + century * (36000.76983 + century * 0.0003032);
  const anomaly = (357.52911 + century * (35999.05029 - 0.0001537 * century)) * RAD;
  const orbit = 0.016708634 - century * (0.000042037 + 0.0000001267 * century);
  const centre =
    Math.sin(anomaly) * (1.914602 - century * (0.004817 + 0.000014 * century)) +
    Math.sin(2 * anomaly) * (0.019993 - 0.000101 * century) +
    Math.sin(3 * anomaly) * 0.000289;
  const node = (125.04 - 1934.136 * century) * RAD;
  const longitude = (mean + centre - 0.00569 - 0.00478 * Math.sin(node)) * RAD;
  const tilt = (23.439291 - century * 0.0130042 + 0.00256 * Math.cos(node)) * RAD;
  const declination = Math.asin(Math.sin(tilt) * Math.sin(longitude));
  const y = Math.tan(tilt / 2) ** 2;
  const twice = 2 * mean * RAD;
  const equation =
    (4 *
      (y * Math.sin(twice) -
        2 * orbit * Math.sin(anomaly) +
        4 * orbit * y * Math.sin(anomaly) * Math.cos(twice) -
        0.5 * y * y * Math.sin(2 * twice) -
        1.25 * orbit * orbit * Math.sin(2 * anomaly))) /
    RAD;
  return { declination, equation };
}

/**
 * The sun over the day whose local noon is nearest `noon` (milliseconds):
 * pass the middle of the day at the place. `zenith` is how far from overhead
 * the sun is at the two times: TWILIGHT gives first and last light.
 */
export function sunOn(noon: number, latitude: number, longitude: number, zenith = HORIZON): Sun {
  const start = Math.floor(noon / DAY) * DAY;
  // Solar noon in UTC on the day that holds the place's own midday.
  const solar = (ms: number) => start + (720 - 4 * longitude - position(ms).equation) * 60_000;
  let middle = solar(noon);
  while (middle - noon > DAY / 2) middle -= DAY;
  while (noon - middle > DAY / 2) middle += DAY;
  const event = (side: -1 | 1): number | "up" | "down" => {
    let at = middle;
    for (let turn = 0; turn < 3; turn += 1) {
      const { declination } = position(at);
      const lat = latitude * RAD;
      const cos = (Math.cos(zenith * RAD) - Math.sin(lat) * Math.sin(declination)) / (Math.cos(lat) * Math.cos(declination));
      if (cos < -1) return "up";
      if (cos > 1) return "down";
      at = middle + (side * Math.acos(cos) * DAY) / (2 * Math.PI);
    }
    return at;
  };
  const rise = event(-1);
  const set = event(1);
  if (rise === "up" || set === "up") return { kind: "up" };
  if (rise === "down" || set === "down") return { kind: "down" };
  return { kind: "day", rise, set };
}

export function daylight(sun: Sun): number {
  return sun.kind === "day" ? sun.set - sun.rise : sun.kind === "up" ? DAY : 0;
}
