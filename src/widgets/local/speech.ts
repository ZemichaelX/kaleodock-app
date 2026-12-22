// Says a word through Windows' own voices.
import { useEffect, useState } from "react";

/** An English voice that is on this PC: one that works over the internet is never asked. */
function voiceHere(): SpeechSynthesisVoice | undefined {
  const here = window.speechSynthesis.getVoices().filter((voice) => voice.localService && /^en\b/i.test(voice.lang));
  return here.find((voice) => voice.default) ?? here[0];
}

/** `say` speaks a word; `missing` is true once it couldn't, for want of a voice. Null where nothing can speak. */
export function useSpeech(): { missing: boolean; say: (text: string) => void } | null {
  const [missing, setMissing] = useState(false);
  const can = "speechSynthesis" in window;
  useEffect(() => {
    if (!can) return undefined;
    // The first call only starts the list; it is there by the time of a press.
    window.speechSynthesis.getVoices();
    return () => {
      window.speechSynthesis.cancel();
    };
  }, [can]);
  if (!can) return null;
  return {
    missing,
    say: (text) => {
      const voice = voiceHere();
      setMissing(!voice);
      if (!voice) return;
      const words = new SpeechSynthesisUtterance(text);
      words.voice = voice;
      words.lang = voice.lang;
      words.rate = 0.85;
      window.speechSynthesis.cancel();
      window.speechSynthesis.speak(words);
    },
  };
}
