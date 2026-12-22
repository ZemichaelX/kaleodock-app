/**
 * Two soft notes, made on the spot (no sound file), for a timer or an
 * alarm. The audio device is opened for the sound and let go right after.
 */
export function chime(times = 2): void {
  if (typeof AudioContext === "undefined") return;
  try {
    const audio = new AudioContext();
    const gain = audio.createGain();
    gain.connect(audio.destination);
    gain.gain.value = 0;
    let at = audio.currentTime + 0.05;
    for (let round = 0; round < times; round += 1) {
      for (const pitch of [659.25, 880]) {
        const note = audio.createOscillator();
        note.type = "sine";
        note.frequency.value = pitch;
        note.connect(gain);
        gain.gain.setValueAtTime(0.0001, at);
        gain.gain.exponentialRampToValueAtTime(0.22, at + 0.02);
        gain.gain.exponentialRampToValueAtTime(0.0001, at + 0.42);
        note.start(at);
        note.stop(at + 0.45);
        at += 0.3;
      }
      at += 0.5;
    }
    window.setTimeout(
      () => {
        void audio.close();
      },
      (at - audio.currentTime + 0.5) * 1000,
    );
  } catch {
    // No sound device: the widget still says it is done.
  }
}
