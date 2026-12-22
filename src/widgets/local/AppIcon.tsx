import type { AppName, LocalCore } from "./core";
import { useIcon } from "./useIcon";

/** An app's own icon; its first letter until it is read, or if it has none. */
export function AppIcon({ core, app, px }: { core: Pick<LocalCore, "apps">; app: AppName; px: number }) {
  const url = useIcon(core, app.id);
  if (url !== null) return <img className="kl-app-face" src={url} alt="" width={px} height={px} />;
  return (
    <span className="kl-app-face kl-app-letter kd-w-label" style={{ width: px, height: px }} aria-hidden="true">
      {String.fromCodePoint(app.name.codePointAt(0) ?? 63).toLocaleUpperCase()}
    </span>
  );
}
