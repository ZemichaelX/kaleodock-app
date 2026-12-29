import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CalendarView } from "../../ipc/bindings";
import { BluetoothWidget } from "./BluetoothWidget";
import { ControllerWidget } from "./ControllerWidget";
import type { Device, Devices, Link, LocalCore, Nearby, NearbyNetworks, Radios } from "./core";
import { connectedWords, lastWords, leftWords, lowest, padsOf } from "./devices";
import { HeadphonesWidget } from "./HeadphonesWidget";
import { NetworkWidget } from "./NetworkWidget";
import { agreedText, percentIcon, signalWord, speedText, traced, usedText } from "./network";
import { LocalTile } from "./tiles";
import { WifiWidget } from "./WifiWidget";
import { DAY, HOUR, MINUTE } from "./when";

const calendar = { locale: "en-GB", hour12: false, firstDay: 0, firstWeek: 2 } as CalendarView;
/** Sunday 6 December 2026, 21:27. */
const NOW = new Date(2026, 11, 6, 21, 27).getTime();
const ON: Radios = { wifi: "on", bluetooth: "on" };

const link = (more: Partial<Link> = {}): Link => ({
  over: "wifi",
  main: true,
  name: "Studio 5G",
  secured: true,
  bars: 5,
  internet: true,
  most: 866_000_000,
  trace: [{ at: NOW, down: 84_200_000, up: 12_600_000 }],
  used: 3.4 * 1024 ** 3,
  ...more,
});
const device = (id: number, name: string, kind: Device["kind"], more: Partial<Device> = {}): Device => ({ id, name, kind, connected: true, battery: null, minutes: null, last: NOW - HOUR, ...more });
const BUDS = device(1, "Aura Buds Pro", "headphones", { battery: 66, minutes: 240 });
const KEYS = device(2, "Desk keyboard", "keyboard", { battery: 80 });
const SPEAKER = device(3, "Travel speaker", "speaker", { connected: false, last: NOW - 3 * DAY });
const of = (...devices: Device[]): Devices => ({ devices, pads: [] });
const near = (name: string, more: Partial<Nearby> = {}): Nearby => ({ name, signal: 70, secured: true, profile: "", connected: false, ...more });

function coreWith(more: Partial<LocalCore> = {}): LocalCore {
  return { takeKeyboard: vi.fn(), searchCities: () => Promise.resolve([]), copyText: () => Promise.resolve(), ...more };
}

const text = () => document.body.textContent;
const press = (name: string | RegExp) => {
  fireEvent.click(screen.getByRole("button", { name }));
};
/** What promises and `ms` of timers bring. */
const pass = (ms = 0) => act(() => vi.advanceTimersByTimeAsync(ms));

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(NOW);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("speeds", () => {
  it("are written in Mb/s, and Gb/s from a thousand", () => {
    expect([0, 40_000, 640_000, 84_200_000, 99_960_000, 412_400_000, 999_600_000, 2_340_000_000].map((bits) => speedText("en-GB", bits))).toEqual(["0 Mb/s", "0 Mb/s", "0.6 Mb/s", "84.2 Mb/s", "100 Mb/s", "412 Mb/s", "1.0 Gb/s", "2.3 Gb/s"]);
    expect(speedText("de-DE", 84_200_000)).toBe("84,2 Mb/s");
  });

  it("say what an adapter agreed on without a needless zero", () => {
    expect([100_000_000, 1_000_000_000, 2_500_000_000, 0].map((bits) => agreedText("en-GB", bits))).toEqual(["100 Mb/s", "1 Gb/s", "2.5 Gb/s", "–"]);
  });

  it("add up to what Windows calls a GB", () => {
    expect([null, 0, 820 * 1024 ** 2, 1000 * 1024 ** 2, 3.4 * 1024 ** 3, 212 * 1024 ** 3].map((bytes) => usedText("en-GB", bytes))).toEqual(["–", "0 MB", "820 MB", "1.0 GB", "3.4 GB", "212 GB"]);
  });

  it("draw the last minute with now at the right edge", () => {
    const { down, area, up } = traced(
      [
        { at: NOW - 2 * MINUTE, down: 9e9, up: 0 },
        { at: NOW - MINUTE / 2, down: 10_000_000, up: 0 },
        { at: NOW, down: 5_000_000, up: 0 },
      ],
      72,
      false,
    );
    expect(down).toBe("M50.00,2.00L100.00,37.00");
    expect(area.endsWith("L100,72L50.00,72Z")).toBe(true);
    expect(up).toBe("");
  });

  it("carry the line to the minute's edge from the reading just before it", () => {
    const at = (seconds: number, down: number) => ({ at: NOW - seconds * 1000, down, up: 0 });
    // Halfway between 61 s and 59 s ago, halfway between their figures.
    expect(traced([at(61, 4_000_000), at(59, 8_000_000), at(0, 10_000_000)], 72, false).down).toMatch(/^M0\.00,30\.00L1\.67,/);
    // After a pause the line begins where the readings do.
    expect(traced([at(300, 4_000_000), at(30, 8_000_000), at(0, 10_000_000)], 72, false).down).toMatch(/^M50\.00,/);
  });

  it("leave a quiet line quiet", () => {
    expect(traced([{ at: NOW, down: 10_000, up: 0 }], 72, false).down).toBe("M100.00,71.30");
    expect(traced([], 72, true).down).toBe("");
  });

  it("give a signal a word and an icon", () => {
    expect([null, 0, 1, 2, 3, 4, 5].map(signalWord)).toEqual(["–", "Weak", "Weak", "Fair", "Good", "Strong", "Strong"]);
    expect(new Set([10, 30, 60, 90].map(percentIcon)).size).toBe(4);
  });
});

