# KD-298: a file dragged over the dock (from the orchestrator, 25 Dec)

For lane 4. Facts from the runs' logs, what follows from them, and where the
sources are. Check them before you build on them.

## 1. A drop target of our own on these windows is not called

Run 51692858724, job 159804324958, build 3e0763d9:

- `drop target: ... WRY_WEBVIEW taken ours; Chrome_WidgetWin_0 taken ours`,
  so both windows had Kaleo's target when the drag came.
- The file rested on Notepad's icon, over the chain
  Chrome_RenderWidgetHostHWND, Chrome_WidgetWin_1 (both the browser's process,
  no target), Chrome_WidgetWin_0, WRY_WEBVIEW (ours).
- The answer there was None. Kaleo's target answers Copy to files, and no
  "drag hold:" line came. So it was not asked at all.

Another Tauri app found the same on a real Windows 11 PC (build 26200,
WebView2 154.0.4258.48): a target put back on those windows "was never
called" (github.com/Louis-CFM/coucou, pull 60). Its next try, pull 114, let
the page take the drag, and there the page heard it.

## 2. What to try instead: the page takes the drag

- `disable_drag_drop_handler()` on the dock's window, and after that on the
  widgets' window. The web view then has its own target on Chrome_WidgetWin_1.
- The page listens to dragenter, dragover, dragleave and drop on the document
  and cancels every dragover and drop, everywhere: a drop nobody cancels
  opens the file in place of the page. "copy" over the File shelf's tile (and
  the File shelf and Pinned files on the desktop), "none" elsewhere.
- On a drop: `chrome.webview.postMessageWithAdditionalObjects` with the
  dropped files. The core reads each path from `ICoreWebView2File` (`Path`),
  through `ICoreWebView2WebMessageReceivedEventArgs2.AdditionalObjects`.
  webview2-com 0.39.1 has both. The page never gets a path. wry listens to
  the same event for its own calls, so ours has to be told apart.
- Where the file is over the dock the page then knows by itself.
- To find out first: does a folder come with a path; several files at once;
  a file on a network drive.
- Known trouble with drags that begin inside a page: WebView2Feedback 5141
  and 5613. Nothing in our pages may be draggable.

A small probe with these points alone comes before the rest is built.

## 3. The hidden dock's edge was never tested

`Test-HiddenDock([string]$Edge)` has `$edge = Get-EdgePoint $Edge`. PowerShell
takes `$edge` and `$Edge` for one variable, a string here, so the point became
text, `$edge.X` was empty, and the pointer and the file went to 0,0. The logs
show it: "at the @{X=512; Y=767} edge of the hidden dock (0,0)" and "the plain
pointer at ,:". So the desktop under the file, on all four edges, says nothing
about the dock. This branch renames it to `$point`, nothing else.

No window of our own at the edge is needed until a run with the right point
shows that one is.
