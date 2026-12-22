import { useState } from "react";
import type { WidgetSize } from "../../ipc/bindings";
import type { LocalCore } from "./core";
import type { BadJson, GoodJson } from "./json";
import { coloured, countText, preview, readJson, sizeText } from "./json";
import { Chip, GlyphButton, Head, Tabs, TextButton } from "./parts";
import { useCopied } from "./useCopied";

interface JsonWidgetProps {
  size: WidgetSize;
  core: Pick<LocalCore, "copyText" | "pasteText">;
  /** For tests and the design shots. */
  text?: string;
}

/** The most lines L draws; Copy has them all. */
const DRAWN = 400;
/** The most of one line that is drawn. */
const WIDE = 4000;

/** The most text it checks. The app sends one character more when there is more. */
const MOST = 4_000_000;

type Pasted = { text: string; json: GoodJson | BadJson } | "none" | "long" | null;

function read(text: string | null): Pasted {
  if (text !== null && text.length > MOST) return "long";
  const json = text === null ? null : readJson(text);
  return text === null || json === null ? "none" : { text, json };
}

/** What was on the clipboard when it was last asked for. Kept only while the widget shows it: copied text can be anything. */
export function useJson(pasteText: LocalCore["pasteText"], fixed: string | undefined): [Pasted, () => void] {
  const [pasted, setPasted] = useState<Pasted>(() => (fixed === undefined ? null : read(fixed)));
  const paste = () => {
    void pasteText?.().then(
      (text) => {
        setPasted(read(text));
      },
      () => {
        setPasted("none");
      },
    );
  };
  return [pasted, paste];
}

function Line({ text }: { text: string }) {
  return (
    <span className="kl-code-line">
      {coloured(text.slice(0, WIDE)).map(({ part, colour }, at) =>
        colour === null ? part : (
          <span key={at} data-colour={colour}>
            {part}
          </span>
        ),
      )}
    </span>
  );
}

const whereText = ({ line, column }: BadJson) => `Line ${String(line)}, column ${String(column)}`;

/** The line the mistake is on, with a mark under it. */
function Mistake({ text, json }: { text: string; json: BadJson }) {
  const line = text.split(/\r\n|\n|\r/)[json.line - 1] ?? "";
  // Long lines are cut to what stands around the mistake.
  const from = Math.max(0, json.column - 24);
  return (
    <>
      <span className="kl-code-line">{`${from > 0 ? "…" : ""}${line.slice(from, from + 60)}`}</span>
      <span className="kl-code-line" data-mark="" aria-hidden="true">{`${" ".repeat(json.column - 1 - from + (from > 0 ? 1 : 0))}^`}</span>
      <span className="kd-w-label">{`${whereText(json)}: ${json.wanted} was expected`}</span>
    </>
  );
}

/**
 * JSON formatter (Figma 268:28820): S says whether what you copied is valid,
 * M shows its start, L all of it, formatted or on one line. It reads the
 * clipboard when it is pressed, not on its own.
 */
export function JsonWidget({ size, core, text: fixed }: JsonWidgetProps) {
  const [pasted, paste] = useJson(core.pasteText, fixed);
  const [copied, copy] = useCopied(core.copyText);
  const [mode, setMode] = useState<"format" | "minify">("format");
  const title = size === "S" ? "JSON" : "JSON formatter";

  if (pasted === null || typeof pasted === "string") {
    return (
      <div className="kl" data-size={size}>
        <Head icon="braces" title={title} />
        <span className="kd-w-title kl-say">{pasted === null ? "Copy some JSON, then press Paste" : pasted === "none" ? "No text on the clipboard" : "Too much text to check"}</span>
        <span className="kl-foot kl-actions">
          <TextButton primary icon="clipboard" onClick={paste}>
            Paste
          </TextButton>
        </span>
      </div>
    );
  }

  const { text, json } = pasted;
  const facts = json.ok ? `${countText(json)}, ${sizeText(text)}` : whereText(json);

  if (size === "S") {
    return (
      <button type="button" className="kl kl-plain" data-size="S" aria-label={`JSON, ${json.ok ? "valid" : "not valid"}. ${facts}. Paste again`} onClick={paste}>
        <Head icon="braces" title={title} />
        <span className="kl-keep">
          <Chip icon={json.ok ? "check" : "close"} state={json.ok ? "ok" : "low"}>
            {json.ok ? "Valid" : "Not valid"}
          </Chip>
        </span>
        <span className="kl-foot kl-stack kl-most">
          <span className="kd-w-title kl-two">{facts}</span>
          <span className="kd-w-caption">From clipboard</span>
        </span>
      </button>
    );
  }

  const again = <GlyphButton icon="clipboard" label="Paste again" onClick={paste} />;

  if (size === "M") {
    const { lines, more } = json.ok ? preview(json, 4) : { lines: [], more: null };
    return (
      <div className="kl" data-size="M">
        <Head icon="braces" title={title}>
          <span className="kl-actions kl-head-more">
            <Chip state={json.ok ? "ok" : "low"}>{json.ok ? "Valid" : "Not valid"}</Chip>
            {again}
          </span>
        </Head>
        <span className="kl-well kl-code kl-code-m">
          {json.ok ? lines.map((line, at) => <Line key={at} text={line} />) : <Mistake text={text} json={json} />}
          {more === null ? null : <span className="kl-code-line">{more}</span>}
        </span>
      </div>
    );
  }

  const output = json.ok ? (mode === "format" ? json.pretty : json.mini) : "";
  const lines = output.split("\n", DRAWN + 1);
  return (
    <div className="kl kl-code-l" data-size="L">
      <Head icon="braces" title={title}>
        <Tabs
          label="Written"
          tabs={[
            { key: "format", name: "Format" },
            { key: "minify", name: "Minify" },
          ]}
          picked={mode}
          onPick={setMode}
        />
      </Head>
      <span className="kl-well kl-code kl-scroll" data-wrap={mode === "minify" || !json.ok ? "" : undefined} tabIndex={0} role="group" aria-label="The JSON">
        {json.ok ? lines.slice(0, DRAWN).map((line, at) => <Line key={at} text={line} />) : <Mistake text={text} json={json} />}
        {lines.length > DRAWN || output.length > WIDE * DRAWN ? <span className="kd-w-label">Too long to show it all. Copy has the rest</span> : null}
      </span>
      <span className="kl-between">
        <span className="kd-w-label kl-cut">{json.ok ? `${facts}, from clipboard` : "Not valid, from clipboard"}</span>
        <span className="kl-actions">
          {again}
          <TextButton
            primary
            icon={copied ? "check" : "copy"}
            disabled={!json.ok}
            onClick={() => {
              copy(output);
            }}
          >
            {copied ? "Copied" : "Copy"}
          </TextButton>
        </span>
      </span>
    </div>
  );
}