describe("Network speed", () => {
  it("shows both ways, the router, the signal and today's use", () => {
    render(<NetworkWidget size="L" calendar={calendar} core={coreWith()} links={[link()]} router={{ ms: 2 }} now={NOW} />);
    for (const part of ["Wi-Fi, Studio 5G", "Online", "84.2 Mb/s", "12.6 Mb/s", "2 ms", "Strong", "3.4 GB"]) expect(text()).toContain(part);
  });

  it("asks for today's use from midnight, and only at L", async () => {
    const readNetwork = vi.fn(() => Promise.resolve([link()]));
    const readRouter = vi.fn(() => Promise.resolve({ ms: 2 }));
    render(<NetworkWidget size="M" calendar={calendar} core={coreWith({ readNetwork, readRouter })} now={NOW} />);
    await pass();
    expect(readNetwork).toHaveBeenLastCalledWith(null);
    expect(readRouter).not.toHaveBeenCalled();
    cleanup();
    render(<NetworkWidget size="L" calendar={calendar} core={coreWith({ readNetwork, readRouter })} now={NOW} />);
    await pass();
    expect(readNetwork).toHaveBeenLastCalledWith(new Date(2026, 11, 6).getTime());
    expect(readRouter).toHaveBeenCalled();
  });

  it("says a cable's speed in place of a signal", () => {
    render(<NetworkWidget size="L" calendar={calendar} core={coreWith()} links={[link({ over: "cable", name: "", bars: null, internet: false, most: 1_000_000_000 })]} router={{ ms: null }} now={NOW} />);
    for (const part of ["Ethernet", "No internet", "1 Gb/s"]) expect(text()).toContain(part);
    expect(text()).not.toContain("Ethernet,");
    expect(text()).not.toContain("Signal");
  });

  it("names each network as the Control Center does (KD-352)", () => {
    const show = (more: Partial<Link>) => {
      cleanup();
      render(<NetworkWidget size="L" calendar={calendar} core={coreWith()} links={[link({ name: "Orange", ...more })]} router={{ ms: 2 }} now={NOW} />);
      return text();
    };
    const mobile = show({ over: "cellular", bars: 3, most: 150_000_000 });
    for (const part of ["Cellular, Orange", "Signal", "Good", "Used today"]) expect(mobile).toContain(part);
    for (const part of ["Ethernet", "Cable", "Router"]) expect(mobile).not.toContain(part);
    // A VPN with no network known beneath it.
    const vpn = show({ over: "other", bars: null, most: 0 });
    for (const part of ["Internet, Orange", "Used today"]) expect(vpn).toContain(part);
    for (const part of ["Ethernet", "Cable", "Router", "Signal"]) expect(vpn).not.toContain(part);
    // One that comes as Ethernet, which the Control Center calls it too.
    const software = show({ over: "cable", bars: null, most: 0 });
    expect(software).toContain("Ethernet, Orange");
    expect(software).not.toContain("Cable");
    expect(show({ over: "cable", bars: null, most: 1_000_000_000 })).toContain("Cable1 Gb/s");
  });

  it("asks no router over a phone network", async () => {
    const readRouter = vi.fn(() => Promise.resolve({ ms: 2 }));
    render(<NetworkWidget size="L" calendar={calendar} core={coreWith({ readNetwork: () => Promise.resolve([link({ over: "cellular" })]), readRouter })} now={NOW} />);
    await pass();
    expect(text()).toContain("Cellular");
    expect(readRouter).not.toHaveBeenCalled();
  });

  it("follows the connection the internet goes over", () => {
    render(<NetworkWidget size="M" calendar={calendar} core={coreWith()} links={[link({ main: false }), link({ over: "cable", name: "Office" })]} now={NOW} />);
    expect(text()).toContain("Office");
  });

  it("leads to Windows' networks when there is none", () => {
    const openSettings = vi.fn();
    render(<NetworkWidget size="S" calendar={calendar} core={coreWith({ openSettings })} links={[]} now={NOW} />);
    press("Networks");
    expect(openSettings).toHaveBeenCalledWith("wifi");
  });
});

