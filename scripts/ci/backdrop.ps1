# A plain colour over the work area, for screenshots of the dock's glass
# over a bright or a dark window; with -SplitX, $Color left of that screen
# x and $Right from it on. Runs in its own process so its window keeps
# painting while the tests drive the dock. Not shown in the dock (no
# taskbar button); stopped by the caller. With -ClickLog, each press on it
# adds a line "x,y" (the pointer, in physical screen pixels) to that file.
# With -EventLog, everything the mouse does on it adds a line, in order:
# "down L 1 x,y" (the button L, R or M, then 1, or 2 for the second press
# of a double-click), "up L x,y", "double L x,y" (a double-click, once),
# and "drag L x,y" (a move with that button held). It then also holds a
# text box that has the keyboard: "focus x,y" when the box gets it, "blur
# x,y" when it loses it, "inactive x,y" when the window stops being the
# one in front.
#
# With -EventLog it also keeps a second file beside it, "<EventLog>.windows":
# what Windows itself reports of windows on the desktop (made, destroyed,
# shown, hidden, moved, reordered, cloaked; the mouse taken and given back;
# the window in front changed), each with Windows' own time for it in ms,
# the window's class, and the process it belongs to. No window's title is
# read. The mouse's lines are in it too, with Windows' time for each. It is
# for reading what changed on the desktop while a button was held; nothing
# is judged by it.
param(
    [Parameter(Mandatory)] [string]$Color,
    [int]$SplitX = -1,
    [string]$Right = '',
    [string]$ClickLog = '',
    [string]$EventLog = ''
)
# Physical pixels at every display scale (per-monitor aware, v2), for the
# logged points and for the window's own place. A process that does not
# follow the scale is given a smaller screen to live on when the scale
# goes up: at 125% a 1024 x 768 screen is 819 x 614 to it. Its window can
# then be at most that plus 20, so putting it back to 1024 x 768 gave
# 839 x 634 of its own pixels, which are 1049 x 793 real ones: over the
# dock and past the screen (group 8's glitch watcher, job 159357311811).
# The thread is set as well, in case the process was already set otherwise.
Add-Type -Namespace KaleoCi -Name Dpi -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(System.IntPtr value);
[DllImport("user32.dll")] public static extern System.IntPtr SetThreadDpiAwarenessContext(System.IntPtr value);
'@
[void][KaleoCi.Dpi]::SetProcessDpiAwarenessContext([IntPtr]::new(-4))
[void][KaleoCi.Dpi]::SetThreadDpiAwarenessContext([IntPtr]::new(-4))
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
Add-Type -Path (Join-Path $PSScriptRoot 'Still.cs')
if ($EventLog) {
    Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;

namespace KaleoBackdrop {
    // What Windows reports of windows on the desktop, as it happens: kept
    // in memory and written out by Flush, which the form's timer calls.
    // The listener runs on the form's own thread (an out-of-context
    // WinEvent hook needs its message loop), so a line may be noted late;
    // its "tick" is Windows' own time for the event, in ms, the same
    // clock a mouse message's time is on.
    public static class Watch {
        delegate void WinEventProc(IntPtr hook, uint kind, IntPtr hwnd, int idObject, int idChild, uint thread, uint time);

        [DllImport("user32.dll")] static extern IntPtr SetWinEventHook(uint min, uint max, IntPtr module, WinEventProc proc, uint process, uint thread, uint flags);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr hwnd, StringBuilder name, int max);
        [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint process);
        [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
        [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr hwnd, uint flags);
        [DllImport("user32.dll")] static extern int GetMessageTime();

        static readonly object Gate = new object();
        static readonly List<string> Lines = new List<string>();
        static readonly Dictionary<IntPtr, string> Known = new Dictionary<IntPtr, string>();
        static readonly Dictionary<uint, string> Names = new Dictionary<uint, string>();
        static readonly List<WinEventProc> Keep = new List<WinEventProc>();
        static string file;

        static string KindOf(uint kind) {
            switch (kind) {
                case 0x0003: return "foreground";
                case 0x0008: return "capture-start";
                case 0x0009: return "capture-end";
                case 0x8000: return "create";
                case 0x8001: return "destroy";
                case 0x8002: return "show";
                case 0x8003: return "hide";
                case 0x8004: return "reorder";
                case 0x8005: return "focus";
                case 0x800A: return "state";
                case 0x800B: return "location";
                case 0x8017: return "cloaked";
                case 0x8018: return "uncloaked";
                default: return null;
            }
        }

        static string ClassOf(IntPtr hwnd) {
            var name = new StringBuilder(128);
            return GetClassName(hwnd, name, name.Capacity) > 0 ? name.ToString() : "";
        }

        // The window's class, its process and its top-level window's
        // class; remembered, since a destroyed window can't be asked.
        static string Describe(IntPtr hwnd) {
            string cls = ClassOf(hwnd);
            if (cls.Length == 0) {
                string was;
                return Known.TryGetValue(hwnd, out was) ? was + " gone=1" : "class=? pid=? process=? top=?";
            }
            uint pid;
            GetWindowThreadProcessId(hwnd, out pid);
            string process;
            if (!Names.TryGetValue(pid, out process)) {
                try { process = Process.GetProcessById((int)pid).ProcessName; } catch { process = "?"; }
                Names[pid] = process;
            }
            IntPtr top = GetAncestor(hwnd, 2);
            string said = "class=" + cls + " pid=" + pid + " process=" + process + " top=" + (top == hwnd ? "self" : ClassOf(top));
            Known[hwnd] = said;
            return said + " visible=" + (IsWindowVisible(hwnd) ? 1 : 0);
        }

        static void Heard(IntPtr hook, uint kind, IntPtr hwnd, int idObject, int idChild, uint thread, uint time) {
            // Nothing here may stop the window that the tests press on.
            try {
                string name = KindOf(kind);
                // The window itself only (not its parts, the caret or the
                // pointer), except where the event has no window of its own.
                if (name == null || (kind >= 0x8000 && idObject != 0)) return;
                string line = "tick=" + time + " noted=" + DateTime.UtcNow.ToString("HH:mm:ss.fffffff") + " " + name + " hwnd=0x" + hwnd.ToInt64().ToString("X") + " " + (hwnd == IntPtr.Zero ? "class=- pid=- process=- top=-" : Describe(hwnd));
                lock (Gate) { Lines.Add(line); }
            } catch { }
        }

        public static void Start(string path) {
            file = path;
            File.WriteAllText(path, "");
            // WINEVENT_OUTOFCONTEXT, and not this process's own windows.
            foreach (var range in new[] { new uint[] { 0x0003, 0x0009 }, new uint[] { 0x8000, 0x800B }, new uint[] { 0x8017, 0x8018 } }) {
                WinEventProc proc = Heard;
                Keep.Add(proc);
                SetWinEventHook(range[0], range[1], IntPtr.Zero, proc, 0, 0, 0);
            }
        }

        // One of the mouse's lines, with Windows' time for the message
        // being handled now.
        public static void Mouse(string what) {
            try {
                string line = "tick=" + unchecked((uint)GetMessageTime()) + " noted=" + DateTime.UtcNow.ToString("HH:mm:ss.fffffff") + " mouse " + what;
                lock (Gate) { Lines.Add(line); }
            } catch { }
        }

        public static void Flush() {
            string[] now;
            lock (Gate) {
                if (Lines.Count == 0) return;
                now = Lines.ToArray();
                Lines.Clear();
            }
            try { File.AppendAllLines(file, now); } catch { }
        }
    }
}
'@
}
$form = New-Object Windows.Forms.Form
$form.Text = 'Kaleo CI backdrop'
$form.FormBorderStyle = 'None'
$form.ShowInTaskbar = $false
$form.StartPosition = 'Manual'
$form.Bounds = [Windows.Forms.Screen]::PrimaryScreen.WorkingArea
# A live scale change must not move it. Windows Forms follows the change
# and makes the form larger: at 125% it became 0,0-1049,793 on a 1024 x 768
# screen, over the dock and past the screen's edges. Windows takes a
# borderless window that covers the screen for a full-screen app, so the
# dock stepped aside for it, as it does for a game, and the right-click
# meant for a dock tile landed here: no menu (KD-136, CI run 51506665877).
# The screen has as many pixels as before, so the place it had is still
# the work area.
$form.Add_DpiChanged({ param($source, $change) $change.Cancel = $true })
# That event only comes to a process that follows each monitor's scale,
# which this one now is (above). Twice it was not, and the form still grew
# to 0,0-1049,793: in group 7's run (51529172648) with the event alone,
# and in group 8's (job 159357311811) with the hold below, which then put
# back a size the smaller screen could not take. The form does not scale
# itself with the font either, and whatever still moves or resizes it is
# undone at once, in real pixels.
$form.AutoScaleMode = 'None'
$place = $form.Bounds
$hold = {
    if (-not $form.Bounds.Equals($place)) { $form.Bounds = $place }
}.GetNewClosure()
$form.Add_SizeChanged($hold)
$form.Add_LocationChanged($hold)
# Undoing a move leaves it on screen for a frame, so once shown it refuses
# any (Still.cs). The hold above stays for what comes some other way.
$form.Add_Shown({ [KaleoCi.Still]::Hold($form.Handle) }.GetNewClosure())
$form.BackColor = [Drawing.ColorTranslator]::FromHtml($Color)
if ($SplitX -ge 0 -and $Right) {
    $brush = New-Object Drawing.SolidBrush ([Drawing.ColorTranslator]::FromHtml($Right))
    $from = $SplitX - $form.Bounds.Left
    $area = $form.Bounds
    $form.Add_Paint({ param($control, $e) $e.Graphics.FillRectangle($brush, $from, 0, $area.Width, $area.Height) }.GetNewClosure())
}
if ($ClickLog) {
    $form.Add_MouseDown({
            $at = [Windows.Forms.Control]::MousePosition
            Add-Content -Path $ClickLog -Value "$($at.X),$($at.Y)"
        }.GetNewClosure())
}
if ($EventLog) {
    $button = { param($Pressed) switch ("$Pressed") { 'Left' { 'L' } 'Right' { 'R' } 'Middle' { 'M' } default { 'X' } } }
    $note = {
        param([string]$What)
        $at = [Windows.Forms.Control]::MousePosition
        # Windows' time for this message first, before the slower write.
        if ($What -notmatch '^(focus|blur|inactive)') { [KaleoBackdrop.Watch]::Mouse("$What $($at.X),$($at.Y)") }
        Add-Content -Path $EventLog -Value "$What $($at.X),$($at.Y)"
    }.GetNewClosure()
    # What Windows reports of windows, beside the mouse's own log.
    [KaleoBackdrop.Watch]::Start("$EventLog.windows")
    $flush = New-Object Windows.Forms.Timer
    $flush.Interval = 200
    $flush.Add_Tick({ [KaleoBackdrop.Watch]::Flush() })
    $flush.Start()
    $form.Add_MouseDown({ param($control, $e) & $note "down $(& $button $e.Button) $($e.Clicks)" }.GetNewClosure())
    $form.Add_MouseUp({ param($control, $e) & $note "up $(& $button $e.Button)" }.GetNewClosure())
    $form.Add_MouseDoubleClick({ param($control, $e) & $note "double $(& $button $e.Button)" }.GetNewClosure())
    $form.Add_MouseMove({ param($control, $e) if ("$($e.Button)" -ne 'None') { & $note "drag $(& $button $e.Button)" } }.GetNewClosure())
    # A text box with the keyboard, at the bottom left, away from anything
    # the tests press: nothing they do may take the keyboard from it.
    $box = New-Object Windows.Forms.TextBox
    $box.Width = 240
    $box.Left = 40
    $box.Top = $form.Bounds.Height - 120
    $box.Text = 'Typing here'
    $form.Controls.Add($box)
    $form.ActiveControl = $box
    $box.Add_GotFocus({ & $note 'focus' }.GetNewClosure())
    $box.Add_LostFocus({ & $note 'blur' }.GetNewClosure())
    $form.Add_Deactivate({ & $note 'inactive' }.GetNewClosure())
}
[Windows.Forms.Application]::Run($form)
