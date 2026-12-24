// What a widget's tile draws on a dock on the left or right edge, where it
// is 44 px wide: a glyph over one short value (DockWidgets.css). On its own,
// so the widgets' tiles can import it without the dock.
import { use } from "react";
import { Icon } from "../design/Icon";
import type { IconName } from "../design/icons";
import { Side, breakable, useFirstThatFits } from "./side";

function Stepped({ forms, extra = false }: { forms: readonly string[]; extra?: boolean }) {
  const all = forms.map(breakable);
  const ref = useFirstThatFits(all);
  return (
    <span ref={ref} className="dock-w-figure" data-small={extra || undefined}>
      {all[0]}
    </span>
  );
}

/**
 * A tile's figure. A small tile steps it down to the first of `short` that
 * fits when it doesn't itself, or writes the first of `small` that fits in
 * its place; a wide one always writes it whole.
 */
export function Fit({
  figure,
  short = [],
  small = [figure, ...short],
  className,
}: {
  figure: string;
  short?: readonly string[] | undefined;
  small?: readonly string[];
  className?: string;
}) {
  if (use(Side)) return <Stepped forms={small} />;
  return <span className={className ? `dock-w-figure ${className}` : "dock-w-figure"}>{figure}</span>;
}

/**
 * What only the small tile draws: the glyph of a widget whose wide tile has
 * none, and the value of one that is a line of words there. Of `forms`,
 * longest first, it writes the first that fits.
 */
export function Small({ icon, forms }: { icon?: IconName; forms?: readonly string[] }) {
  if (!use(Side)) return null;
  return (
    <>
      {icon && <Icon name={icon} size={20} />}
      {forms && <Stepped forms={forms} extra />}
    </>
  );
}
