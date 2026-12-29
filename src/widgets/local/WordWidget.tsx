import type { WidgetSize } from "../../ipc/bindings";
import type { Word } from "./daily";
import { loadWords, placeFor, useList } from "./daily";
import { Chip, GlyphButton, Head, Well } from "./parts";
import { useSpeech } from "./speech";
import { useTick } from "./ticker";

interface WordWidgetProps {
  size: WidgetSize;
  /** For tests and the design shots. */
  words?: readonly Word[];
  now?: number;
}

/** How long a word is drawn: an m and a w take the room of two letters. */
const lettersOf = (word: string) => word.length + (word.match(/[mw]/g)?.length ?? 0);

/** Word of the day (Figma 332:36242): one a day from the app's own list, new at 06:00. */
export function WordWidget({ size, words: fixed, now: fixedNow }: WordWidgetProps) {
  const words = useList(loadWords, fixed);
  const now = useTick("minute", fixedNow);
  const speech = useSpeech();
  const word = words?.[placeFor(now, words.length)];

  if (size === "S") {
    return (
      <div className="kl kl-gap-8" data-size="S">
        <Head icon="book-open" title="Word of the day" />
        <span className={word && lettersOf(word.word) > 9 ? "kd-w-display-s" : "kd-w-display-m"}>{word?.word}</span>
        <span className="kd-w-caption kl-foot">{word?.meaning}</span>
      </div>
    );
  }

  const head = (
    <Head icon="book-open" title="Word of the day">
      {word ? <Chip plain>{word.part}</Chip> : null}
    </Head>
  );
  if (size === "M") {
    // The two share a line, so a long pair takes the smaller size.
    const long = word !== undefined && word.word.length + word.said.length > 23;
    return (
      <div className="kl kl-gap-8" data-size="M">
        {head}
        <span className="kl-time kl-gap-8">
          <span className={long ? "kd-w-display-m" : "kd-w-display-l"}>{word?.word}</span>
          <span className="kd-w-label">{word?.said}</span>
        </span>
        <span className="kd-w-body kl-foot">{word?.meaning}</span>
      </div>
    );
  }

  return (
    <div className="kl" data-size="L">
      {head}
      {word ? (
        <span className="kl-body">
          <span className="kl-stack kl-gap-8">
            <span className="kd-w-display-l">{word.word}</span>
            <span className="kd-w-label">{word.said}</span>
          </span>
          <span className="kd-w-body">{word.meaning}</span>
          <Well className="kl-sentence">
            <span className="kd-w-caption">In a sentence</span>
            <span className="kd-w-label kl-ink kl-say">{word.sentence}</span>
          </Well>
        </span>
      ) : (
        <span className="kl-body" />
      )}
      <span className="kl-between">
        <span className="kd-w-caption" role="status">
          {speech?.missing ? "No English voice on this PC. Windows Settings can add one." : word?.origin}
        </span>
        {speech ? (
          <GlyphButton
            icon="volume-high"
            label="Hear the word"
            disabled={!word}
            onClick={() => {
              if (word) speech.say(word.word);
            }}
          />
        ) : null}
      </span>
    </div>
  );
}
