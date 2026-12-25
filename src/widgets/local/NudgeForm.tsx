import { useState } from "react";
import type { WidgetSize } from "../../ipc/bindings";
import { Switch } from "../../design/Switch";
import { Asked, Field, Form, Head } from "./parts";
import type { GlyphName } from "./Glyph";

interface Asking {
  words: string;
  value: number;
  least: number;
  most: number;
}

/** What a reminder asks when its title is pressed: a number or two, and whether it makes a sound. */
export function NudgeForm({ size, icon, title, numbers, sound, takeKeyboard, onSave, onCancel, removes, onRemove }: {
  size: WidgetSize;
  icon: GlyphName;
  title: string;
  numbers: readonly Asking[];
  sound: boolean;
  takeKeyboard: () => void;
  onSave: (numbers: number[], sound: boolean) => void;
  onCancel: () => void;
  removes?: string;
  onRemove?: () => void;
}) {
  const [texts, setTexts] = useState(() => numbers.map(({ value }) => String(value)));
  const [on, setOn] = useState(sound);
  const values = texts.map(Number);
  const ready = numbers.every(({ least, most }, at) => {
    const value = values[at] ?? NaN;
    return Number.isInteger(value) && value >= least && value <= most;
  });
  return (
    <div className="kl" data-size={size}>
      {size === "L" ? <Head icon={icon} title={title} /> : null}
      <Form
        ready={ready}
        takeKeyboard={takeKeyboard}
        onSave={() => {
          onSave(values, on);
        }}
        onCancel={onCancel}
        removes={removes}
        removeIcon="minus"
        small={size === "S"}
        onRemove={onRemove}
      >
        {numbers.map(({ words, most }, at) => (
          <Asked key={words} words={words}>
            <Field
              type="number"
              label={words}
              most={most}
              value={texts[at] ?? ""}
              autoFocus={at === 0}
              onChange={(text) => {
                setTexts((was) => was.map((one, place) => (place === at ? text : one)));
              }}
            />
          </Asked>
        ))}
        <Asked words="Sound">
          <Switch on={on} label="Sound" onChange={setOn} />
        </Asked>
      </Form>
    </div>
  );
}
