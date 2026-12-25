import { useRef, useState } from "react";
import type { WidgetSize } from "../../ipc/bindings";
import { coloursOf, lineFor, nameOf, readColours } from "./colour";
import { Swatch } from "./Swatch";
import type { LocalCore } from "./core";
import { Glyph } from "./Glyph";
import type { Palette } from "./palettes";
import { MOST_COLOURS, bestPairs, pairLine, paletteStore } from "./palettes";
import { Area, Chip, Field, Form, Head, TextButton } from "./parts";
import { useStore } from "./store";
import { useCopiedText } from "./useCopied";

interface PaletteWidgetProps {
  id: number;
  size: WidgetSize;
  core: Pick<LocalCore, "copyText" | "takeKeyboard">;
  /** For tests and the design shots. */
  palette?: Palette;
}

/** The side of the small copy of a picture its colours are counted in. */
const SMALL = 96;

/** The colours of a picture the user chose, read here and nowhere else. */
async function fromPicture(file: File): Promise<string> {
  const picture = await createImageBitmap(file, { resizeWidth: SMALL, resizeHeight: SMALL });
  const canvas = document.createElement("canvas");
  canvas.width = SMALL;
  canvas.height = SMALL;
  const context = canvas.getContext("2d", { willReadFrequently: true });
  if (!context) return "";
  context.drawImage(picture, 0, 0);
  picture.close();
  return coloursOf(context.getImageData(0, 0, SMALL, SMALL).data, MOST_COLOURS)
    .map((hex) => lineFor({ hex, name: nameOf(hex) }))
    .join("\n");
}

function PaletteForm({ size, palette, takeKeyboard, onSave, onCancel }: { size: WidgetSize; palette: Palette; takeKeyboard: () => void; onSave: (palette: Palette) => void; onCancel: () => void }) {
  const [name, setName] = useState(palette.name);
  const [lines, setLines] = useState(() => palette.colours.map(lineFor).join("\n"));
  const file = useRef<HTMLInputElement>(null);
  const colours = readColours(lines, MOST_COLOURS);
  return (
    <div className="kl" data-size={size}>
      {size === "L" ? <Head icon="palette" title="Palette" /> : null}
      <Form
        ready={colours.length > 0 && name.trim() !== ""}
        takeKeyboard={takeKeyboard}
        onSave={() => {
          onSave({ name: name.trim(), colours });
        }}
        onCancel={onCancel}
        small={size === "S"}
        removes="Take the colours from a picture"
        removeIcon="image"
        onRemove={() => {
          file.current?.click();
        }}
      >
        <Field label="Name" value={name} onChange={setName} />
        <Area lines autoFocus most={400} label="One colour on each line, like #1F3A5F Ink" value={lines} onChange={setLines} />
        <input
          ref={file}
          type="file"
          accept="image/*"
          hidden
          aria-label="Picture"
          onChange={(event) => {
            const picture = event.target.files?.[0];
            event.target.value = "";
            if (!picture) return;
            void fromPicture(picture).then(
              (found) => {
                if (found !== "") setLines(found);
              },
              // Not a picture it can read: what was there stays.
              () => undefined,
            );
          }}
        />
      </Form>
    </div>
  );
}

/**
 * Palette (Figma 261:25707): five colours of a project, each copied by
 * pressing it. The title opens the list to change, or to fill from a picture.
 */
export function PaletteWidget({ id, size, core, palette: fixed }: PaletteWidgetProps) {
  const [palette, set] = useStore(paletteStore, id, fixed);
  const [copied, copy] = useCopiedText(core.copyText);
  const [editing, setEditing] = useState(false);
  const { name, colours } = palette;

  if (editing) {
    return (
      <PaletteForm
        size={size}
        palette={palette}
        takeKeyboard={core.takeKeyboard}
        onSave={(next) => {
          set(() => next);
          setEditing(false);
        }}
        onCancel={() => {
          setEditing(false);
        }}
      />
    );
  }

  const edit = () => {
    setEditing(true);
  };
  const title = (
    <button type="button" className="kl-plain kl-cut" aria-label={`${name}. Change the palette`} onClick={edit}>
      <Head icon="palette" title={size === "S" ? "Palette" : name} />
    </button>
  );

  if (size === "S") {
    const just = colours.find(({ hex }) => hex === copied);
    return (
      <div className="kl kl-palette-s" data-size="S">
        {title}
        <span className="kl-palette-strip">
          {colours.map((one, at) => (
            <Swatch
              key={at}
              hex={one.hex}
              className="kl-swatch-strip"
              label={`Copy ${one.name}, ${one.hex}`}
              onClick={() => {
                copy(one.hex);
              }}
            />
          ))}
        </span>
        <span className="kl-foot kd-w-label kl-two">{just ? `Copied ${just.name}` : name}</span>
      </div>
    );
  }

  const [best, next] = bestPairs(colours);

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        <span className="kl-between kl-head">
          {title}
          <Chip>{colours.length === 1 ? "1 colour" : `${String(colours.length)} colours`}</Chip>
        </span>
        <span className="kl-palette-row">
          {colours.map((one, at) => (
            <button
              key={at}
              type="button"
              className="kl-plain"
              aria-label={`Copy ${one.name}, ${one.hex}`}
              onClick={() => {
                copy(one.hex);
              }}
            >
              <Swatch hex={one.hex} className="kl-swatch-row" />
              <span className="kd-w-caption">{copied === one.hex ? "Copied" : one.hex.slice(1)}</span>
            </button>
          ))}
        </span>
        {best ? <span className="kl-foot kd-w-caption kl-one">{pairLine(best)}</span> : null}
      </div>
    );
  }

  const everything = colours.map(lineFor).join("\n");
  return (
    <div className="kl" data-size="L">
      <span className="kl-between kl-head">
        {title}
        <TextButton
          icon={copied === everything ? "check" : "copy"}
          onClick={() => {
            copy(everything);
          }}
        >
          {copied === everything ? "Copied" : "Copy all"}
        </TextButton>
      </span>
      <span className="kl-body kl-palette-list">
        {colours.map((one, at) => (
          <button
            key={at}
            type="button"
            className="kl-plain kl-palette-line"
            aria-label={`Copy ${one.name}, ${one.hex}`}
            onClick={() => {
              copy(one.hex);
            }}
          >
            <Swatch hex={one.hex} className="kl-swatch-line" />
            <span className="kl-stack">
              <span className="kd-w-title kl-one">{one.name}</span>
              <span className="kd-w-caption">{one.hex}</span>
            </span>
            <Glyph name={copied === one.hex ? "check" : "copy"} className="kl-quiet" />
          </button>
        ))}
      </span>
      {best ? <span className="kd-w-caption kl-two">{next ? `${pairLine(best)}. ${pairLine(next)}` : pairLine(best)}</span> : null}
    </div>
  );
}