describe("Wi-Fi", () => {
  const show = (size: "S" | "M" | "L", more: Partial<LocalCore> = {}, { links = [link()], radios = ON, nearby }: { links?: Link[]; radios?: Radios; nearby?: NearbyNetworks } = {}) =>
    render(<WifiWidget size={size} calendar={calendar} core={coreWith(more)} links={links} router={{ ms: 2 }} radios={radios} {...(nearby ? { nearby } : {})} />);

  it("opens Windows' list with a press on the name", () => {
    const openSettings = vi.fn();
    show("S", { openSettings });
    expect(text()).toContain("Strong signal");
    press("Studio 5G. Choose a network");
    expect(openSettings).toHaveBeenCalledWith("wifi");
  });

  it("switches at once", () => {
    const setRadio = vi.fn();
    show("M", { setRadio });
    fireEvent.click(screen.getByRole("switch"));
    expect(setRadio).toHaveBeenCalledWith("wifi", false);
    expect(text()).toContain("Turn it on to connect");
  });

  it("asks for the networks nearby on a press, and again once Windows looked", async () => {
    const readNearby = vi.fn(() => Promise.resolve<NearbyNetworks>({ state: "found", networks: [near("Studio 5G", { profile: "Studio 5G", connected: true }), near("Guest", { secured: false })] }));
    show("L", { readNearby });
    await pass(30_000);
    expect(readNearby).not.toHaveBeenCalled();
    press("Show networks");
    await pass();
    expect(readNearby).toHaveBeenCalledTimes(1);
    expect(screen.getAllByText("Studio 5G")).toHaveLength(1);
    expect(text()).toContain("Guest");
    await pass(4000);
    expect(readNearby).toHaveBeenCalledTimes(2);
    // The list is not kept.
    await pass(5 * MINUTE);
    expect(readNearby).toHaveBeenCalledTimes(2);
    expect(text()).not.toContain("Guest");
  });

  it("joins one Windows knows, and leaves the rest to Windows", async () => {
    const joinNetwork = vi.fn(() => Promise.resolve(true));
    const openSettings = vi.fn();
    show("L", { joinNetwork, openSettings }, { nearby: { state: "found", networks: [near("Studio 2.4G", { profile: "Studio 2" }), near("Guest", { secured: false })] } });
    press(/Studio 2\.4G/);
    await pass();
    expect(joinNetwork).toHaveBeenCalledWith("Studio 2");
    expect(text()).toContain("Connecting");
    expect(openSettings).not.toHaveBeenCalled();
    await pass(15_000);
    expect(text()).not.toContain("Connecting");
    press(/Guest/);
    expect(openSettings).toHaveBeenCalledWith("wifi");
    expect(joinNetwork).toHaveBeenCalledTimes(1);
  });

  it("falls back to Windows' list when it can't join", async () => {
    const openSettings = vi.fn();
    show("L", { joinNetwork: () => Promise.resolve(false), openSettings }, { nearby: { state: "found", networks: [near("Attic", { profile: "Attic" })] } });
    press(/Attic/);
    await pass();
    expect(openSettings).toHaveBeenCalledWith("wifi");
    expect(text()).not.toContain("Connecting");
  });

  it("says why the list is missing", () => {
    const openSettings = vi.fn();
    show("L", { openSettings }, { nearby: { state: "denied", networks: [] } });
    press("Location settings");
    expect(openSettings).toHaveBeenCalledWith("location");
  });

  it("tells off, airplane mode, no radio and no network apart", () => {
    const said = (radios: Radios, links: Link[] = []) => {
      const { container, unmount } = show("M", {}, { radios, links });
      const words = container.textContent;
      const switches = screen.queryAllByRole("switch").length;
      unmount();
      return [words, switches];
    };
    expect(said({ wifi: "off", bluetooth: null })).toEqual(["Wi-FiOffTurn it on to connect to a network.", 1]);
    expect(said({ wifi: "disabled", bluetooth: null })).toEqual(["Wi-FiOffTurned off by airplane mode or a switch on the PC.", 1]);
    expect(said({ wifi: null, bluetooth: null })).toEqual(["Wi-FiThis PC has no Wi-Fi.", 0]);
    expect(said(ON)).toEqual(["Wi-FiNot connectedChoose a network", 1]);
  });
});

