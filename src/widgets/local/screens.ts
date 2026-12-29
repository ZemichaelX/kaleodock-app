// The screens Brightness dims, as the widget and its tile name and read them.
import { useReading } from "../useReading";
import type { LocalCore, ScreenLevel, Screens } from "./core";
import { useAsked } from "./useAsked";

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
