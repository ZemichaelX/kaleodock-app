import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { useReading } from "../useReading";
import type { LocalCore, ScreenLevel, Screens, Warm } from "./core";
import { Glyph } from "./Glyph";
import { Chip, Head, Slider, TextButton, Well } from "./parts";
import { useAsked } from "./useAsked";
import { timeText } from "./when";

interface BrightnessWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "readScreens" | "setScreen" | "readWarm" | "openSettings">;
  /** For tests and the design shots. */
  screens?: Screens;
  warm?: Warm;
}

const nothing = () => Promise.resolve(null);
const same = () => null;

/** "Built-in display", the monitor's own name, or "Monitor, HDMI". */
export function screenName({ builtIn, name, cable }: ScreenLevel): string {
  if (builtIn) return "Built-in display";
  if (name !== "") return name;
  return cable === "" ? "Monitor" : `Monitor, ${cable}`;
}

/** The screens' levels; what the user sets shows at once. */
export function useScreens(core: Pick<LocalCore, "readScreens" | "setScreen">, fixed: Screens | undefined): [Screens | null, (screen: ScreenLevel, percent: number) => void] {
  const [view, ask] = useAsked(useReading(core.readScreens ?? nothing, null, same, fixed));
  return [
    view,
    ({ id }, percent) => {
      if (!view) return;
      core.setScreen?.(id, percent);
      ask({ ...view, screens: view.screens.map((one) => (one.id === id ? { ...one, percent } : one)) });
    },
  ];
}

/**
 * Brightness (Figma 211:1368): S and M for the built-in display, or the
 * first monitor on a PC without one; L for every screen that lets Windows
 * dim it, and whether Windows follows the light in the room. That is
 * switched in Windows: the setting would outlive the app.
 */
export function BrightnessWidget({ size, calendar, core, screens: fixed, warm: fixedWarm }: BrightnessWidgetProps) {
  const [view, set] = useScreens(core, fixed);
  const warm = useReading(size === "L" ? (core.readWarm ?? nothing) : nothing, null, same, fixedWarm);
  const main = view?.screens[0];

  if (!main) {
    return (
      <div className="kl" data-size={size}>
        <Head icon="sun" title="Brightness" />
        {view ? (
          <>
            <span className="kd-w-label kl-say">{size === "S" ? "This screen can’t be dimmed from here." : "This screen can’t be dimmed from here. Many monitors can once DDC/CI is on in their own menu."}</span>
            {size === "S" ? null : (
              <span className="kl-foot">
                <TextButton
                  onClick={() => {
                    core.openSettings?.("display");
                  }}
                >
                  Display settings
                </TextButton>
              </span>
            )}
          </>
        ) : null}
      </div>
    );
  }

  const slider = (screen: ScreenLevel) => (
    <Slider
      value={screen.percent}
      label={`Brightness, ${screenName(screen)}`}
      onSet={(percent) => {
        set(screen, percent);
      }}
    />
  );

  if (size !== "L") {
    return (
      <div className="kl kl-gap-8" data-size={size}>
        <Head icon="sun" title="Brightness">
          {size === "M" ? <span className="kd-w-label kl-cut">{screenName(main)}</span> : null}
        </Head>
        <span className="kd-w-display-l kl-digits">{`${String(main.percent)}%`}</span>
        <span className="kl-foot kl-dim">
          {size === "M" ? <Glyph name="sun" /> : null}
          {slider(main)}
          {size === "M" ? <Glyph name="sun" size={20} /> : null}
        </span>
      </div>
    );
  }

  const { screens, adapts } = view;
  return (
    <div className="kl" data-size="L">
      <Head icon="sun" title="Brightness">
        <Chip icon="monitor">{screens.length === 1 ? "1 display" : `${String(screens.length)} displays`}</Chip>
      </Head>
      <span className="kl-body">
        <span className={screens.length > 3 ? "kl-stack kl-gap-8 kl-screens kl-screens-many" : "kl-stack kl-gap-8 kl-screens"}>
          {screens.map((screen) => (
            <Well key={screen.id} className="kl-screen-row">
              <span className="kl-between">
                <span className="kl-title kd-w-label kl-ink">
                  <Glyph name={screen.builtIn ? "laptop" : "monitor"} />
                  <span>{screenName(screen)}</span>
                </span>
                <span className="kd-w-display-s kl-digits">{`${String(screen.percent)}%`}</span>
              </span>
              {slider(screen)}
            </Well>
          ))}
        </span>
        {warm?.on ? (
          <span className="kl-title kd-w-caption">
            <Glyph name="sunset" />
            <span>{warm.offAt === null ? "Warm screen on" : `Warm screen on until ${timeText(calendar, warm.offAt)}`}</span>
          </span>
        ) : null}
      </span>
      {adapts === null ? null : (
        <button
          type="button"
          className="kl-plain kl-between"
          aria-label={`Change with the light in the room, ${adapts ? "on" : "off"}. Open display settings`}
          onClick={() => {
            core.openSettings?.("display");
          }}
        >
          <span className="kd-w-title">Change with the light in the room</span>
          <span className="kl-link">
            <span className="kd-w-label">{adapts ? "On" : "Off"}</span>
            <Glyph name="external-link" />
          </span>
        </button>
      )}
    </div>
  );
}