describe("Bluetooth", () => {
  const show = (size: "S" | "M" | "L", devices: Devices, more: Partial<LocalCore> = {}, radios = ON) => render(<BluetoothWidget size={size} calendar={calendar} core={coreWith(more)} devices={devices} radios={radios} now={NOW} />);

  it("names what is connected in few words", () => {
    expect(connectedWords([])).toBe("Nothing connected");
    expect(connectedWords([BUDS])).toBe("Aura Buds Pro");
    expect(connectedWords([BUDS, KEYS])).toBe("Headphones and keyboard");
    expect(connectedWords([device(1, "a", "mouse"), device(2, "b", "mouse")])).toBe("2 mice");
    expect(connectedWords([BUDS, KEYS, device(4, "m", "mouse"), device(5, "c", "controller")])).toBe("Headphones and 3 more");
    // Two of the first kind are both named: they aren't among the others too.
    expect(connectedWords([BUDS, device(6, "Old buds", "headphones"), KEYS, device(4, "m", "mouse")])).toBe("2 headphones and 2 more");
  });

  it("says how many there are when M has no room for them all", () => {
    show("M", of(BUDS, KEYS, SPEAKER));
    expect(text()).not.toContain("devices");
    cleanup();
    show("M", of(BUDS, KEYS, SPEAKER, device(4, "Mouse", "mouse")));
    expect(text()).toContain("Bluetooth, 4 devices");
  });

  it("says how many there are when L shows four of them", () => {
    show("L", of(BUDS, KEYS, SPEAKER));
    expect(text()).not.toContain("devices");
    expect(text()).toContain("last connected on");
    cleanup();
    // The fourth stands where that line was.
    show("L", of(BUDS, KEYS, SPEAKER, device(4, "Mouse", "mouse")));
    expect(text()).not.toContain("devices");
    expect(text()).not.toContain("last connected on");
    cleanup();
    show("L", of(BUDS, KEYS, SPEAKER, device(4, "Mouse", "mouse"), device(5, "Pad", "controller")));
    expect(text()).toContain("Bluetooth, 5 devices");
  });

  it("shows the lowest battery of what is connected", () => {
    const flat = device(4, "Old buds", "headphones", { connected: false, battery: 3 });
    expect(lowest([KEYS, flat, BUDS])?.name).toBe("Aura Buds Pro");
    show("S", of(BUDS, KEYS, flat));
    expect(text()).toContain("2 connected");
    expect(text()).toContain("Aura Buds Pro66%");
  });

  it("connects only what plays sound", async () => {
    const linkDevice = vi.fn(() => Promise.resolve(true));
    show("L", of(BUDS, KEYS, SPEAKER), { linkDevice });
    expect(screen.getAllByRole("button", { name: /onnect$/ })).toHaveLength(2);
    expect(text()).toContain("Travel speaker last connected on Thursday");
    press("Connect");
    await pass();
    expect(linkDevice).toHaveBeenCalledWith(3, true);
    expect(text()).toContain("Connecting");
    await pass(12_000);
    expect(text()).not.toContain("Connecting");
  });

  it("opens Windows' page when a device can't be linked", async () => {
    const openSettings = vi.fn();
    show("L", of(BUDS), { linkDevice: () => Promise.resolve(false), openSettings });
    press("Disconnect");
    await pass();
    expect(openSettings).toHaveBeenCalledWith("bluetooth");
    expect(text()).not.toContain("Disconnecting");
  });

  it("offers to add a device when none is paired", () => {
    const openSettings = vi.fn();
    show("M", of(), { openSettings });
    press("Add a device");
    expect(openSettings).toHaveBeenCalledWith("bluetooth");
  });

  it("shows the switch only where there is a radio", () => {
    show("S", of(), {}, { wifi: null, bluetooth: null });
    expect(text()).toContain("This PC has no Bluetooth.");
    expect(screen.queryByRole("switch")).toBeNull();
  });
});

