/**
 * Following a value the core sends. Listening begins with a message to the
 * core as well: a question sent with it could be answered before anybody
 * listens, and what the core sent in between was lost. The dock's apps
 * kept their letters for a second as Kaleo started, and a pinned one could
 * have kept it (KD-553). The Island kept the wrong tone for good, as the core
 * holds back a look it has told already (KD-571). So whoever follows something
 * asks once it listens.
 */

type Stop = () => void;

/** `then` once all of `listens` are there. Returns the end of it all. */
export function whenListening(listens: Promise<Stop>[], then: () => void): Stop {
  let live = true;
  const stops: Stop[] = [];
  for (const listen of listens) {
    void listen.then((stop) => {
      if (live) stops.push(stop);
      else stop();
    });
  }
  // One that can't be listened to is asked for all the same.
  void Promise.allSettled(listens).then(() => {
    if (live) then();
  });
  return () => {
    live = false;
    for (const stop of stops) stop();
  };
}

/**
 * Shows the newest of what `on` tells and `get` answers. Something heard is
 * newer than any answer still on its way. `early`: asks at once as well, for
 * what the dock's first frame shows.
 */
export function followLatest<T>(
  on: (listener: (value: T) => void) => Promise<Stop>,
  get: () => Promise<T>,
  show: (value: T) => void,
  { early = false }: { early?: boolean } = {},
): Stop {
  let live = true;
  let heard = false;
  let asked = 0;
  let shown = 0;
  const ask = () => {
    asked += 1;
    const mine = asked;
    void get().then((value) => {
      if (!live || heard || mine < shown) return;
      shown = mine;
      show(value);
    });
  };
  const stop = whenListening(
    [
      on((value) => {
        heard = true;
        if (live) show(value);
      }),
    ],
    ask,
  );
  if (early) ask();
  return () => {
    live = false;
    stop();
  };
}
