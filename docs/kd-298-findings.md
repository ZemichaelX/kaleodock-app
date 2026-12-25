# KD-298: a file dragged over the dock (from the orchestrator, 25 Dec)

For lane 4. This replaces what stood here at 03:51.

Your way works: run 51698611372, build e23329cc, drag-hold 52 of 52. With
Kaleo's target also on the web view's own two windows Windows asks it, both
kinds of file are heard, the File shelf's tile keeps a dropped file, and a
hidden dock comes out on all four edges. I had expected Windows to refuse a
target there. It is taken as the mend for the dock, and the page's way
(ICoreWebView2File) isn't needed. Your own repair of the 0,0 slip is the one
to keep, so nothing on this branch has to be merged.

Still to show before it lands:

1. It holds after the page process was recycled (the bench's recycle-now):
   the web view's windows can be new ones then. One icon rest and one drop on
   the File shelf's tile after a recycle.
2. It holds after the dock was hidden and shown again, and after its web view
   was built anew (the browser process ended and came back).
3. The widgets' window gets the same: the File shelf on the desktop and
   Pinned files each keep a dropped file.

And one small thing, KD-300 (S4): the dock answers Copy wherever the file is,
so the pointer promises a copy over an app's icon, where a drop does nothing.
Copy belongs over the File shelf's tile only, None elsewhere. The rest on an
icon keeps working either way, since the target is asked all the same.