describe("Headphone battery", () => {
  const show = (size: "S" | "M" | "L", ...devices: Device[]) => render(<HeadphonesWidget size={size} calendar={calendar} core={coreWith()} devices={of(...devices)} now={NOW} />);

  it("says the time left only once it is known", () => {
    show("M", BUDS);
    expect(text()).toContain("About 4h of listening left");
    cleanup();
    show("M", { ...BUDS, minutes: null });
    expect(text()).toContain("Time left shows once it has gone down a little");
  });

  it("warns when it is low", () => {
    show("M", { ...BUDS, battery: 20, minutes: null });
    expect(text()).toContain("Low battery");
    expect(text()).toContain("Charge them soon");
  });

  it("keeps the last figure of headphones that are away, and says so", () => {
    show("S", { ...BUDS, connected: false, last: NOW - DAY });
    for (const part of ["66%", "Last used yesterday", "Not connected"]) expect(text()).toContain(part);
  });

  it("says when headphones keep their battery to themselves", () => {
    show("S", { ...BUDS, battery: null });
    expect(text()).toContain("Battery not shared");
  });

  it("lists another pair at L and leaves the speaker out", () => {
    show("L", BUDS, SPEAKER, device(5, "Studio headphones", "headphones", { connected: false, battery: 82, last: NOW - DAY }));
    expect(text()).toContain("Studio headphones");
    expect(text()).not.toContain("Travel speaker");
  });

  it("dates the last use and rounds the time left", () => {
    expect([NOW - HOUR, NOW - DAY, NOW - 3 * DAY, NOW - 9 * DAY].map((last) => lastWords(calendar, last, NOW))).toEqual(["today", "yesterday", "on Thursday", "on 27 Nov"]);
    expect([540, 262, 60, 44, 2].map(leftWords)).toEqual(["9h", "4h", "1h", "40 min", "5 min"]);
  });
});

describe("Controller battery", () => {
  const PAD = device(9, "Wireless controller", "controller", { battery: 72, minutes: 540 });

  it("counts an Xbox controller on Bluetooth once", () => {
    const xbox = device(8, "Xbox Wireless Controller", "controller", { battery: 40 });
    expect(padsOf({ devices: [xbox], pads: [2] }).map(({ name }) => name)).toEqual(["Xbox Wireless Controller"]);
    expect(padsOf({ devices: [xbox], pads: [2, 0] }).map(({ name, figure, low }) => [name, figure, low])).toEqual([
      ["Xbox Wireless Controller", "40%", false],
      ["Xbox controller", "Empty", true],
    ]);
    expect(padsOf({ devices: [PAD], pads: [3, null] }).map(({ name, by }) => [name, by])).toEqual([
      ["Wireless controller", "Bluetooth"],
      ["Xbox controller 1", "Wireless"],
      ["Xbox controller 2", "On a cable"],
    ]);
  });

  it("shows the charge and the time left", () => {
    render(<ControllerWidget size="S" core={coreWith()} devices={of(PAD)} />);
    expect(text()).toContain("72%");
    expect(text()).toContain("About 9h left");
  });

  it("keeps a long word and the last minutes clear of the small ring", () => {
    const { container } = render(<ControllerWidget size="M" core={coreWith()} devices={{ devices: [], pads: [0] }} />);
    expect(container.querySelector(".kl-ring-value")?.textContent).toBe("Empty");
    expect(container.querySelector(".kl-ring-value")?.hasAttribute("data-long")).toBe(true);
    cleanup();
    render(<ControllerWidget size="M" core={coreWith()} devices={of({ ...PAD, battery: 12, minutes: 40 })} />);
    expect(text()).toContain("40 min");
    expect(text()).not.toContain("about 40 min");
  });

  it("warns about the one that is low", () => {
    render(<ControllerWidget size="L" core={coreWith()} devices={of(PAD, device(10, "Racing wheel", "controller", { battery: 20 }))} />);
    expect(text()).toContain("2 connected");
    expect(text()).toContain("Racing wheel is low. Charge before you play.");
  });

  it("has a word where Windows knows no percentage", () => {
    render(<ControllerWidget size="M" core={coreWith()} devices={{ devices: [], pads: [2] }} />);
    expect(text()).toContain("Half");
    cleanup();
    render(<ControllerWidget size="S" core={coreWith()} devices={{ devices: [], pads: [null] }} />);
    expect(text()).toContain("Powered by the cable");
  });

  it("says what to do without one", () => {
    render(<ControllerWidget size="M" core={coreWith()} devices={of(BUDS)} />);
    expect(text()).toContain("Turn on a wireless controller");
  });
});

