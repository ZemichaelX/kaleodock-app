import { useState } from "react";
import type { WidgetSize } from "../../ipc/bindings";
import type { Coded, Mode } from "./base64";
import { convert, guess, length } from "./base64";
import type { LocalCore } from "./core";
import { Glyph } from "./Glyph";
import { Area, ChipButton, Head, Tabs, TextButton } from "./parts";
import { useCopied } from "./useCopied";

interface Base64WidgetProps {
  size: WidgetSize;
  core: Pick<LocalCore, "takeKeyboard" | "copyText" | "pasteText">;
  /** For tests and the design shots. */
  text?: string;
}

const MODES = [
  { key: "encode", name: "Encode" },
  { key: "decode", name: "Decode" },
] as const;

/** The longest text the widget takes, and the most of a result it draws. */
const MOST = 100_000;
const DRAWN = 2000;

function saidOf(coded: Coded): string {
  if (coded.kind === "text") return coded.text;
  return coded.kind === "wrong" ? "Not Base64" : "Not text";
}

function countOf(coded: Coded, mode: Mode): string {
  if (coded.kind === "wrong") return "Letters, digits, + and / only";
  if (coded.kind === "bytes") return `${String(coded.count)} ${coded.count === 1 ? "byte" : "bytes"}, perhaps a file`;
  const count = length(coded.text);
  return `${String(count)} ${count === 1 ? "character" : "characters"}${mode === "decode" ? ", UTF-8" : ""}`;
}

/**
 * Base64 (Figma 272:28148): S turns what you copied into Base64 or back, M
 * and L take typing too. What is typed stays in the widget and isn't saved.
 */
export function Base64Widget({ size, core, text: fixed }: Base64WidgetProps) {
  const [text, setText] = useState(fixed ?? "");
  const [mode, setMode] = useState<Mode>(() => guess(fixed ?? ""));
  const [empty, setEmpty] = useState(false);
  const [copied, copy] = useCopied(core.copyText);
  const coded = convert(text, mode);
  const blank = text === "";

  const paste = () => {
    void core.pasteText?.().then(
      (found) => {
        const next = (found ?? "").slice(0, MOST);
        setEmpty(next === "");
        if (next === "") return;
        setText(next);
        setMode(guess(next));
      },
      () => {
        setEmpty(true);
      },
    );
  };
  const copyIt = () => {
    if (coded.kind === "text") copy(coded.text);
  };

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        <Head icon="exchange" title="Base64" />
        {blank ? (
          <>
            <span className="kd-w-title kl-say">{empty ? "No text on the clipboard" : "Copy some text, then press Paste"}</span>
            <span className="kl-foot kl-actions">
              <TextButton primary icon="clipboard" onClick={paste}>
                Paste
              </TextButton>
            </span>
          </>
        ) : (
          <>
            <span className="kl-actions">
              <ChipButton
                icon="exchange"
                onClick={() => {
                  setMode(mode === "encode" ? "decode" : "encode");
                }}
              >
                {mode === "encode" ? "Encoded" : "Decoded"}
              </ChipButton>
              <ChipButton icon="clipboard" label="Paste again" onClick={paste} />
            </span>
            <button type="button" className="kl-plain kl-most kl-stack" aria-label={`${saidOf(coded).slice(0, 200)}. Copy`} disabled={coded.kind !== "text"} onClick={copyIt}>
              <span className="kl-code-big kl-code-two">{saidOf(coded).slice(0, 200)}</span>
              <span className="kd-w-caption">{copied ? "Copied" : coded.kind === "text" ? "Press to copy" : countOf(coded, mode)}</span>
            </button>
          </>
        )}
      </div>
    );
  }

  const input = (
    <Area
      label={mode === "encode" ? "Type or paste text" : "Type or paste Base64"}
      className="kl-code-input"
      value={text}
      most={MOST}
      onFocus={core.takeKeyboard}
      onChange={setText}
    />
  );
  const output = (
    <span className={size === "L" ? "kl-code-big kl-code-out" : "kl-code-big kl-code-one"} data-long={saidOf(coded).length > 26 ? "" : undefined} data-quiet={coded.kind === "text" ? undefined : ""}>
      {blank ? "" : saidOf(coded).slice(0, DRAWN)}
    </span>
  );
  const head = (
    <Head icon="exchange" title="Base64">
      <Tabs label="Turn it" tabs={MODES} picked={mode} onPick={setMode} />
    </Head>
  );

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        {head}
        <span className="kl-well kl-code">
          {input}
          {output}
        </span>
        <span className="kl-foot kl-between">
          <span className="kd-w-caption">{blank ? "Nothing leaves this PC" : countOf(coded, mode)}</span>
          <ChipButton icon={copied ? "check" : blank ? "clipboard" : "copy"} onClick={blank ? paste : copyIt}>
            {copied ? "Copied" : blank ? "Paste" : "Copy"}
          </ChipButton>
        </span>
      </div>
    );
  }

  return (
    <div className="kl" data-size="L">
      {head}
      <span className="kl-body">
        <span className="kl-stack">
          <span className="kd-w-caption">Input</span>
          <span className="kl-well kl-code kl-fill">{input}</span>
        </span>
        <span className="kl-stack">
          <span className="kd-w-caption">Output</span>
          <span className="kl-well kl-code kl-fill">{output}</span>
        </span>
        <span className="kl-note">
          <Glyph name="shield-check" size={16} />
          <span className="kd-w-caption">{`${mode === "encode" ? "Encodes" : "Decodes"} as you type. Nothing leaves this PC`}</span>
        </span>
      </span>
      <span className="kl-between">
        <span className="kd-w-label kl-cut">{blank ? (empty ? "No text on the clipboard" : "Nothing typed yet") : countOf(coded, mode)}</span>
        <span className="kl-actions">
          <TextButton icon="clipboard" primary={blank} onClick={paste}>
            Paste
          </TextButton>
          {blank ? null : (
            <TextButton primary icon={copied ? "check" : "copy"} disabled={coded.kind !== "text"} onClick={copyIt}>
              {copied ? "Copied" : "Copy"}
            </TextButton>
          )}
        </span>
      </span>
    </div>
  );
}
