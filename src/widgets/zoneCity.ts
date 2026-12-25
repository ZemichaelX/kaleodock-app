/**
 * The place the clock is set for: the city of the Windows time zone
 * ("Africa/Nairobi" is Nairobi), or none for a zone with no city ("UTC", "Etc/UTC").
 */
export function zoneCity(zone: string | undefined): string | null {
  if (!zone?.includes("/") || zone.startsWith("Etc/")) return null;
  const city = zone.slice(zone.lastIndexOf("/") + 1).replaceAll("_", " ");
  return city.length > 0 ? city : null;
}
