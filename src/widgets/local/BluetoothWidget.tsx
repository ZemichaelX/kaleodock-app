import { useEffect, useState } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { Switch } from "../../design/Switch";
import type { Device, Devices, LocalCore, Radios } from "./core";
import { connectedWords, deviceIcon, deviceState, lastWords, linkable, lowest, useDevices } from "./devices";
import { Glyph } from "./Glyph";
import { useRadios } from "./network";
import { Head, TextButton, Well } from "./parts";
import { useTick } from "./ticker";

interface BluetoothWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "readRadios" | "setRadio" | "readDevices" | "linkDevice" | "openSettings">;
  /** For tests and the design shots. */
  devices?: Devices;
  radios?: Radios;
  now?: number;
}

/** Connecting takes no longer; then it didn't work. */
const LINKED = 12_000;

function LinkButton({ device, core }: { device: Device; core: BluetoothWidgetProps["core"] }) {
  /** What was asked for, until the device is so. */
  const [asked, setAsked] = useState<boolean | null>(null);
  const waits = asked !== null && asked !== device.connected;
  useEffect(() => {
    if (!waits) return undefined;
    const over = window.setTimeout(() => {
      setAsked(null);
    }, LINKED);
    return () => {
      window.clearTimeout(over);
    };
  }, [waits]);
  return (
    <TextButton
      off={waits}
      onClick={() => {
        const wanted = !device.connected;
        setAsked(wanted);
        void core.linkDevice?.(device.id, wanted).then((done) => {
          if (done) return;
          setAsked(null);
          core.openSettings?.("bluetooth");
        });
      }}
    >
      {waits ? (asked ? "Connecting" : "Disconnecting") : device.connected ? "Disconnect" : "Connect"}
    </TextButton>
  );
}

/**
 * Bluetooth (Figma 210:3433): what is connected, with its battery, and the
 * switch, which is the Control Center's own. L can connect and disconnect
 * headphones and speakers; Windows lets no app do that for the rest, which
 * connect by themselves.
 */
export function BluetoothWidget({ size, calendar, core, devices: fixed, radios: fixedRadios, now: fixedNow }: BluetoothWidgetProps) {
  const devices = useDevices(core, fixed)?.devices;
  const [radios, setRadio] = useRadios(core, fixedRadios);
  const now = useTick("minute", fixedNow);
  const on = radios?.bluetooth === "on";
  const add = () => {
    core.openSettings?.("bluetooth");
  };

  // M has room for three and L for four: with more the header says how many there are.
  const room = size === "M" ? 3 : 4;
  const title = size !== "S" && on && devices && devices.length > room ? `Bluetooth, ${String(devices.length)} devices` : "Bluetooth";
  const head = (
    <Head icon={on ? "bluetooth" : "bluetooth-off"} title={title}>
      {radios?.bluetooth ? (
        <Switch
          on={on}
          label="Bluetooth"
          onChange={(wanted) => {
            setRadio("bluetooth", wanted);
          }}
        />
      ) : null}
    </Head>
  );

  if (!on) {
    const why = radios === null ? "" : radios.bluetooth === null ? "This PC has no Bluetooth." : radios.bluetooth === "disabled" ? "Turned off by airplane mode or a switch on the PC." : "Turn it on to use your devices.";
    return (
      <div className="kl" data-size={size}>
        {head}
        {why === "" ? null : (
          <span className="kl-stack">
            {radios?.bluetooth === null ? null : <span className="kd-w-display-s">Off</span>}
            <span className="kd-w-label kl-say">{why}</span>
          </span>
        )}
      </div>
    );
  }
  if (!devices) {
    return (
      <div className="kl" data-size={size}>
        {head}
      </div>
    );
  }

  const connected = devices.filter((device) => device.connected);

  if (size === "S") {
    const least = lowest(devices);
    return (
      <div className="kl" data-size="S">
        {head}
        <span className="kl-stack">
          <span className="kd-w-display-s">{connected.length === 0 ? "On" : `${String(connected.length)} connected`}</span>
          <span className="kd-w-label kl-two-lines">{connectedWords(connected)}</span>
        </span>
        {least ? (
          <span className="kl-foot kl-title kd-w-caption">
            <Glyph name={least.battery >= 60 ? "battery-full" : least.battery > 20 ? "battery-half" : "battery-low"} />
            {connected.length === 1 ? null : <span dir="auto">{least.name}</span>}
            <span className="kl-digits kl-whole">{`${String(least.battery)}%`}</span>
          </span>
        ) : null}
      </div>
    );
  }

  if (devices.length === 0) {
    return (
      <div className="kl" data-size={size}>
        {head}
        <span className="kd-w-label kl-say">No devices are paired with this PC yet.</span>
        <span className="kl-foot">
          <TextButton icon="add" wide={size === "L"} onClick={add}>
            Add a device
          </TextButton>
        </span>
      </div>
    );
  }

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        {head}
        <span className="kl-body kl-devices">
          {devices.slice(0, 3).map((device) => (
            <span key={device.id} className="kl-device" data-on={device.connected ? "" : undefined}>
              <Glyph name={deviceIcon(device)} />
              <span className="kd-w-title kl-cut" dir="auto">{device.name}</span>
              <span className="kd-w-caption">{deviceState(device)}</span>
              <span className="kl-dot" aria-hidden="true" />
            </span>
          ))}
        </span>
      </div>
    );
  }

  // Its line stands under three; a fourth device takes its place.
  const away = devices.length > 3 ? undefined : devices.find((device) => !device.connected && device.last !== null);
  return (
    <div className="kl" data-size="L">
      {head}
      <span className="kl-body">
        <span className={devices.length > 3 ? "kl-stack kl-device-list kl-device-many" : "kl-stack kl-device-list"}>
          {devices.map((device) => (
            <Well key={device.id} className="kl-net kl-device-row">
              <span className="kl-device-icon" data-on={device.connected ? "" : undefined}>
                <Glyph name={deviceIcon(device)} />
              </span>
              <span className="kl-stack kl-gap-0">
                <span className="kd-w-title kl-cut" dir="auto">{device.name}</span>
                <span className="kd-w-caption">{deviceState(device)}</span>
              </span>
              {linkable(device) ? <LinkButton device={device} core={core} /> : null}
            </Well>
          ))}
        </span>
        {away && away.last !== null ? <span className="kd-w-caption kl-cut">{`${away.name} last connected ${lastWords(calendar, away.last, now)}`}</span> : null}
      </span>
      <TextButton icon="add" wide onClick={add}>
        Add a device
      </TextButton>
    </div>
  );
}
