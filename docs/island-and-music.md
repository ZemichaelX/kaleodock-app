# The Island over windows (KD-419) and the song that lags (KD-420)

The owner's decisions and findings, 26 December 2026. Both before launch, after
the build that is being tested now, and not on its branch. KD-420 is the more
urgent one.

## KD-419: the Island steps aside for windows

Today it lies on top of every window for as long as anything plays, takes the
clicks where it is (title bars, browser tabs), and can't be turned off.

### One setting: Settings, Dock, "Island"
Automatic (the default, also for a settings file without it), Always (as
today), Off (never shown; a finished timer still has its toast).

### Automatic
- **Nothing under it:** as today. "Under it" means a visible window of another
  app meets the compact Island's rectangle plus 8 px on its own screen. Not
  counted: minimised, cloaked, click-through, fully transparent, Kaleo's own.
- **A window under it:** it stays away, and comes only
  - for 4 s when a song starts, changes or goes on after a pause (several skips
    in a row: it stays, changes its text, and the 4 s begin again)
  - for 4 s when a timer starts, then from 10 s before its end until it is over,
    with the finished state as today
  - for 4 s five minutes before an event, and for 10 s when it starts
  - for charging, a launched app and Do Not Disturb: their few seconds as today,
    Do Not Disturb 4 s.
- **Brought back by hand:** the pointer rests 250 ms at the top edge of the
  screen (2 px high, 200 px wide, in the middle). It stays while the pointer is
  on it and goes 300 ms after it has left, like the dock. With the dock at the
  top it comes with the dock instead, and has no edge of its own.
- F6 brings it as well, and it goes when the keyboard leaves it.
- The window goes away: the Island is back at once if something is live.
- A window being dragged or resized: it decides when the move has ended, never
  in between.
- Full screen: as today, nothing comes.

### How it moves
Up out of the way by its own height plus fading, 200 ms, by the springs it has;
reduced motion: fade only. While it is away its sensor is gone too: every click
there reaches the window below. No polling: the window events the dock's "in the
way" already hears.

### It is right when, on Windows, filmed
- a maximised window in front, a song starts: there within 200 ms, away after
  4 s, and a click in the middle of the title bar then reaches that window
- ten songs skipped in 5 s: it never blinks
- the pointer crosses the top edge without resting: nothing comes
- a window moved under it and away again ten times: no flicker, right each time
- all three settings, both looks, dock on each edge, two screens, 125 %, reduced
  motion, restart keeps the setting

## KD-420: the Island shows a song that isn't playing (S2)

### What the owner saw (12:55 to 13:00, build a6c0bf9f, Spotify from the Store)
He pressed Next twice on the Island. The music changed at once, he heard it.
The Island went on showing an older song, then changed twice by itself, and then
stood on a song that wasn't the one playing. The cover on it was Spotify's own
grey and white logo, not the song's cover.

### What is known
- His log: the pointer was on the Island 09:55:04 to 09:55:24 UTC. Its width
  changed at 09:55:51 and 09:55:54, then no more until 10:00:38, one song later.
  No line "gave no answer", no "asked Windows again". The log can't say more:
  "now playing: changed" is a debug line and isn't written.
- The code, sure: `Reader::art` keeps the first picture it gets for a track.
  Spotify gives its logo first and the cover later, so the logo stays for the
  whole song.
- The code, sure: a song is read once per word from Windows, 40 ms after it.
  If that read still gives the old song, or the word never comes, nothing puts
  it right until the next word.
- Outside: other apps on the same Windows interface report the same with
  Spotify, an old song stays until the app is restarted while Windows itself has
  the right one. So a session or a manager that has gone stale must be expected.
- Not known: which of these it was. So the mend must hold for all of them, and
  the log must tell next time.

### Wanted
1. **Read until it is settled.** After each word from Windows about the song
   read again after 0.3, 1 and 3 s, and stop as soon as two reads in a row agree
   and the cover is there. A new word starts it anew.
2. **After our own Next or Previous** read after 0.3, 1, 2 and 4 s until the song
   has changed. The Island and the tiles show at once that the press was taken.
3. **The cover** is read again at each word about the song and replaced when its
   bytes differ. While it isn't there yet the app's own icon stands there.
   Spotify's logo as a cover counts as "not there yet".
4. **Signs that what we hold is stale:** Next was pressed and the song is the
   same after 4 s; the position went back to the start or past the song's length
   with the same song; the song should have ended 3 s ago by its own length.
   Then fetch the manager from Windows anew, take the session from it, and set
   the watches again. At most once in 20 s.
5. **A second witness.** While Spotify plays, its window is called "Artist -
   Title". The dock already hears when a window's title changes. If that differs
   from the session for more than 1 s, do step 4; if it still differs, show what
   the window says, without a cover, until both agree. A window title that isn't
   of that form counts for nothing.
6. **Which player:** if the one Windows calls current is paused and another one
   plays, show the one that plays. The buttons go to the one that is shown.
7. **No clock that runs for ever.** Everything here follows a word from Windows,
   a press or a song's end. Nothing runs while nothing plays.
8. **The log**, at info, never with a title or an artist: each word from Windows
   (which kind), each read (how long after the word, same song or another, cover
   yes, no or the logo), each press and how long until the song changed, each
   fresh manager and why, each time the window's title disagreed.

### It is right when, on Windows
A small player of our own in the test build that publishes a song to Windows,
and each of these: the song given late after the word (0.1, 0.5 and 2 s); the
word missing altogether; logo first, cover 1 s later; ten skips in 5 s; the
session replaced by a new one of the same app; a second player that plays while
the first is paused; the player closed and opened. Each time the Island, the
dock's tile and the desktop widget show the song that plays within 1 s of the
moment the player has published it, and never go back to an older one. For the
late and the missing word: within 5 s. The check must be red on a6c0bf9f.
Then on the owner's PC with Spotify: twenty songs by Next, five of them by the
Island, five by Spotify's window, five by the keyboard, five by themselves.