describe("the dock tiles", () => {
  const core = coreWith({
    readNetwork: () => Promise.resolve([link()]),
    readRadios: () => Promise.resolve(ON),
    readDevices: () => Promise.resolve(of(BUDS, KEYS, device(9, "Wireless controller", "controller", { battery: 72 }))),
    openSettings: vi.fn(),
  });
  const frame = ({ label, onPress, children }: { label: string; onPress?: () => void; children: ReactNode }) => (
    <button type="button" aria-label={label} disabled={!onPress} onClick={onPress}>
      {children}
    </button>
  );

  it.each([
    ["networkSpeed", "Network, 84.2 Mb/s down, 12.6 Mb/s up. Choose a network", "84 Mb/s"],
    ["wifi", "Wi-Fi, Studio 5G. Choose a network", "Studio 5G"],
    ["bluetooth", "Bluetooth on, 3 connected. Open its settings", "3connected"],
    ["headphoneBattery", "Aura Buds Pro, 66%", "66%"],
    ["controllerBattery", "Wireless controller, 72%", "72%"],
  ] as const)("%s", async (kind, label, shown) => {
    render(<LocalTile kind={kind} id={1} calendar={calendar} core={core} frame={frame} />);
    await pass();
    expect(screen.getByRole("button", { name: label }).textContent).toBe(shown);
  });

  it("say it when the PC has no Bluetooth, not that it is off", async () => {
    const none = { ...core, readRadios: () => Promise.resolve({ ...ON, bluetooth: null }) };
    render(<LocalTile kind="bluetooth" id={1} calendar={calendar} core={none} frame={frame} />);
    await pass();
    expect(screen.getByText("No Bluetooth")).toBeTruthy();
    // There is nothing to open for it.
    expect(screen.getByRole("button").hasAttribute("disabled")).toBe(true);
  });

  // KD-639: the owner's click on Network speed did nothing.
  it("Network speed opens Windows' networks, as Wi-Fi does", async () => {
    const openSettings = vi.fn();
    render(<LocalTile kind="networkSpeed" id={1} calendar={calendar} core={{ ...core, openSettings }} frame={frame} />);
    await pass();
    fireEvent.click(screen.getByRole("button"));
    expect(openSettings.mock.calls).toEqual([["wifi"]]);
  });

  it("Network speed opens them offline too, where they are most wanted", async () => {
    const openSettings = vi.fn();
    render(<LocalTile kind="networkSpeed" id={1} calendar={calendar} core={{ ...core, readNetwork: () => Promise.resolve([]), openSettings }} frame={frame} />);
    await pass();
    fireEvent.click(screen.getByRole("button", { name: "Network, this PC is offline. Choose a network" }));
    expect(openSettings.mock.calls).toEqual([["wifi"]]);
  });

  it("Network speed has no press on a PC without Wi-Fi", async () => {
    const cable = { ...core, readNetwork: () => Promise.resolve([link({ over: "cable", name: "Office" })]), readRadios: () => Promise.resolve({ ...ON, wifi: null }) };
    render(<LocalTile kind="networkSpeed" id={1} calendar={calendar} core={cable} frame={frame} />);
    await pass();
    expect(screen.getByRole("button", { name: "Network, 84.2 Mb/s down, 12.6 Mb/s up" }).hasAttribute("disabled")).toBe(true);
  });
});
