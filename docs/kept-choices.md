# The Island's and Smart moments' files: missing, held and damaged

`island.json` (the Island's choices) and `moments.json` (Smart moments' switches) are read once, as the app starts. A file that can't be read is not an empty one: taken for empty, the next save writes the defaults over it, and a switch the user turned off comes back on (KD-101).

So the read has five answers (`crates/core/src/kept.rs`, tested):

| The file | This run | A save |
|---|---|---|
| Missing | The defaults | Writes the file |
| Read | The user's choices | Writes the file |
| Held by another program for longer than the app waits (3 s, `crates/core/src/patient.rs`) | The defaults | Writes nothing this run, not even once the file is free: what the run knows isn't what the user has |
| Damaged (it is there and is not choices) | The defaults | First keeps the file aside as a copy, `island.damaged-<time>.json` beside it, then writes a new one. If the copy can't be made, nothing is written |
| Partly understood (it is choices, with a value this build does not know) | The user's choices; that one value is its default | As a damaged one: a copy first, then the new file without that value |

- **One value that is not understood costs only itself (KD-130).** `moments.json` is read value by value: a word where a switch is, a time that is no time of day, or a name from a newer build takes its default or is left out, and every other switch is the user's. Before, one such value made the whole file count as damaged, and every switch went back to its default.
- **A save reaches the disk.** The file is written beside the old one, flushed, and swapped in (`taskbar_guard::atomic::write`, the write the settings use), for the Island, Smart moments and the File shelf. A crash or a power cut leaves the old file or the new one.

- Only a JSON object is choices. A choice the file lacks is its default, so a file from an older build reads whole.
- A held file is said to the user once, with the other files that couldn't be read (the shared toast, `src-tauri/src/not_read.rs`): "Can't read some switches right now. Quit and start it again. Changes to Smart moments or the Island aren't kept until then."
- A change made in a run that leaves the file alone holds until the dock quits.
- The File shelf's `shelf.json` follows the same rule through the same code (docs/file-shelf.md, section 6). It reads off the UI thread, so what is parked while it waits is joined to the file once it is read.
- Logs say which answer it was (`found=Held`), never what is in the file.

Lane 2 is making one reader for all the small files. When it is on `next`, these two can move to it; the rule is the same.
