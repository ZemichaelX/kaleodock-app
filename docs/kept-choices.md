# The Island's and Smart moments' files: missing, held and damaged

`island.json` (the Island's choices) and `moments.json` (Smart moments' switches) are read once, as the app starts. A file that can't be read is not an empty one: taken for empty, the next save writes the defaults over it, and a switch the user turned off comes back on (KD-101).

So the read has four answers (`crates/core/src/kept.rs`, tested):

| The file | This run | A save |
|---|---|---|
| Missing | The defaults | Writes the file |
| Read | The user's choices | Writes the file |
| Held by another program for longer than the app waits (3 s, `crates/core/src/patient.rs`) | The defaults | Writes nothing this run, not even once the file is free: what the run knows isn't what the user has |
| Damaged (it is there and is not choices) | The defaults | First keeps the file aside as a copy, `island.damaged-<time>.json` beside it, then writes a new one. If the copy can't be made, nothing is written |

- Only a JSON object is choices. A choice the file lacks is its default, so a file from an older build reads whole.
- A held file is said to the user once, with the other files that couldn't be read (the shared toast, `src-tauri/src/not_read.rs`): "Can't read some switches right now. Quit and start it again. Changes to Smart moments or the Island aren't kept until then."
- A change made in a run that leaves the file alone holds until the dock quits.
- The File shelf's `shelf.json` has its own rule of the same kind (docs/file-shelf.md): it waits, sets a file it can't read aside, and never writes over it.
- Logs say which answer it was (`found=Held`), never what is in the file.

Lane 2 is making one reader for all the small files. When it is on `next`, these two can move to it; the rule is the same.
