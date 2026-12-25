import { useState } from "react";
import type { WidgetSize } from "../../ipc/bindings";
import type { Named } from "./colour";
import { gradeOf, lineFor, named, nameOf, ratioText, readColour } from "./colour";
import type { LocalCore } from "./core";
import type { Pair } from "./palettes";
import { checked, pairLine, pairName, pairStore, ratioOf, swapped } from "./palettes";
import { Chip, Field, Form, GlyphButton, Head, Hero, TextButton } from "./parts";
import { canPick, pickColour } from "./picks";
import { useStore } from "./store";

interface ContrastWidgetProps {
  id: number;
  size: WidgetSize;
  core: Pick<LocalCore, "takeKeyboard">;
  /** For tests and the design shots. */
  pairs?: readonly Pair[];
}

function readOne(text: string): Named | null {
  const found = readColour(text);
  return found ? named(found) : null;
}

function PairForm({ size, pair, takeKeyboard, onSave, onCancel }: { size: WidgetSize; pair: Pair; takeKeyboard: () => void; onSave: (pair: Pair) => void; onCancel: () => void }) {
  // S has room for the code alone: a name was cut there (KD-258).
  const line = (colour: Named) => (size === "S" ? colour.hex : lineFor(colour));
  const [texts, setTexts] = useState({ text: line(pair.text), back: line(pair.back) });
  const [text, back] = [readOne(texts.text), readOne(texts.back)];
  const ask = (part: "text" | "back", label: string) => (
    <span className="kl-fields">
      <Field
        label={label}
        value={texts[part]}
        autoFocus={part === "text"}
        onChange={(value) => {
          setTexts((was) => ({ ...was, [part]: value }));
        }}
      />
      {canPick() ? (
        <GlyphButton
          icon="eyedropper"
          label={`Pick the ${label.toLowerCase()} from the screen`}
          onClick={() => {
            void pickColour().then((hex) => {
              if (hex !== null) setTexts((was) => ({ ...was, [part]: line({ hex, name: nameOf(hex) }) }));
            });
          }}
        />
      ) : null}
    </span>
  );
  return (
    <div className="kl" data-size={size}>
      {size === "L" ? <Head icon="eye" title="Contrast" /> : null}
      <Form
        ready={text !== null && back !== null}
        takeKeyboard={takeKeyboard}
        onSave={() => {
          if (text && back) onSave({ text, back });
        }}
        onCancel={onCancel}
      >
        {ask("text", "Text colour")}
        {ask("back", "Background")}
      </Form>
    </div>
  );
}

/**
 * Contrast checker (Figma 261:28119): how well two colours read together, by
 * WCAG. L keeps the last four pairs. The title opens the two to change.
 */
export function ContrastWidget({ id, size, core, pairs: fixed }: ContrastWidgetProps) {
  const [pairs, set] = useStore(pairStore, id, fixed);
  const [editing, setEditing] = useState(false);
  const [main, next] = pairs;
  if (!main) return null;

  if (editing) {
    return (
      <PairForm
        size={size}
        pair={main}
        takeKeyboard={core.takeKeyboard}
        onSave={(pair) => {
          set((was) => checked(was, pair));
          setEditing(false);
        }}
        onCancel={() => {
          setEditing(false);
        }}
      />
    );
  }

  const ratio = ratioOf(main);
  const grade = gradeOf(ratio);
  const chip = <Chip state={grade.state}>{grade.name}</Chip>;
  const title = (
    <button
      type="button"
      className="kl-plain"
      aria-label="Contrast. Change the colours"
      onClick={() => {
        setEditing(true);
      }}
    >
      <Head icon="eye" title="Contrast" />
    </button>
  );
  const look = { background: main.back.hex, color: main.text.hex };

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        {title}
        <span className="kl-ratio" title={pairName(main)}>
          <Hero figure={ratioText(ratio)} words=":1" />
        </span>
        <span className="kl-foot">{chip}</span>
      </div>
    );
  }

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        <span className="kl-between kl-head">
          {title}
          {chip}
        </span>
        <span className="kl-contrast-m">
          <span className="kl-swatch kl-sample" style={look} aria-hidden="true">
            <span className="kd-w-display-s">Aa</span>
          </span>
          <span className="kl-stack kl-most">
            <Hero figure={ratioText(ratio)} words=":1" />
            <span className="kd-w-label kl-one">{pairName(main)}</span>
          </span>
        </span>
        {next ? <span className="kd-w-caption kl-one">{pairLine(next)}</span> : null}
      </div>
    );
  }

  return (
    <div className="kl" data-size="L">
      <span className="kl-between kl-head">
        {title}
        <TextButton
          icon="exchange"
          onClick={() => {
            set(swapped);
          }}
        >
          Swap
        </TextButton>
      </span>
      <span className="kl-body">
        <span className="kl-swatch kl-sample kl-sample-wide" style={look} aria-hidden="true">
          <span className="kd-w-display-s kl-one">{pairName(main)}</span>
        </span>
        {pairs.map((pair, at) => {
          const each = ratioOf(pair);
          const { name, state } = gradeOf(each);
          return (
            <button
              key={at}
              type="button"
              className="kl-plain kl-between kl-fill"
              aria-pressed={at === 0}
              aria-label={`${pairLine(pair)}. Show`}
              onClick={() => {
                set((was) => checked(was, pair));
              }}
            >
              <span className="kl-graded">
                <span className="kl-swatch kl-swatch-pair" style={{ background: `linear-gradient(135deg, ${pair.text.hex} 50%, ${pair.back.hex} 50%)` }} />
                <span className="kd-w-label kl-ink kl-one">{pairName(pair)}</span>
              </span>
              <span className="kl-graded">
                <span className="kd-w-title">{`${ratioText(each)}:1`}</span>
                <Chip state={state}>{name}</Chip>
              </span>
            </button>
          );
        })}
      </span>
    </div>
  );
}
