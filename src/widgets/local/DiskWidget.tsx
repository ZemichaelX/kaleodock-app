import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import type { Disk, DiskContents, LocalCore } from "./core";
import { fullOf, partsOf, stateOf, useContents, useDisks } from "./disks";
import { Glyph } from "./Glyph";
import { Bar, Chip, Head, TextButton } from "./parts";
import { megaText } from "./sizes";

interface DiskWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "readDisks" | "readContents" | "openSettings">;
  /** For tests and the design shots. */
  disks?: readonly Disk[];
  contents?: DiskContents;
}

/** A drive's row in M. */
function Drive({ locale, disk }: { locale: string; disk: Disk }) {
  const { letter, name } = disk;
  return (
    <span className="kl-stack kl-fill">
      <span className="kl-between kl-fill">
        <span className="kl-title kd-w-title">
          <Glyph name="hard-drive" />
          <span>{name === "" ? letter : `${letter} ${name}`}</span>
        </span>
        <span className="kd-w-label kl-digits kl-whole">{`${megaText(locale, disk.freeMb)} free of ${megaText(locale, disk.sizeMb)}`}</span>
      </span>
      <Bar share={fullOf(disk) / 100} state={stateOf(fullOf(disk))} />
    </span>
  );
}

/**
 * Disk space (Figma 106:2730): what is free on each drive. L shows what
 * fills Windows' own drive, counted from the folders for apps, photos and
 * videos; everything else on it is one part, so the parts add up.
 */
export function DiskWidget({ size, calendar, core, disks: fixed, contents: fixedContents }: DiskWidgetProps) {
  const disks = useDisks(core, fixed);
  const contents = useContents(size === "L" ? core.readContents : undefined, fixedContents);
  const { locale } = calendar;
  const main = disks?.[0];

  if (!main) {
    return (
      <div className="kl" data-size={size}>
        <Head icon="hard-drive" title="Disk space" />
        {disks ? <span className="kd-w-label kl-say">Windows shows no drive here.</span> : null}
      </div>
    );
  }

  const full = fullOf(main);
  const free = megaText(locale, main.freeMb);
  const all = `free of ${megaText(locale, main.sizeMb)}`;

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        <Head icon="hard-drive" title={`Disk ${main.letter}`} />
        <span className="kl-stack">
          <span className="kd-w-display-l kl-digits">{free}</span>
          <span className="kd-w-label">{all}</span>
        </span>
        <span className="kl-foot kl-stack kl-fill">
          <Bar share={full / 100} state={stateOf(full)} />
        </span>
      </div>
    );
  }

  const state = stateOf(full);
  if (size === "M") {
    const shown = disks.length > 3 ? disks.slice(0, 2) : disks;
    const rest = disks.slice(shown.length);
    return (
      <div className="kl" data-size="M">
        <Head icon="laptop" title="This PC">
          <Chip state={state}>{`${main.letter} ${String(full)}% full`}</Chip>
        </Head>
        <span className="kl-body kl-drives" data-tight={shown.length > 2 ? "" : undefined}>
          {shown.map((disk) => (
            <Drive key={disk.letter} locale={locale} disk={disk} />
          ))}
          {rest.length === 0 ? null : (
            <span className="kd-w-label">{`${String(rest.length)} more, ${megaText(
              locale,
              rest.reduce((sum, { freeMb }) => sum + freeMb, 0),
            )} free`}</span>
          )}
        </span>
      </div>
    );
  }

  const parts = partsOf(main, contents?.counted ?? null);
  const bin = contents?.binMb ?? null;
  return (
    <div className="kl" data-size="L">
      <Head icon="hard-drive" title={`Storage, ${main.letter}`}>
        <Chip state={state}>{`${String(full)}% full`}</Chip>
      </Head>
      <span className="kl-body">
        <span className="kl-time kl-gap-8">
          <span className="kd-w-display-xl kl-digits">{free}</span>
          <span className="kd-w-label">{all}</span>
        </span>
        <span className="kl-parts" aria-hidden="true">
          {parts.map(({ key, mb }) => (mb > 0 ? <span key={key} data-part={key} style={{ flexGrow: mb }} /> : null))}
        </span>
        <span className="kl-stack kl-fill">
          {parts.map(({ key, word, mb }) => (
            <span key={key} className="kl-between kl-fill">
              <span className="kl-part kd-w-label kl-ink">
                <span data-part={key} aria-hidden="true" />
                {word}
              </span>
              <span className="kd-w-title kl-digits">{megaText(locale, mb)}</span>
            </span>
          ))}
        </span>
        {contents && !contents.counted ? <span className="kd-w-label kl-say">Adding up what fills it. This takes a minute or two.</span> : null}
      </span>
      <span className="kl-foot kl-between kl-fill">
        <span className="kd-w-label">{bin === null ? "" : bin < 1 ? "The Recycle Bin is empty" : `Recycle Bin holds ${megaText(locale, bin)}`}</span>
        <TextButton
          icon="trash"
          label="Clean up in Windows settings"
          onClick={() => {
            core.openSettings?.("storage");
          }}
        >
          Clean up
        </TextButton>
      </span>
    </div>
  );
}
