import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import type { Device, Devices, LocalCore } from "./core";
import { LOW, headphonesOf, lastWords, leftWords, useDevices } from "./devices";
import { Glyph } from "./Glyph";
import { useRadios } from "./network";
import { Chip, Head, Ring, TextButton, Well } from "./parts";
import { useTick } from "./ticker";

interface HeadphonesWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "readDevices" | "readRadios" | "openSettings">;
  /** For tests and the design shots. */
  devices?: Devices;
  now?: number;
}

/** What there is to say under the figure. */
function sayOf(calendar: CalendarView, { connected, battery, minutes, last }: Device, now: number, long: boolean): string {
  if (!connected) return last === null ? "Not connected" : `Last used ${lastWords(calendar, last, now)}`;
  if (battery === null) return long ? "They don’t tell Windows their battery" : "Battery not shared";
  if (minutes !== null) return `About ${leftWords(minutes)} ${long ? "of listening left" : "left"}`;
  return battery <= LOW ? "Charge them soon" : long ? "Time left shows once it has gone down a little" : "of battery left";
}

/**
 * Headphone battery (Figma 106:3950): the charge the headphones tell
 * Windows, most of them in steps of ten. The time left comes from how fast
 * it went down since they connected, so it takes a while to show.
 */
export function HeadphonesWidget({ size, calendar, core, devices: fixed, now: fixedNow }: HeadphonesWidgetProps) {
  const list = headphonesOf(useDevices(core, fixed));
  const now = useTick("minute", fixedNow);
  const [main, ...others] = list ?? [];
  // Asked for only while there are none: without Bluetooth, pairing some is no advice.
  const [radios] = useRadios(main || fixed ? {} : core, undefined);

  if (!main) {
    return (
      <div className="kl" data-size={size}>
        <Head icon="headphones" title="Headphones" />
        {list && radios?.bluetooth === null ? (
          <span className="kd-w-label kl-say">{size === "S" ? "This PC has no Bluetooth." : "This PC has no Bluetooth. Headphones on a cable don’t tell their battery."}</span>
        ) : list ? (
          <>
            <span className="kd-w-label kl-say">{size === "S" ? "Pair Bluetooth headphones to see their battery." : "Pair Bluetooth headphones with this PC to see their battery."}</span>
            <span className="kl-foot">
              <TextButton
                onClick={() => {
                  core.openSettings?.("bluetooth");
                }}
              >
                Bluetooth
              </TextButton>
            </span>
          </>
        ) : null}
      </div>
    );
  }

  const { name, battery, connected } = main;
  const figure = battery === null ? "–" : `${String(battery)}%`;
  const low = connected && battery !== null && battery <= LOW;

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        <Head icon="headphones" title={name} />
        <span className="kl-stack" data-away={connected ? undefined : ""}>
          <span className="kd-w-display-l kl-digits">{figure}</span>
          <span className="kd-w-label kl-say">{sayOf(calendar, main, now, false)}</span>
        </span>
        <span className="kl-foot kd-w-label kl-ink">{connected ? "Connected" : "Not connected"}</span>
      </div>
    );
  }

  const chip = <Chip {...(connected ? { state: low ? ("low" as const) : ("ok" as const) } : {})}>{connected ? (low ? "Low battery" : "Connected") : "Not connected"}</Chip>;
  const ring = (px: number, stroke: number, look: string) => (
    <span className="kl-beside kl-ears" data-away={connected ? undefined : ""}>
      <Ring px={px} stroke={stroke} share={(battery ?? 0) / 100}>
        <span className={`${look} kl-digits`}>{figure}</span>
      </Ring>
      <span className="kl-stack kl-gap-2">
        <span className="kd-w-label">Battery</span>
        <span className="kd-w-body kl-say">{sayOf(calendar, main, now, true)}</span>
      </span>
    </span>
  );

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        <Head icon="headphones" title={name}>
          {chip}
        </Head>
        <span className="kl-body kl-middle">{ring(64, 6, "kd-w-title")}</span>
      </div>
    );
  }

  return (
    <div className="kl" data-size="L">
      <Head icon="headphones" title="Headphones">
        {chip}
      </Head>
      <span className="kd-w-display-s kl-cut">{name}</span>
      <span className="kl-body kl-middle">{ring(80, 7, "kd-w-display-s")}</span>
      {others.slice(0, 1).map((other) => (
        <Well key={other.id} className="kl-net kl-ears-other">
          <Glyph name="headphones" />
          <span className="kl-stack kl-gap-0">
            <span className="kd-w-title kl-cut">{other.name}</span>
            <span className="kd-w-caption">{other.connected ? "Connected" : sayOf(calendar, other, now, false)}</span>
          </span>
          {other.battery === null ? null : <span className="kd-w-title kl-digits">{`${String(other.battery)}%`}</span>}
        </Well>
      ))}
    </div>
  );
}
