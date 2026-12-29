# "Steps aside in games: a fullscreen game gets the whole screen"
# (docs/site-claims.md, row 67), on real Windows.
#
# A window takes the whole screen, the way a game, a video or a slide show
# does, and while it is there:
# - the dock is under it: at a dock tile, and at the screen's edge under
#   that tile, Windows finds the full-screen window, and a click there
#   opens nothing;
# - no taskbar shows;
# - none of Kaleo's toasts comes over it, and no Island moment;
# - Kaleo never takes the keyboard;
# and within a second after it has gone, closed or killed, the dock is on
# top again (and the Island, if it has something to show).
#
# The windows: a borderless one as large as the screen (a "borderless"
# game), on each dock edge, with a second one that comes and goes ten
# times over it; one in real exclusive full screen (Direct3D 9), where
# this PC can make one; a video in full screen in a browser window; and a
# topmost one, as a slide show is. Over each kind a toast and an Island
# moment fall due (KD-211: they came over all of them).
#
# For each window the check also notes what Windows' own
# SHQueryUserNotificationState says, which the app must not depend on
# (KD-211: on CI's Windows it never said "full screen", not even for
# exclusive Direct3D), and any other window of Kaleo's that stands above
# the full-screen one. A kind this PC can't make is NOT JUDGED, and the
# verdict says how many were.
#
# And one window that is not full screen though it reaches every edge: a
# maximised one with a resize frame and no title bar, with the dock hidden
# automatically. The dock takes no notice of it and comes in at the edge.
#
# Win+D over each kind (KD-463): Windows lifts the desktop over the window
# and leaves it where it is. The user stands on the desktop then, so the
# dock is there within a second, with the Island and a toast that is due;
# with the second Win+D it is under the window again, 100 ms after the
# window is seen at the latest. Twice in a row. Where Windows left the
# window over the desktop, the dock has to stay under it; where it
# minimised the window, the case proves nothing about this and says so.
#
# -Expect caught runs the test build with the fault put back
# (fullscreen-ignored: the dock takes no notice of a full-screen app) and
# passes only if the check goes red.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [string]$BenchDir,
    [Parameter(Mandatory)] [string]$OutDir,
    [ValidateSet('clean', 'caught')] [string]$Expect = 'clean',
    # Only Win+D over each kind (KD-463), by the installed app: needs no
    # -BenchDir.
    [switch]$ShownDesktop
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
namespace KaleoCi {
public static class Full {
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr hwnd);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr hwnd, StringBuilder text, int max);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr hwnd, StringBuilder name, int max);
    delegate bool EnumProc(IntPtr hwnd, IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc proc, IntPtr data);
    [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr hwnd, uint message, IntPtr wparam, IntPtr lparam);
    [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr hwnd);
    [DllImport("user32.dll")] static extern int GetWindowLongW(IntPtr hwnd, int index);
    // GWL_STYLE.
    public static uint StyleOf(IntPtr hwnd) { return unchecked((uint)GetWindowLongW(hwnd, -16)); }
    public static uint StyleOf(IntPtr hwnd, int index) { return unchecked((uint)GetWindowLongW(hwnd, index)); }
    [DllImport("shell32.dll")] static extern int SHQueryUserNotificationState(out int state);
    [DllImport("user32.dll")] static extern IntPtr GetTopWindow(IntPtr hwnd);
    [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr hwnd, uint how);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hwnd, out Box box);
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr hwnd, int attr, out int value, int size);
    [StructLayout(LayoutKind.Sequential)] struct Box { public int Left, Top, Right, Bottom; }
    // What Windows itself says about showing notifications now, as a word.
    public static string ShellState() {
        int state;
        int hr = SHQueryUserNotificationState(out state);
        if (hr != 0) return "no answer (0x" + hr.ToString("x8") + ")";
        string[] names = { "?", "not present", "busy", "Direct3D full screen", "presentation", "accepts notifications", "quiet time", "app" };
        return (state > 0 && state < names.Length ? names[state] : "?") + " (" + state + ")";
    }
    // The shown windows of process `pid` that stand above the first of
    // `full` in Windows' order, on the screen and larger than a few
    // pixels: what of Kaleo's is over a full-screen window.
    public static string[] Above(IntPtr[] full, uint pid) {
        var found = new System.Collections.Generic.List<string>();
        // GW_HWNDNEXT: the next window down.
        for (IntPtr hwnd = GetTopWindow(IntPtr.Zero); hwnd != IntPtr.Zero; hwnd = GetWindow(hwnd, 2)) {
            if (Array.IndexOf(full, hwnd) >= 0) break;
            if (!IsWindowVisible(hwnd) || PidOf(hwnd) != pid) continue;
            int cloaked;
            // DWMWA_CLOAKED: there, but not drawn.
            if (DwmGetWindowAttribute(hwnd, 14, out cloaked, 4) == 0 && cloaked != 0) continue;
            Box box;
            if (!GetWindowRect(hwnd, out box)) continue;
            int w = box.Right - box.Left, h = box.Bottom - box.Top;
            if (w < 8 || h < 8) continue;
            found.Add("'" + TitleOf(hwnd) + "' (" + ClassOf(hwnd) + ") " + w + "x" + h + " at " + box.Left + "," + box.Top);
        }
        return found.ToArray();
    }
    // Every shown top-level window that reaches the screen, from the top
    // one down: its handle, process, class, title, place and whether it
    // is topmost or cloaked. For reading what still stands over the
    // screen when something of Kaleo's has not come back.
    public static string[] Over(int width, int height) {
        var found = new System.Collections.Generic.List<string>();
        var names = new System.Collections.Generic.Dictionary<uint, string>();
        for (IntPtr hwnd = GetTopWindow(IntPtr.Zero); hwnd != IntPtr.Zero; hwnd = GetWindow(hwnd, 2)) {
            if (!IsWindowVisible(hwnd)) continue;
            Box box;
            if (!GetWindowRect(hwnd, out box)) continue;
            if (box.Right <= 0 || box.Bottom <= 0 || box.Left >= width || box.Top >= height) continue;
            uint pid = PidOf(hwnd);
            string name;
            if (!names.TryGetValue(pid, out name)) {
                try { name = System.Diagnostics.Process.GetProcessById((int)pid).ProcessName; } catch { name = "?"; }
                names[pid] = name;
            }
            int cloaked;
            bool hidden = DwmGetWindowAttribute(hwnd, 14, out cloaked, 4) == 0 && cloaked != 0;
            // GWL_EXSTYLE, WS_EX_TOPMOST.
            bool topmost = (StyleOf(hwnd, -20) & 0x8) != 0;
            bool fills = box.Left <= 0 && box.Top <= 0 && box.Right >= width && box.Bottom >= height;
            found.Add("0x" + hwnd.ToInt64().ToString("x") + " pid " + pid + " " + name + " '" + ClassOf(hwnd) + "' '" + TitleOf(hwnd) + "' " + box.Left + "," + box.Top + "-" + box.Right + "," + box.Bottom
                + " style 0x" + StyleOf(hwnd, -16).ToString("x8") + " exstyle 0x" + StyleOf(hwnd, -20).ToString("x8") + (topmost ? " topmost" : "") + (hidden ? " cloaked" : "") + (fills ? " FILLS THE SCREEN" : ""));
        }
        return found.ToArray();
    }
    // One window, for a print: NULL, or its handle, process, class,
    // title, place, extended style and whether it is cloaked.
    public static string Describe(IntPtr hwnd) {
        if (hwnd == IntPtr.Zero) return "NULL (no window)";
        uint pid = PidOf(hwnd);
        string name;
        try { name = System.Diagnostics.Process.GetProcessById((int)pid).ProcessName; } catch { name = "?"; }
        Box box;
        string place = GetWindowRect(hwnd, out box) ? box.Left + "," + box.Top + "-" + box.Right + "," + box.Bottom : "no place";
        int cloaked;
        bool hidden = DwmGetWindowAttribute(hwnd, 14, out cloaked, 4) == 0 && cloaked != 0;
        return "0x" + hwnd.ToInt64().ToString("x") + " pid " + pid + " " + name + " '" + ClassOf(hwnd) + "' '" + TitleOf(hwnd) + "' " + place
            + " exstyle 0x" + StyleOf(hwnd, -20).ToString("x8") + (IsWindowVisible(hwnd) ? "" : " not shown") + (hidden ? " cloaked" : "");
    }
    // WM_CLOSE, as the window's own close button sends.
    public static void Close(IntPtr hwnd) { PostMessageW(hwnd, 0x10, IntPtr.Zero, IntPtr.Zero); }
    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr hwnd, IntPtr after, int x, int y, int cx, int cy, uint flags);
    // SWP_NOZORDER | SWP_NOACTIVATE: smaller, in the same place in front.
    public static bool Shrink(IntPtr hwnd) { return SetWindowPos(hwnd, IntPtr.Zero, 120, 80, 900, 600, 0x0004 | 0x0010); }
    // Over the whole screen again, as a game that fills it late does.
    public static bool Grow(IntPtr hwnd, int width, int height) { return SetWindowPos(hwnd, IntPtr.Zero, 0, 0, width, height, 0x0004 | 0x0010); }
    public static uint PidOf(IntPtr hwnd) { uint pid; GetWindowThreadProcessId(hwnd, out pid); return pid; }
    public static string TitleOf(IntPtr hwnd) { var text = new StringBuilder(256); GetWindowTextW(hwnd, text, 256); return text.ToString(); }
    public static string ClassOf(IntPtr hwnd) { var name = new StringBuilder(128); GetClassNameW(hwnd, name, 128); return name.ToString(); }
    // The first shown top-level window whose title starts with `title`,
    // of process `pid` if that is not 0.
    public static IntPtr Find(string title, uint pid) {
        IntPtr found = IntPtr.Zero;
        EnumWindows((hwnd, data) => {
            if (!IsWindowVisible(hwnd)) return true;
            if (pid != 0 && PidOf(hwnd) != pid) return true;
            if (!TitleOf(hwnd).StartsWith(title, StringComparison.Ordinal)) return true;
            found = hwnd;
            return false;
        }, IntPtr.Zero);
        return found;
    }
    // Whether window `a` is over window `b` in Windows' order.
    public static bool IsOver(IntPtr a, IntPtr b) {
        for (IntPtr hwnd = GetTopWindow(IntPtr.Zero); hwnd != IntPtr.Zero; hwnd = GetWindow(hwnd, 2)) {
            if (hwnd == a) return true;
            if (hwnd == b) return false;
        }
        return false;
    }
    [StructLayout(LayoutKind.Sequential)] struct Spot { public int X, Y; }
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Spot at);
    [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr hwnd, uint how);
    [DllImport("winmm.dll")] static extern uint timeBeginPeriod(uint ms);
    [DllImport("winmm.dll")] static extern uint timeEndPeriod(uint ms);
    static IntPtr At(int x, int y) { return GetAncestor(WindowFromPoint(new Spot { X = x, Y = y }), 2); }
    // The way back (KD-463), looked at each ms on a thread of its own, so a
    // picture taken meanwhile doesn't hold it up: when the window was seen
    // again at a free place, and when the dock was last seen over it after
    // that. In ms from Start, -1 for never.
    public static volatile int Seen, DockLast;
    static System.Threading.Thread looking;
    public static void StartBack(IntPtr full, int freeX, int freeY, IntPtr dock, int tileX, int tileY, int ms) {
        Seen = -1; DockLast = -1;
        looking = new System.Threading.Thread(() => {
            timeBeginPeriod(1);
            var clock = System.Diagnostics.Stopwatch.StartNew();
            while (clock.ElapsedMilliseconds < ms) {
                if (Seen < 0 && At(freeX, freeY) == full) Seen = (int)clock.ElapsedMilliseconds;
                if (Seen >= 0 && At(tileX, tileY) == dock) DockLast = (int)clock.ElapsedMilliseconds;
                System.Threading.Thread.Sleep(1);
            }
            timeEndPeriod(1);
        });
        looking.IsBackground = true;
        looking.Start();
    }
    public static void EndBack() { looking.Join(); }
    // How many shown top-level windows have this class (File Explorer's
    // folder windows: a click that opened one was taken by the dock).
    public static int Count(string cls) {
        int count = 0;
        EnumWindows((hwnd, data) => { if (IsWindowVisible(hwnd) && ClassOf(hwnd) == cls) count++; return true; }, IntPtr.Zero);
        return count;
    }
}
}
'@
$Uia = [Windows.Automation.AutomationElement]
$Tree = [Windows.Automation.TreeScope]
New-Item -ItemType Directory -Force $OutDir | Out-Null
$script:failures = [System.Collections.Generic.List[string]]::new()
$script:notes = [System.Collections.Generic.List[string]]::new()
$script:unjudged = [System.Collections.Generic.List[string]]::new()
$script:hideWas = $null
$script:islandDue = $false
$script:caseFrom = 0
$script:pointPrints = 0
$script:shots = 0
$script:stays = 0

function Note([string]$Line) { Write-Host $Line; $script:notes.Add($Line) }
function Fail([string]$Line) {
    Write-Host "  FAIL $Line"
    $script:failures.Add($Line)
    # What the screen looked like, for the first few.
    if ($script:shots -lt 12) {
        $script:shots++
        try {
            $w = [KaleoCi.Native]::GetSystemMetrics(0); $h = [KaleoCi.Native]::GetSystemMetrics(1)
            $bitmap = Get-ScreenBitmap 0 0 $w $h
            $bitmap.Save((Join-Path $OutDir ("fail-{0:d2}.png" -f $script:shots)))
            $bitmap.Dispose()
        } catch { Write-Host "  (no shot: $_)" }
    }
}
function Pass([string]$Line) { Write-Host "  ok   $Line" }
# A case this PC can't stage: said so, counted, and never a pass.
function Skip-Case([string]$Name, [string]$Why) {
    Note "  NOT JUDGED: $Name. $Why"
    $script:unjudged.Add($Name)
}

function Get-DockHwnd { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock') }
function Get-Named([string]$Title) { [KaleoCi.Native]::FindWindowW([NullString]::Value, $Title) }
function Test-Shown([string]$Title) {
    $hwnd = Get-Named $Title
    return $hwnd -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($hwnd)
}
function Send-Cue([string]$Name) {
    $script:cue = $null
    Wait-Until -TimeoutMs 5000 -What "the bench cue $Name" -Condition {
        try { $script:cue = [Threading.EventWaitHandle]::OpenExisting("Local\$Name"); $true } catch { $false }
    } | Out-Null
    try { [void]$script:cue.Set() } finally { $script:cue.Dispose() }
}

# A dock tile: its centre, and the point at the screen's edge under it.
# A dock that has just changed edges, or comes in from hiding, slides: its
# tile is then named at a place it doesn't stay at, even off the screen, and
# everything looked at there afterwards is wrong (KD-310). So the box counts
# once all of it is on the screen and two looks 150 ms apart agree.
function Get-TilePoints([string]$Edge) {
    $any = New-Object Windows.Automation.PropertyCondition($Uia::IsControlElementProperty, $true)
    $w = [KaleoCi.Native]::GetSystemMetrics(0); $h = [KaleoCi.Native]::GetSystemMetrics(1)
    $script:tileBox = $null
    Wait-Until -TimeoutMs 10000 -What 'a dock tile that stands still on the screen' -Condition {
        $tile = @($Uia::FromHandle((Get-DockHwnd)).FindAll($Tree::Descendants, $any)) |
            Where-Object { $_.Current.Name -match '^File Explorer' } | Select-Object -First 1
        if ($null -eq $tile) { return $false }
        $first = $tile.Current.BoundingRectangle
        Start-Sleep -Milliseconds 150
        $script:tileBox = $tile.Current.BoundingRectangle
        "$first" -eq "$($script:tileBox)" -and -not $first.IsEmpty -and
            $first.Left -ge 0 -and $first.Top -ge 0 -and $first.Right -le $w -and $first.Bottom -le $h
    } | Out-Null
    $r = $script:tileBox
    $x = [int]($r.X + $r.Width / 2); $y = [int]($r.Y + $r.Height / 2)
    $atEdge = switch ($Edge) {
        'bottom' { @{ X = $x; Y = $h - 1 } }
        'top' { @{ X = $x; Y = 0 } }
        'left' { @{ X = 0; Y = $y } }
        'right' { @{ X = $w - 1; Y = $y } }
    }
    return [pscustomobject]@{ X = $x; Y = $y; EdgeX = $atEdge.X; EdgeY = $atEdge.Y; Box = "$r"; Edge = $Edge }
}

# A full-screen window of one kind. $null, with the reason noted, where
# this PC can't make it.
function Start-Full([string]$Kind) {
    $pwsh = (Get-Process -Id $PID).Path
    switch ($Kind) {
        { $_ -in 'borderless', 'boxed', 'under', 'topmost', 'frame' } {
            $look = switch ($Kind) { 'topmost' { 'topmost' } 'frame' { 'frame' } 'boxed' { 'boxed' } 'under' { 'under' } default { 'opaque' } }
            $process = Start-Process $pwsh -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-Sta', '-File', "`"$(Join-Path $PSScriptRoot 'over-all.ps1')`"", '-Look', $look
            $script:made = [IntPtr]::Zero
            Wait-Until -TimeoutMs 30000 -What "the $Kind window" -Condition {
                $script:made = [KaleoCi.Full]::Find('Kaleo CI over all', [uint32]$process.Id)
                $script:made -ne [IntPtr]::Zero
            } | Out-Null
            return [pscustomobject]@{ Kind = $Kind; Process = $process; Hwnd = $script:made; Tree = $false }
        }
        'exclusive' {
            $said = Join-Path $OutDir 'exclusive.txt'
            Remove-Item $said -ErrorAction SilentlyContinue
            $process = Start-Process $pwsh -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-File', "`"$(Join-Path $PSScriptRoot 'exclusive.ps1')`"", '-Said', "`"$said`""
            try {
                Wait-Until -TimeoutMs 30000 -What 'the exclusive window, or its refusal' -Condition { (Test-Path $said) -or $process.HasExited } | Out-Null
            } catch { }
            $word = if (Test-Path $said) { (Get-Content $said -Raw).Trim() } else { "cannot: the helper ended with $($process.ExitCode)" }
            if ($word -notmatch '^ready') {
                if (-not $process.HasExited) { Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue }
                Skip-Case 'exclusive full screen' "This PC makes no such window ($word)."
                return $null
            }
            Note "  exclusive full screen: $word"
            $hwnd = [KaleoCi.Full]::Find('Kaleo CI exclusive', [uint32]$process.Id)
            return [pscustomobject]@{ Kind = $Kind; Process = $process; Hwnd = $hwnd; Tree = $false }
        }
        'video' {
            $browser = @("${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe", "$env:ProgramFiles\Microsoft\Edge\Application\msedge.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
            if (-not $browser) { Skip-Case 'a video in full screen' 'No Edge on this PC.'; return $null }
            $browserData = Join-Path $OutDir 'edge-profile'
            $page = 'file:///' + ((Join-Path $PSScriptRoot 'full-screen-video.html') -replace '\\', '/')
            $process = Start-Process $browser -PassThru -ArgumentList "--app=$page", "--user-data-dir=`"$browserData`"", '--no-first-run', '--no-default-browser-check', '--autoplay-policy=no-user-gesture-required', '--window-size=900,600', '--window-position=120,80'
            $script:made = [IntPtr]::Zero
            try {
                Wait-Until -TimeoutMs 40000 -What 'the browser window with the video' -Condition {
                    $script:made = [KaleoCi.Full]::Find('Kaleo CI video', 0)
                    $script:made -ne [IntPtr]::Zero
                } | Out-Null
                Start-Sleep -Milliseconds 1500
                $box = Get-WindowRect $script:made
                Send-Click ([int](($box.Left + $box.Right) / 2)) ([int](($box.Top + $box.Bottom) / 2))
                Wait-Until -TimeoutMs 10000 -What 'the video in full screen' -Condition { [KaleoCi.Full]::TitleOf($script:made) -match 'full screen|refused' } | Out-Null
            } catch {
                Skip-Case 'a video in full screen' "$_"
                & taskkill /PID $process.Id /T /F 2>$null | Out-Null
                return $null
            }
            if ([KaleoCi.Full]::TitleOf($script:made) -match 'refused') {
                Skip-Case 'a video in full screen' "The browser said: $([KaleoCi.Full]::TitleOf($script:made))"
                & taskkill /PID $process.Id /T /F 2>$null | Out-Null
                return $null
            }
            return [pscustomobject]@{ Kind = $Kind; Process = (Get-Process -Id ([KaleoCi.Full]::PidOf($script:made))); Hwnd = $script:made; Tree = $true }
        }
    }
}

# Ends it: asked to close, or killed. Returns once its window is gone, with
# the clock started at that moment.
function Stop-Full($Full, [bool]$Kill) {
    if ($Full.Tree) {
        & taskkill /PID $Full.Process.Id /T /F 2>$null | Out-Null
    } elseif ($Kill -or $Full.Kind -eq 'exclusive') {
        Stop-Process -Id $Full.Process.Id -Force -ErrorAction SilentlyContinue
    } else {
        [KaleoCi.Full]::Close($Full.Hwnd)
    }
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ([KaleoCi.Native]::IsWindowVisible($Full.Hwnd) -and $clock.ElapsedMilliseconds -lt 8000) { Start-Sleep -Milliseconds 5 }
    if ($clock.ElapsedMilliseconds -ge 8000) {
        Stop-Process -Id $Full.Process.Id -Force -ErrorAction SilentlyContinue
        while ([KaleoCi.Native]::IsWindowVisible($Full.Hwnd)) { Start-Sleep -Milliseconds 5 }
    }
    return [Diagnostics.Stopwatch]::StartNew()
}

# What is wrong at this moment while a full-screen window has the screen.
# $Full: the windows that may be in front (one, or two while a second
# comes and goes).
function Get-Wrong($Tile, [IntPtr[]]$Full) {
    $wrong = @()
    foreach ($at in @(@{ X = $Tile.X; Y = $Tile.Y; What = 'at a dock tile' }, @{ X = $Tile.EdgeX; Y = $Tile.EdgeY; What = "at the screen's edge under a dock tile" })) {
        $top = Get-WindowAtPoint $at.X $at.Y
        if ($Full -notcontains $top) {
            $wrong += "$($at.What) Windows finds '$([KaleoCi.Full]::TitleOf($top))' ($([KaleoCi.Full]::ClassOf($top))), not the full-screen window"
        }
    }
    if (Test-TaskbarVisible) { $wrong += "Windows' taskbar shows" }
    if (Test-Shown 'Kaleo Dock toast') { $wrong += 'a toast of Kaleo is on screen' }
    if (Test-Shown 'Kaleo Dock Island') { $wrong += 'the Island is on screen' }
    $front = [KaleoCi.Full]::GetForegroundWindow()
    if ($front -ne [IntPtr]::Zero -and [KaleoCi.Full]::PidOf($front) -eq $script:dockPid) {
        $wrong += "Kaleo took the keyboard ('$([KaleoCi.Full]::TitleOf($front))' is in front)"
    }
    return $wrong
}

# Watches for $Ms and fails once for each thing that went wrong.
function Watch-Full([string]$What, $Tile, [IntPtr[]]$Full, [int]$Ms) {
    $seen = @{}
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $looks = 0
    while ($clock.ElapsedMilliseconds -lt $Ms) {
        foreach ($wrong in (Get-Wrong $Tile $Full)) {
            if (-not $seen.ContainsKey($wrong)) {
                $seen[$wrong] = [int]$clock.ElapsedMilliseconds
                # The first time a point is not the full-screen window's:
                # what the check looked at, and what Windows has there.
                if ($wrong -match 'Windows finds' -and $script:pointPrints -lt 10) { $script:pointPrints++; Note "  $What, after $($clock.ElapsedMilliseconds) ms: $wrong"; Write-Points $Tile; Write-Windows }
            }
        }
        $looks++
        Start-Sleep -Milliseconds 30
    }
    foreach ($wrong in $seen.Keys) { Fail "$What`: $wrong (first after $($seen[$wrong]) ms)" }
    if ($seen.Count -eq 0) { Pass "$What`: nothing of Kaleo or of Windows' taskbar over it, in $looks looks over $Ms ms" }
}

# For a red run: the dock tile the check goes by (its UI Automation box
# as read when the case began and as it reads now, and the two points
# taken from it), and what Windows has at each point: the window
# WindowFromPoint gives and its top-level one.
function Write-Points($Tile) {
    $now = 'not found'
    try {
        $any = New-Object Windows.Automation.PropertyCondition($Uia::IsControlElementProperty, $true)
        $found = @($Uia::FromHandle((Get-DockHwnd)).FindAll($Tree::Descendants, $any)) | Where-Object { $_.Current.Name -match '^File Explorer' } | Select-Object -First 1
        if ($found) { $now = "$($found.Current.BoundingRectangle)" }
    } catch { $now = "could not be read ($($_.Exception.Message))" }
    Note "    the tile's box when the case began: $($Tile.Box); now: $now; the dock's edge then: $($Tile.Edge); the dock's window: $([KaleoCi.Full]::Describe((Get-DockHwnd)))"
    foreach ($at in @(@{ X = $Tile.X; Y = $Tile.Y; What = 'the tile' }, @{ X = $Tile.EdgeX; Y = $Tile.EdgeY; What = "the screen's edge under it" })) {
        $point = New-Object KaleoCi.Native+POINT
        $point.X = $at.X; $point.Y = $at.Y
        $raw = [KaleoCi.Native]::WindowFromPoint($point)
        $root = [KaleoCi.Native]::GetAncestor($raw, 2)
        Note "    at $($at.What) ($($at.X),$($at.Y)) Windows gives: $([KaleoCi.Full]::Describe($raw)); its top-level window: $([KaleoCi.Full]::Describe($root))"
    }
}

# Every shown window that reaches the screen, the top one first.
function Write-Windows {
    $w = [KaleoCi.Native]::GetSystemMetrics(0); $h = [KaleoCi.Native]::GetSystemMetrics(1)
    Note "    the windows over the screen, the top one first:"
    foreach ($window in [KaleoCi.Full]::Over($w, $h)) { Note "      $window" }
}

# For a red run: what still stands over the screen when the dock or the
# Island has not come back, and what the dock logged since the case
# began. A print, not a judgement.
function Write-Stayed($Tile) {
    Note "  Windows' own word on notifications now: $([KaleoCi.Full]::ShellState())"
    if ($Tile) { Write-Points $Tile }
    Write-Windows
    Note "  the dock's log since the case began:"
    (Read-LogSince $script:caseFrom) -split "`n" |
        Where-Object { $_ -match 'island|toast:|quiet|moments|full-screen app|still fills|asked again|own look' -and $_ -notmatch 'own full-screen answer|surface spans|surface at rest|surface on its way' } |
        Select-Object -Last 40 | ForEach-Object { Note "    $("$_".Trim())" }
}

# After the full-screen window has gone: the dock on top again within a
# second, and the Island if it has something to show.
function Assert-Back([string]$What, $Tile, $Clock, [bool]$Island) {
    $dock = Get-DockHwnd
    $dockAt = -1; $islandAt = -1
    while ($Clock.ElapsedMilliseconds -lt 5000 -and ($dockAt -lt 0 -or ($Island -and $islandAt -lt 0))) {
        if ($dockAt -lt 0 -and (Get-WindowAtPoint $Tile.X $Tile.Y) -eq $dock) { $dockAt = [int]$Clock.ElapsedMilliseconds }
        if ($islandAt -lt 0 -and (Test-Shown 'Kaleo Dock Island')) { $islandAt = [int]$Clock.ElapsedMilliseconds }
        Start-Sleep -Milliseconds 10
    }
    if ($dockAt -lt 0) { Fail "$What`: the dock is not back on top 5 s after the window has gone" }
    elseif ($dockAt -gt 1000) { Fail "$What`: the dock was back on top after $dockAt ms, the limit is 1000" }
    else { Pass "$What`: the dock was back on top after $dockAt ms" }
    if ($dockAt -lt 0) { Write-Stayed $Tile }
    if ($Island) {
        if ($islandAt -lt 0) { Fail "$What`: the Island is not back 5 s after the window has gone"; Write-Stayed $Tile }
        elseif ($islandAt -gt 1000) { Fail "$What`: the Island was back after $islandAt ms, the limit is 1000" }
        else { Pass "$What`: the Island was back after $islandAt ms" }
    }
    if (Test-TaskbarVisible) { Fail "$What`: Windows' taskbar shows after the window has gone" }
}

# What else is known about this moment, for whoever reads a red run:
# what Windows itself says, what the dock logged, and any window of
# Kaleo's above the full-screen one. Noted, not judged: the named
# windows are judged in Get-Wrong.
function Note-Moment([int]$From, [IntPtr[]]$Full) {
    Note "  Windows' own word on notifications now: $([KaleoCi.Full]::ShellState())"
    $said = @((Read-LogSince $From) -split "`n" | Where-Object { $_ -match 'full-screen|full screen' } | Select-Object -Last 3)
    if ($said) { foreach ($line in $said) { Note "  the dock's log: $(("$line" -replace '^\S+\s+', '').Trim())" } }
    else { Note "  the dock's log: nothing about a full-screen app" }
    foreach ($above in [KaleoCi.Full]::Above($Full, [uint32]$script:dockPid)) { Note "  above it, of Kaleo's (noted, not judged): $above" }
}

# The dock's own "hide" setting, as Settings writes it. Returns what it
# was. The dock must not be running.
function Set-DockHide([string]$Mode) {
    $file = Join-Path $script:DataDir 'settings.json'
    $settings = Get-Content $file -Raw | ConvertFrom-Json
    $was = if ($settings.dock.PSObject.Properties['hide']) { "$($settings.dock.hide)" } else { 'never' }
    $settings.dock | Add-Member -NotePropertyName hide -NotePropertyValue $Mode -Force
    Set-Content -Path $file -Value ($settings | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM
    return $was
}

# A maximised window with a resize frame and no title bar, as the apps
# that draw their own title bar have (Discord, Spotify), with "Hide the
# dock automatically" on. It reaches every edge of the screen and is an
# ordinary window all the same: the dock doesn't take it for a full-screen
# app, and still comes in at the screen's edge (KD-211, the orchestrator's
# case). Where this PC doesn't make such a window, nothing is judged.
function Test-Frame {
    $what = 'a maximised window with a resize frame and no title bar, the dock hidden automatically'
    $w = [KaleoCi.Native]::GetSystemMetrics(0); $h = [KaleoCi.Native]::GetSystemMetrics(1)
    $dock = Get-DockHwnd
    $tile = Get-TilePoints 'bottom'
    $in = { (Get-WindowAtPoint $tile.X $tile.Y) -eq $dock }
    # With the pointer away the dock goes by itself.
    Send-PointerTo 100 60
    try {
        Wait-Until -TimeoutMs 10000 -What 'the dock hidden by itself' -Condition { -not (& $in) } | Out-Null
    } catch {
        Skip-Case $what "The dock did not hide by itself, so the edge can't be tried: $_"
        return
    }
    $from = Get-LogLength
    $full = Start-Full 'frame'
    try {
        Start-Sleep -Milliseconds 2000
        $style = [KaleoCi.Full]::StyleOf($full.Hwnd)
        $box = Get-WindowRect $full.Hwnd
        $zoomed = [KaleoCi.Full]::IsZoomed($full.Hwnd)
        Note ("  the window: style 0x{0:x8}, maximised {1}, at {2},{3}-{4},{5} on a {6} x {7} screen" -f $style, $zoomed, $box.Left, $box.Top, $box.Right, $box.Bottom, $w, $h)
        # WS_THICKFRAME, not all of WS_CAPTION, and no edge of the screen left free.
        $staged = $zoomed -and ($style -band 0x40000) -ne 0 -and ($style -band 0xC00000) -ne 0xC00000 -and
            $box.Left -le 0 -and $box.Top -le 0 -and $box.Right -ge $w -and $box.Bottom -ge $h
        if (-not $staged) {
            Skip-Case $what 'This PC did not make the window as meant (the line above).'
            return
        }
        Note-Moment $from @($full.Hwnd)
        $said = @((Read-LogSince $from) -split "`n" | Where-Object { $_ -match 'a full-screen app opened or closed' } | Select-Object -Last 1)
        if ($said) { Fail "$what`: the dock took it for a full-screen app ($("$said".Trim()))" }
        else { Pass "$what`: the dock's log has no `"a full-screen app opened or closed`"" }
        if (& $in) { Fail "$what`: the dock is in over the window with the pointer away" }
        # The pointer rests at the screen's edge: the dock comes in over it.
        Send-PointerTo $tile.X ($h - 1)
        $clock = [Diagnostics.Stopwatch]::StartNew()
        while ($clock.ElapsedMilliseconds -lt 3000 -and -not (& $in)) { Start-Sleep -Milliseconds 10 }
        if (& $in) { Pass "$what`: the dock came in at the screen's edge after $($clock.ElapsedMilliseconds) ms" }
        else { Fail "$what`: the dock did not come in at the screen's edge within 3 s" }
    } finally {
        [void](Stop-Full $full $true)
        Send-PointerTo 100 60
    }
    Start-Sleep -Milliseconds 800
}

# Gives the dock up to 3 s to go under a full-screen window that has just
# come, and the Island the same once its timer runs, since it is on screen
# as the window comes. Not judged here: the watch that follows fails for
# whichever is still there.
function Wait-Under($Tile, [IntPtr]$Full) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    try {
        Wait-Until -TimeoutMs 3000 -What 'the dock under the full-screen window' -Condition { (Get-WindowAtPoint $Tile.X $Tile.Y) -eq $Full } | Out-Null
    } catch { }
    if (-not $script:islandDue) { return }
    try {
        Wait-Until -TimeoutMs ([Math]::Max(200, 3000 - [int]$clock.ElapsedMilliseconds)) -What 'the Island hidden under the full-screen window' -Condition { -not (Test-Shown 'Kaleo Dock Island') } | Out-Null
        Note "  the Island was hidden $($clock.ElapsedMilliseconds) ms after the window came"
    } catch {
        Note "  the Island still shows $($clock.ElapsedMilliseconds) ms after the window came"
    }
}

# The Island's moment in this check: the test build starts the Island's
# own timer (the call a Scene with a timer makes), which Windows has no
# part in. It used to be a switch of Do Not Disturb, and on the test
# machine Windows answers those in its own time: 0.1 s, 2.0 s, 14.0 s,
# then a read of 121.6 s (run 51596017160), so this job was red in every
# run for a reason that is not a full-screen window's. Do Not Disturb has
# jobs of its own.
#
# Asked for once, while a full-screen window is there: the Island must
# wait, as it must for any moment. The timer then runs for the rest of
# the check (180 minutes), so from here on the Island has something to
# show: it must be hidden while every later window is there and back
# within a second after each. A second ask leaves a running timer alone.
# True once the dock's log says the ask arrived.
function Send-IslandMoment {
    if ($script:islandDue) { return $true }
    $from = Get-LogLength
    Send-Cue 'KaleoBench.IslandTimer'
    try {
        Wait-Until -TimeoutMs 10000 -What "the Island's timer asked for" -Condition { (Read-LogSince $from) -match 'island: a Scene asks for its timer' } | Out-Null
        $script:islandDue = $true
        Note "  the Island's own timer was asked for: a moment of the Island is due from here on"
    } catch {
        Note "  the test build did not take the cue for the Island's timer within 10 s. The dock's log since:"
        (Read-LogSince $from) -split "`n" | Where-Object { $_ -match 'bench|island' } | Select-Object -Last 8 | ForEach-Object { Note "    $("$_".Trim())" }
    }
    return $script:islandDue
}

# One full-screen window from start to end. -With moments also sends a
# toast and an Island moment while it is there; -With whole clicks at the
# screen's edge too and has a second full-screen window come and go ten
# times. -Under says what else is on the screen, for the lines it prints.
function Test-Full([string]$Kind, [string]$Edge, [bool]$Kill, [ValidateSet('nothing', 'moments', 'whole')] [string]$With, [string]$Under = '') {
    $Whole = $With -eq 'whole'
    $moments = $With -ne 'nothing'
    $what = "$Kind, dock on the $Edge edge$(if ($Kill) { ', killed' } else { ', closed' })$(if ($Under) { ", $Under" })"
    $tile = Get-TilePoints $Edge
    $from = Get-LogLength
    $script:caseFrom = $from
    $full = Start-Full $Kind
    if ($null -eq $full) { return }
    try {
        # Windows tells the dock, which goes under.
        Wait-Under $tile $full.Hwnd
        Watch-Full "$what" $tile @($full.Hwnd) 1500
        Note-Moment $from @($full.Hwnd)
        if ($moments) {
            # A toast of Kaleo's own: it waits.
            Send-Cue 'KaleoBench.Toast'
            Watch-Full "$what, a toast is due" $tile @($full.Hwnd) 2500
        }
        if ($Whole) {
            # A click on a tile's place, and at the screen's edge under it:
            # the full-screen window's, and nothing opens.
            $folders = [KaleoCi.Full]::Count('CabinetWClass')
            Send-Click $tile.X $tile.Y
            Send-Click $tile.EdgeX $tile.EdgeY
            Start-Sleep -Milliseconds 1500
            $opened = [KaleoCi.Full]::Count('CabinetWClass') - $folders
            if ($opened -gt 0) { Fail "$what`: a click on the dock's place opened $opened File Explorer window(s): a dock tile took it" }
            else { Pass "$what`: clicks on a dock tile's place and at the screen's edge opened nothing" }
            Watch-Full "$what, after the clicks" $tile @($full.Hwnd) 500
            # A second full-screen window comes and goes ten times.
            for ($round = 1; $round -le 10; $round++) {
                $second = Start-Full 'borderless'
                Watch-Full "$what, a second window there ($round of 10)" $tile @($full.Hwnd, $second.Hwnd) 300
                [void](Stop-Full $second $true)
                Watch-Full "$what, the second window gone ($round of 10)" $tile @($full.Hwnd, $second.Hwnd) 300
            }
        }
        if ($moments) {
            # An Island moment (its own timer starts): it waits too, and
            # shows once the window has gone.
            if (Send-IslandMoment) { Watch-Full "$what, an Island moment is due" $tile @($full.Hwnd) 2500 }
            else { Fail "$what`: the Island's own timer was not asked for, so no moment of the Island was due and the Island after this window is not judged" }
        }
    } finally {
        $clock = Stop-Full $full $Kill
    }
    # Once its timer runs the Island is due back after every window.
    Assert-Back $what $tile $clock $script:islandDue
    Start-Sleep -Milliseconds 800
}

# KD-333: a clear, click-through window over the whole screen, as a
# recorder's or NVIDIA's overlay keeps for as long as it runs, while
# Windows says "busy". Windows says that of such a window on some PCs
# (the orchestrator's), and the dock took its word alone: the Island
# went, the Scenes' keys were let go and a hidden dock stayed away, on and
# off every few seconds, over nothing but the desktop. The runner's
# Windows says nothing of its own for any window (KD-211), so the test
# build is given the answer (shell=busy).
#
# With only the overlay there the dock stays on top and the Island on
# screen, for ten seconds, and the dock's log has no full-screen app.
#
# KD-346: a borderless window under the same overlay still gets the whole
# screen, and the dock and the Island are back within a second of its
# going, with the overlay and Windows' word unchanged. Windows sends the
# dock no notice for a window under such an overlay (run 51793807572), so
# the dock has to look for itself at each change of the window in front.
# A second one after the first is seen as the first was. Then the dock
# starts again with no overlay and with Windows' word left as the runner
# gives it, the overlay comes up after it, and a borderless window under
# that one gets the screen too.
#
# The dock must not be running. The dock it started last is left running,
# in $script:overlayRun (not returned: a function's stray output would
# come back with it).
function Start-Overlay {
    $pwsh = (Get-Process -Id $PID).Path
    $script:overlay = Start-Process $pwsh -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-Sta', '-File', "`"$(Join-Path $PSScriptRoot 'over-all.ps1')`"", '-Look', 'clear'
    $script:made = [IntPtr]::Zero
    try {
        Wait-Until -TimeoutMs 30000 -What 'the overlay' -Condition {
            $script:made = [KaleoCi.Full]::Find('Kaleo CI over all', [uint32]$script:overlay.Id)
            $script:made -ne [IntPtr]::Zero
        } | Out-Null
    } catch {
        Stop-Overlay
        $script:overlayWhy = "$_"
        $script:overlay = $null
    }
}

function Stop-Overlay {
    if ($script:overlay -and -not $script:overlay.HasExited) { Stop-Process -Id $script:overlay.Id -Force -ErrorAction SilentlyContinue }
}

# What the dock's log says since $From of its guard under an overlay: a
# note, no verdict. The windows decide each case.
function Note-Guard([int]$From) {
    $lines = @((Read-LogSince $From) -split "`n" | Where-Object { $_ -match 'dock: a clear window is over the whole screen|a clear window came over a screen' })
    if ($lines.Count -eq 0) { Note "  the dock's log: nothing about a clear window over the screen" }
    else { $lines | Select-Object -Last 4 | ForEach-Object { Note "  the dock's log: $("$_".Trim())" } }
}

function Test-Overlay([string]$Bench, [string]$Scenario) {
    $what = 'a clear overlay over the whole screen, Windows says busy'
    Start-Overlay
    if ($null -eq $script:overlay) {
        Skip-Case 'a clear overlay while Windows says busy' "The overlay's window did not come up ($script:overlayWhy)."
        Skip-Case 'a full-screen window under a clear overlay' 'No overlay.'
        Skip-Case 'a second full-screen window under a clear overlay' 'No overlay.'
        Skip-Case 'a full-screen window under an overlay that started after the dock' 'No overlay.'
        $script:overlayRun = Start-Dock $Bench $Scenario
        Wait-Until -TimeoutMs 30000 -What 'the dock again' -Condition { (Get-DockHwnd) -ne [IntPtr]::Zero } | Out-Null
        $script:dockPid = [KaleoCi.Full]::PidOf((Get-DockHwnd))
        return
    }
    $script:caseFrom = Get-LogLength
    $guardFrom = $script:caseFrom
    # The dock starts with the overlay there and Windows' word given.
    $script:overlayRun = Start-Dock $Bench "$Scenario,shell=busy"
    Wait-Until -TimeoutMs 30000 -What 'the dock again' -Condition { (Get-DockHwnd) -ne [IntPtr]::Zero } | Out-Null
    $script:dockPid = [KaleoCi.Full]::PidOf((Get-DockHwnd))
    try {
        # Past start-up.
        Start-Sleep -Seconds 3
        $tile = Get-TilePoints 'bottom'
        $dock = Get-DockHwnd
        # A new dock: the Island's timer is asked for again.
        $script:islandDue = $false
        $due = Send-IslandMoment
        if ($due) {
            try { Wait-Until -TimeoutMs 5000 -What 'the Island' -Condition { Test-Shown 'Kaleo Dock Island' } | Out-Null }
            catch { Fail "$what`: the Island does not show within 5 s of its moment"; Write-Stayed $tile; $due = $false }
        } else {
            Skip-Case 'the Island with a clear overlay while Windows says busy' "The test build did not take the cue for the Island's timer."
        }
        $seen = @{}
        $clock = [Diagnostics.Stopwatch]::StartNew()
        $looks = 0
        while ($clock.ElapsedMilliseconds -lt 10000) {
            $wrong = @()
            $top = Get-WindowAtPoint $tile.X $tile.Y
            if ($top -ne $dock) { $wrong += "at a dock tile Windows finds '$([KaleoCi.Full]::TitleOf($top))' ($([KaleoCi.Full]::ClassOf($top))), not the dock" }
            if ($due -and -not (Test-Shown 'Kaleo Dock Island')) { $wrong += 'the Island is not on screen' }
            if (Test-TaskbarVisible) { $wrong += "Windows' taskbar shows" }
            foreach ($one in $wrong) { if (-not $seen.ContainsKey($one)) { $seen[$one] = [int]$clock.ElapsedMilliseconds } }
            $looks++
            Start-Sleep -Milliseconds 50
        }
        foreach ($one in $seen.Keys) { Fail "$what`: $one (first after $($seen[$one]) ms)" }
        if ($seen.Count -eq 0) { Pass "$what`: the dock stayed on top$(if ($due) { ' and the Island on screen' }), in $looks looks over 10 s" }
        else { Write-Stayed $tile }
        $stepped = @((Read-LogSince $script:caseFrom) -split "`n" | Where-Object { $_ -match 'dock: a full-screen app opened or closed' }).Count
        if ($stepped -gt 0) { Fail "$what`: the dock's log says $stepped time(s) that a full-screen app opened or closed, with none there" }
        else { Pass "$what`: the dock's log has no full-screen app" }
        Note-Guard $guardFrom
        # A game under the same overlay still has the whole screen, and
        # the dock is back after it with Windows' word unchanged. Then a
        # second one: the dock looks again after the first has gone.
        Test-Full 'borderless' 'bottom' $false 'nothing' 'under a clear overlay'
        Test-Full 'borderless' 'bottom' $true 'nothing' 'under a clear overlay, the second one'
        if ($script:overlay.HasExited) { Fail "$what`: the overlay ended during the case, so the windows under it were not under it" }
    } catch {
        Fail "$what`: the case stopped: $_"
    } finally {
        Stop-Overlay
    }
    # An overlay that starts after the dock, with Windows' word as the
    # runner gives it: the dock is told of nothing but the window itself.
    $what = 'a clear overlay that started after the dock'
    if ($script:overlayRun.Process.HasExited) { Fail 'the dock ended during the check' }
    Stop-Dock $Bench $script:overlayRun.Process
    $script:overlayRun = Start-Dock $Bench $Scenario
    Wait-Until -TimeoutMs 30000 -What 'the dock again' -Condition { (Get-DockHwnd) -ne [IntPtr]::Zero } | Out-Null
    $script:dockPid = [KaleoCi.Full]::PidOf((Get-DockHwnd))
    # Past start-up, with nothing over the screen.
    Start-Sleep -Seconds 3
    $script:islandDue = $false
    $guardFrom = Get-LogLength
    Start-Overlay
    if ($null -eq $script:overlay) {
        Skip-Case 'a full-screen window under an overlay that started after the dock' "The overlay's window did not come up ($script:overlayWhy)."
        return
    }
    try {
        # The overlay's window is up; the dock hears of it as Windows
        # tells of a shown window.
        Start-Sleep -Milliseconds 1500
        Note-Guard $guardFrom
        Note "  Windows' own word on notifications now: $([KaleoCi.Full]::ShellState())"
        Test-Full 'borderless' 'bottom' $false 'nothing' 'under a clear overlay that started after the dock'
        if ($script:overlay.HasExited) { Fail "$what`: the overlay ended during the case, so the window under it was not under it" }
    } catch {
        Fail "$what`: the case stopped: $_"
    } finally {
        Stop-Overlay
    }
}

# A full-screen window that stays open but stops filling the screen
# (a game put in a window): Windows may say nothing, and the dock is
# back within a second all the same (KD-211).
function Test-Shrink([string]$Edge) {
    $what = "borderless, dock on the $Edge edge, made smaller and left open"
    $tile = Get-TilePoints $Edge
    $script:caseFrom = Get-LogLength
    $full = Start-Full 'borderless'
    try {
        Wait-Under $tile $full.Hwnd
        Watch-Full "$what" $tile @($full.Hwnd) 1500
        if (-not [KaleoCi.Full]::Shrink($full.Hwnd)) { Fail "$what`: the window could not be made smaller"; return }
        $clock = [Diagnostics.Stopwatch]::StartNew()
        Assert-Back $what $tile $clock $false
        # Round 2B: the same window fills the screen again two seconds
        # later, as a game does after a slow change of resolution, with no
        # new window in front.
        Start-Sleep -Seconds 2
        $w = [KaleoCi.Native]::GetSystemMetrics(0); $h = [KaleoCi.Native]::GetSystemMetrics(1)
        if (-not [KaleoCi.Full]::Grow($full.Hwnd, $w, $h)) { Fail "$what`: the window could not fill the screen again"; return }
        Assert-Behind "$what, then over the whole screen again 2 s later" $tile @($full.Hwnd)
    } finally {
        [void](Stop-Full $full $true)
    }
    Start-Sleep -Milliseconds 800
}

# The dock steps back under $Full within a second, and stays there.
function Assert-Behind([string]$What, $Tile, [IntPtr[]]$Full) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $at = -1
    while ($clock.ElapsedMilliseconds -lt 5000 -and $at -lt 0) {
        if ($Full -contains (Get-WindowAtPoint $Tile.X $Tile.Y)) { $at = [int]$clock.ElapsedMilliseconds }
        Start-Sleep -Milliseconds 10
    }
    if ($at -lt 0) { Fail "$What`: the dock is still on top 5 s later"; Note-Moment $script:caseFrom $Full; Write-Points $Tile; Write-Windows; return }
    if ($at -gt 1000) { Fail "$What`: the dock stepped back after $at ms, the limit is 1000" }
    else { Pass "$What`: the dock stepped back after $at ms" }
    Watch-Full $What $Tile $Full 1500
}

# Round 2B, 1: a small ordinary window comes in front of the game and goes
# again. While it is there the dock may come up; once it has gone, the
# game has the whole screen again, with no word from Windows.
function Test-InFront([string]$Edge) {
    $what = "borderless, dock on the $Edge edge, a small window in front and gone again"
    $tile = Get-TilePoints $Edge
    $script:caseFrom = Get-LogLength
    $full = Start-Full 'borderless'
    $small = $null
    try {
        Wait-Under $tile $full.Hwnd
        Watch-Full "$what, before" $tile @($full.Hwnd) 1500
        $small = Start-Process notepad -PassThru
        Wait-Until -TimeoutMs 15000 -What 'the small window in front' -Condition {
            $script:note = [KaleoCi.Full]::GetForegroundWindow()
            $script:note -ne [IntPtr]::Zero -and [KaleoCi.Full]::PidOf($script:note) -eq [uint32]$small.Id
        } | Out-Null
        # Noted, not judged: the dock may come up while it is in front.
        Start-Sleep -Milliseconds 1500
        $up = (Get-WindowAtPoint $tile.X $tile.Y) -eq (Get-DockHwnd)
        Note "  with the small window in front, the dock is $(if ($up) { 'on top' } else { 'behind the full-screen window' })"
        Stop-Process -Id $small.Id -Force
        $small = $null
        Assert-Behind "$what, after it has gone" $tile @($full.Hwnd)
    } finally {
        if ($small) { Stop-Process -Id $small.Id -Force -ErrorAction SilentlyContinue }
        [void](Stop-Full $full $true)
    }
    Start-Sleep -Milliseconds 800
}

# Round 2B: a game that changes the resolution, and fills the new size
# two seconds later. The screen change brings the dock up and asks again;
# the game filling the new size sends it back.
function Test-Resolution([string]$Edge) {
    $what = "borderless, dock on the $Edge edge, the resolution changed under it"
    $was = Get-DisplayResolution
    $to = if ($was.Width -ne 1280) { @{ W = 1280; H = 720 } } else { @{ W = 1024; H = 768 } }
    $tile = Get-TilePoints $Edge
    $script:caseFrom = Get-LogLength
    $full = Start-Full 'borderless'
    $changed = $false
    try {
        Wait-Under $tile $full.Hwnd
        Watch-Full "$what, before" $tile @($full.Hwnd) 1000
        $said = Set-DisplayResolution $to.W $to.H
        if ($said -ne 0) { Skip-Case 'a change of resolution' "Windows refused $($to.W) x $($to.H) (DISP_CHANGE $said)."; return }
        $changed = $true
        Start-Sleep -Seconds 2
        [void][KaleoCi.Full]::Grow($full.Hwnd, $to.W, $to.H)
        $tile = Get-TilePoints $Edge
        Assert-Behind "$what to $($to.W) x $($to.H), filled 2 s later" $tile @($full.Hwnd)
    } finally {
        if ($changed) { [void](Set-DisplayResolution $was.Width $was.Height); Start-Sleep -Seconds 2 }
        [void](Stop-Full $full $true)
    }
    Start-Sleep -Milliseconds 800
}

# Half the screen's size, printed in pieces: an artifact can't always be read.
function Get-Picture { Get-ScreenBitmap 0 0 ([KaleoCi.Native]::GetSystemMetrics(0)) ([KaleoCi.Native]::GetSystemMetrics(1)) }
function Save-Picture([string]$Name, $Taken = $null) {
    $all = if ($Taken) { $Taken } else { Get-Picture }
    $half = [Drawing.Bitmap]::new($all, [int]($all.Width / 2), [int]($all.Height / 2))
    $all.Dispose()
    $path = Join-Path $OutDir "$Name.png"
    $half.Save($path, [Drawing.Imaging.ImageFormat]::Png)
    $half.Dispose()
    $data = [Convert]::ToBase64String([IO.File]::ReadAllBytes($path))
    $count = [Math]::Ceiling($data.Length / 12000)
    for ($i = 0; $i -lt $count; $i++) {
        Write-Host "KALEO_SHOT full-screen-$Name $($i + 1)/$count $($data.Substring($i * 12000, [Math]::Min(12000, $data.Length - $i * 12000)))"
    }
}

function Send-WinD {
    # Win (an extended key) and D, down and up again.
    [KaleoCi.Full]::keybd_event(0x5B, 0, 1, [UIntPtr]::Zero)
    [KaleoCi.Full]::keybd_event(0x44, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 30
    [KaleoCi.Full]::keybd_event(0x44, 0, 2, [UIntPtr]::Zero)
    [KaleoCi.Full]::keybd_event(0x5B, 0, 3, [UIntPtr]::Zero)
}

# KD-463: a full-screen window, Win+D, and Win+D again, twice in a row.
# Whether the window can be seen is read at the middle of the screen's left
# half, where nothing of the dock or the Island is.
function Test-WinD([string]$Kind) {
    $what = "$Kind, Win+D"
    $w = [KaleoCi.Native]::GetSystemMetrics(0); $h = [KaleoCi.Native]::GetSystemMetrics(1)
    $freeX = [int]($w / 4); $freeY = [int]($h / 2)
    $tile = Get-TilePoints 'bottom'
    $script:caseFrom = Get-LogLength
    $full = Start-Full $Kind
    if ($null -eq $full) { return }
    $there = { (Get-WindowAtPoint $freeX $freeY) -eq $full.Hwnd }
    try {
        Wait-Under $tile $full.Hwnd
        Watch-Full "$what, before" $tile @($full.Hwnd) 1000
        Save-Picture "win-d-$Kind-a-full"
        foreach ($round in 1, 2) {
            $say = "$what ($round of 2)"
            $from = Get-LogLength
            Send-WinD
            $clock = [Diagnostics.Stopwatch]::StartNew()
            while ((& $there) -and $clock.ElapsedMilliseconds -lt 3000) { Start-Sleep -Milliseconds 5 }
            if (& $there) {
                Note "  ${say}: Windows left the window over the desktop"
                Watch-Full "$say, the window still there" $tile @($full.Hwnd) 1500
                Skip-Case "$Kind under the shown desktop" 'Windows left the window over the desktop.'
                Save-Picture "win-d-$Kind-b-desktop-$round"
                Send-WinD
                Start-Sleep -Milliseconds 1500
                continue
            }
            $gone = [Diagnostics.Stopwatch]::StartNew()
            $minimised = [KaleoCi.Full]::IsIconic($full.Hwnd)
            Note "  ${say}: the desktop is there after $($clock.ElapsedMilliseconds) ms; the window: minimised $minimised, $([KaleoCi.Full]::Describe($full.Hwnd))"
            if ($minimised) { Skip-Case "$Kind under the shown desktop" 'Windows minimised the window, so none was under the desktop. The lines below are about a minimised one.' }
            Assert-Back "$say, the desktop shown" $tile $gone $script:islandDue
            # What had to wait for the window comes now.
            Send-Cue 'KaleoBench.Toast'
            $toast = $false
            try { $toast = Wait-Until -TimeoutMs 6000 -What 'the toast' -Condition { Test-Shown 'Kaleo Dock toast' } } catch { }
            if ($toast) { Pass "$say, the desktop shown: a toast that is due comes" } else { Fail "$say, the desktop shown: a toast that is due does not come within 6 s" }
            Save-Picture "win-d-$Kind-b-desktop-$round"
            # It stays: nothing takes it for a window in full screen again.
            Start-Sleep -Seconds 2
            if ((Get-WindowAtPoint $tile.X $tile.Y) -ne (Get-DockHwnd)) { Fail "$say, the desktop shown: the dock did not stay"; Write-Stayed $tile }
            Note-Moment $from @($full.Hwnd)

            $from = Get-LogLength
            Send-WinD
            $clock = [Diagnostics.Stopwatch]::StartNew()
            $seen = -1; $free = -1
            while ($clock.ElapsedMilliseconds -lt 5000 -and ($seen -lt 0 -or $free -lt 0)) {
                if ($seen -lt 0 -and (& $there)) { $seen = [int]$clock.ElapsedMilliseconds }
                if ($free -lt 0 -and (Get-WindowAtPoint $tile.X $tile.Y) -eq $full.Hwnd) { $free = [int]$clock.ElapsedMilliseconds }
            }
            Save-Picture "win-d-$Kind-c-full-again-$round"
            if ($seen -lt 0) {
                Skip-Case "$Kind back from under the desktop" 'The second Win+D did not bring the window back within 5 s.'
                Write-Windows
                return
            }
            if ($free -lt 0) { Fail "$say, the window back: the dock is still over it 5 s later"; Write-Stayed $tile }
            else {
                $over = [Math]::Max(0, $free - $seen)
                Note "  ${say}: the window was back after $seen ms, and the dock under it $over ms later"
                if ($over -gt 100) { Fail "$say, the window back: the dock stood over it for $over ms, the limit is 100"; Write-Stayed $tile }
                else { Pass "$say, the window back: the dock was under it $over ms after it was seen" }
            }
            # The toast was called up on the desktop; it goes with the dock.
            Watch-Full "$say, the window back" $tile @($full.Hwnd) 1500
            Note-Moment $from @($full.Hwnd)
        }
    } finally {
        $clock = Stop-Full $full $true
    }
    Assert-Back "$what, the window gone after it" $tile $clock $script:islandDue
    Start-Sleep -Milliseconds 800
}

# KD-463, by the installed app as it is sold: a window over the whole
# screen, Win+D, and then one thing a user would do. Is the dock there, is a
# taskbar there, after how long, and what ends it.
function Send-Combo([byte[]]$Keys) {
    foreach ($key in $Keys) { [KaleoCi.Full]::keybd_event($key, 0, $(if ($key -eq 0x5B) { 1 } else { 0 }), [UIntPtr]::Zero) }
    Start-Sleep -Milliseconds 30
    $up = [byte[]]$Keys.Clone()
    [array]::Reverse($up)
    foreach ($key in $up) { [KaleoCi.Full]::keybd_event($key, 0, $(if ($key -eq 0x5B) { 3 } else { 2 }), [UIntPtr]::Zero) }
}

function Get-FrontName {
    $front = [KaleoCi.Full]::GetForegroundWindow()
    if ($front -eq [IntPtr]::Zero) { return 'nothing' }
    $name = (Get-Process -Id ([int][KaleoCi.Full]::PidOf($front)) -ErrorAction SilentlyContinue).ProcessName
    return "$name ($([KaleoCi.Full]::ClassOf($front)))"
}

# What of the dock and the taskbar is on the screen now.
function Get-Bars($Tile) {
    $dock = (Get-WindowAtPoint $Tile.X $Tile.Y) -eq (Get-DockHwnd)
    return "$(if ($dock) { 'dock' } else { 'no dock' }), $(if (Test-TaskbarVisible) { 'taskbar' } else { 'no taskbar' })"
}

# Looks for $Ms, says each change with its time, and returns when the dock
# came, in ms, or -1.
function Watch-Bars([string]$What, $Tile, $Clock, [int]$Ms) {
    $before = ''; $film = @(); $came = -1
    while ($Clock.ElapsedMilliseconds -lt $Ms) {
        $now = Get-Bars $Tile
        $at = [int]$Clock.ElapsedMilliseconds
        if ($now -ne $before) { $film += "$at ms: $now"; $before = $now }
        if ($came -lt 0 -and $now -like 'dock*') { $came = $at }
        Start-Sleep -Milliseconds 10
    }
    Note "  ${What}: $($film -join '; '); in front: $(Get-FrontName)"
    return $came
}

# Whether the window is over the desktop, by Windows' order: Start lies over
# both, and a look at one point finds Start.
function Test-BackOver([IntPtr]$Full) {
    $desktop = [KaleoCi.Native]::FindWindowW('Progman', [NullString]::Value)
    return [KaleoCi.Native]::IsWindowVisible($Full) -and -not [KaleoCi.Full]::IsIconic($Full) -and [KaleoCi.Full]::IsOver($Full, $desktop)
}

# The tile of a dock at rest. One that hides by itself is called out first.
function Get-RestTile([string]$Hide) {
    if ($Hide -ne 'always') { return Get-TilePoints 'bottom' }
    $w = [KaleoCi.Native]::GetSystemMetrics(0); $h = [KaleoCi.Native]::GetSystemMetrics(1)
    Send-PointerTo ([int]($w / 2)) ($h - 1)
    $tile = Get-TilePoints 'bottom'
    Send-PointerTo 100 60
    Wait-Until -TimeoutMs 10000 -What 'the dock hidden by itself' -Condition { (Get-WindowAtPoint $tile.X $tile.Y) -ne (Get-DockHwnd) } | Out-Null
    return $tile
}

$DockKeys = [byte[]](0x5B, 0x12, 0x44)
$Acts = @{
    'the Windows key' = { Send-Combo ([byte[]](0x5B)) }
    'the dock''s own keys' = { Send-Combo $script:DockKeys }
    'a click on a widget' = { Send-Click 196 196 }
    'a click on the bare desktop' = { Send-Click ([int]([KaleoCi.Native]::GetSystemMetrics(0) * 0.75)) ([int]([KaleoCi.Native]::GetSystemMetrics(1) / 2)) }
    'the pointer at the lower edge' = { Send-PointerTo ([int]([KaleoCi.Native]::GetSystemMetrics(0) / 2)) ([KaleoCi.Native]::GetSystemMetrics(1) - 1) }
    'the window ends' = { [void](Stop-Full $script:fullNow $true) }
}

# The desktop shown over $Full by Win+D: $false where Windows leaves the
# window over it. With "Always" the dock is away on the bare desktop too, so
# only what follows says whether it can be had.
function Show-Desktop([string]$What, [string]$Hide, $Tile, $Full, [int]$Ms) {
    Send-WinD
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ((& $script:there) -and $clock.ElapsedMilliseconds -lt 3000) { Start-Sleep -Milliseconds 5 }
    if (& $script:there) { return $false }
    $gone = [Diagnostics.Stopwatch]::StartNew()
    $minimised = [KaleoCi.Full]::IsIconic($Full.Hwnd)
    Note ("  the desktop is there after {0} ms; Windows {1} the window, style 0x{2:x8}, minimise box {3}" -f $clock.ElapsedMilliseconds, $(if ($minimised) { 'minimised' } else { 'left it under the desktop:' }), [KaleoCi.Full]::StyleOf($Full.Hwnd), (([KaleoCi.Full]::StyleOf($Full.Hwnd) -band 0x20000) -ne 0))
    $came = Watch-Bars 'on the desktop' $Tile $gone $Ms
    if ($Hide -eq 'always') { return $true }
    if ($came -lt 0) { Fail "$What`: on the desktop there is $(Get-Bars $Tile) after $($gone.ElapsedMilliseconds) ms"; if ($script:stays -lt 3) { $script:stays++; Write-Stayed $Tile } }
    elseif ($came -gt 1000) { Fail "$What`: the dock is there only $came ms after the desktop, the limit is 1000" }
    elseif ((Get-Bars $Tile) -notlike 'dock*') { Fail "$What`: the dock came after $came ms and did not stay" }
    else { Pass "$What`: the dock is there $came ms after the desktop" }
    return $true
}

# Win+D again, $Rounds times: how long the dock lies over the window once that
# is back, with a picture of that moment.
function Test-WayBack([string]$What, [string]$Shot, [string]$Hide, $Tile, $Full, [int]$Rounds = 5) {
    foreach ($round in 1..$Rounds) {
        if ($round -gt 1 -and -not (Show-Desktop "$What, $round of $Rounds" $Hide $Tile $Full 1500)) { Fail "$What, $round of ${Rounds}: Win+D did not show the desktop"; return }
        [KaleoCi.Full]::StartBack($Full.Hwnd, $script:freeX, $script:freeY, (Get-DockHwnd), $Tile.X, $Tile.Y, 3000)
        Send-WinD
        $clock = [Diagnostics.Stopwatch]::StartNew()
        while ([KaleoCi.Full]::Seen -lt 0 -and $clock.ElapsedMilliseconds -lt 3000) { [Threading.Thread]::Sleep(0) }
        $from = $clock.ElapsedMilliseconds
        $picture = Get-Picture
        $took = $clock.ElapsedMilliseconds - $from
        [KaleoCi.Full]::EndBack()
        Save-Picture "$Shot-back-$round" $picture
        $seen = [KaleoCi.Full]::Seen; $last = [KaleoCi.Full]::DockLast
        if ($seen -lt 0) { Fail "$What, $round of ${Rounds}: the window is not back 3 s after Win+D"; Write-Windows; return }
        $over = if ($last -lt 0) { 0 } else { $last - $seen }
        Note "  ${round} of ${Rounds}: the window was back $seen ms after Win+D, the dock lay over it for $over ms more; the picture was begun $($from - $seen) ms after it was back and took $took ms"
        if ($over -gt 100) { Fail "$What, $round of ${Rounds}: the dock lay over the window for $over ms, the limit is 100"; Write-Stayed $Tile }
        else { Pass "$What, $round of ${Rounds}: the window is back, and the dock under it after $over ms" }
        Watch-Full "$What, $round of $Rounds, the window back" $Tile @($Full.Hwnd) 700
    }
}

# Explorer starts again while the desktop is shown over the window. The
# desktop goes with it, so the window is there: the dock has to be under it,
# and hear the new Explorer's desktop from then on.
function Test-NewExplorer([string]$What, [string]$Shot, [string]$Hide, $Tile, $Full) {
    $tray = { [KaleoCi.Native]::FindWindowW('Shell_TrayWnd', [NullString]::Value) }
    $was = [KaleoCi.Full]::PidOf((& $tray))
    Stop-Process -Id ([int]$was) -Force
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $new = -1
    while ($clock.ElapsedMilliseconds -lt 40000 -and $new -lt 0) {
        $one = & $tray
        if ($one -ne [IntPtr]::Zero -and [KaleoCi.Full]::PidOf($one) -ne $was) { $new = [int]$clock.ElapsedMilliseconds }
        # Windows starts it by itself; where it doesn't, as the taskbar jobs do.
        elseif ($clock.ElapsedMilliseconds -gt 10000 -and -not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe; Start-Sleep -Seconds 1 }
        else { Start-Sleep -Milliseconds 20 }
    }
    if ($new -lt 0) { Skip-Case "$What" 'No new Explorer came within 40 s.'; return }
    [void](Watch-Bars "after a new Explorer (its taskbar was made after $new ms)" $Tile $clock ($new + 5000))
    Save-Picture "$Shot-after"
    if (-not (Test-BackOver $Full.Hwnd)) { Note '  the window is still under the desktop'; Write-Windows }
    Watch-Full "$What, 5 s after the new taskbar was made" $Tile @($Full.Hwnd) 1500
    if (-not (Show-Desktop "$What, Win+D once more" $Hide $Tile $Full 2500)) { Fail "$What, Win+D once more did not show the desktop"; return }
    Test-WayBack "$What, Win+D once more" $Shot $Hide $Tile $Full 2
}

# A window that fills the screen and always lies under the desktop, there
# before the dock starts, and no app in full screen: the dock guards for
# nothing. Then an app on top of it has the screen as ever.
function Test-AlwaysUnder([string]$Dock) {
    $what = 'a window that always lies under the desktop'
    Note "- $what"
    $under = Start-Full 'under'
    $run = $null
    try {
        Start-Sleep -Seconds 1
        $desktop = [KaleoCi.Native]::FindWindowW('Progman', [NullString]::Value)
        $from = Get-LogLength
        $run = Start-Dock $Dock
        $script:dockPid = [KaleoCi.Full]::PidOf((Get-DockHwnd))
        Start-Sleep -Seconds 30
        if ([KaleoCi.Full]::IsOver($under.Hwnd, $desktop) -or -not [KaleoCi.Native]::IsWindowVisible($under.Hwnd)) {
            Skip-Case $what 'Windows did not keep it under the desktop.'
            Write-Windows
            return
        }
        $said = @((Read-LogSince $from) -split "`n" | Where-Object { $_ -match 'went under the shown desktop|guards under it|a full-screen app' })
        if ($said) { Fail "$what`: with no app in full screen the dock took it for one"; $said | Select-Object -Last 5 | ForEach-Object { Note "    $("$_".Trim())" } }
        else { Pass "$what`: in 30 s the dock guarded for nothing" }
        $tile = Get-TilePoints 'bottom'
        $script:caseFrom = Get-LogLength
        $full = Start-Full 'borderless'
        try {
            Wait-Under $tile $full.Hwnd
            Watch-Full "$what, a borderless one over it" $tile @($full.Hwnd) 1000
        } finally { $clock = Stop-Full $full $true }
        Assert-Back "$what, the borderless one ended" $tile $clock $false
    } finally {
        if ($run -and -not $run.Process.HasExited) { Stop-Dock $Dock $run.Process }
        [void](Stop-Full $under $true)
        Start-Sleep -Seconds 1
    }
}

# $false where Windows doesn't put the desktop over this kind of window: the
# other things a user could do then have nothing to judge.
function Test-ShownDesktop([string]$Hide, [string]$Kind, [string]$Act, [int]$Number) {
    $what = "Hide $Hide, $Kind, Win+D, $Act"
    $shot = "win-d-$Hide-$Kind-$(if ($Act -eq 'a new Explorer') { 'explorer' } else { $Number })"
    Note "- $what"
    Send-PointerTo 100 60
    $script:freeX = [int]([KaleoCi.Native]::GetSystemMetrics(0) / 4); $script:freeY = [int]([KaleoCi.Native]::GetSystemMetrics(1) / 2)
    $tile = Get-RestTile $Hide
    $script:caseFrom = Get-LogLength
    $full = Start-Full $Kind
    if ($null -eq $full) { return $false }
    $script:fullNow = $full
    $script:there = { (Get-WindowAtPoint $script:freeX $script:freeY) -eq $script:fullNow.Hwnd }
    try {
        Wait-Under $tile $full.Hwnd
        Start-Sleep -Milliseconds 500
        Watch-Full "$what, before" $tile @($full.Hwnd) 1000
        $shown = @(Show-Desktop $what $Hide $tile $full $(if ($Act -like 'left alone*') { 20000 } else { 2500 }))[-1]
        Save-Picture "$shot-desktop"
        if (-not $shown) { Skip-Case "$Kind under the shown desktop" 'Windows left the window over the desktop.'; return $false }
        if ($Act -like 'left alone*') { return $true }
        if ($Act -eq 'Win+D again') { Test-WayBack $what $shot $Hide $tile $full; return $true }
        if ($Act -eq 'a new Explorer') { Test-NewExplorer $what $shot $Hide $tile $full; return $true }

        $from = Get-LogLength
        & $Acts[$Act]
        $after = [Diagnostics.Stopwatch]::StartNew()
        $came = Watch-Bars "after $Act" $tile $after 4000
        Save-Picture "$shot-after"
        $back = Test-BackOver $full.Hwnd
        $now = Get-Bars $tile
        Note "  after $Act`: the window is $(if ($back) { 'over the desktop again' } else { 'not back' }); $now"
        if ($back) { Pass "$what`: the window is back over the desktop" }
        elseif ($came -lt 0) { Fail "$what`: it brings neither the dock nor the window back" }
        elseif ($came -gt 1000) { Fail "$what`: the dock is there only after $came ms, the limit is 1000" }
        elseif ($now -notlike 'dock*') { Fail "$what`: the dock came after $came ms and did not stay" }
        else { Pass "$what`: the dock is there after $came ms" }
        (Read-LogSince $from) -split "`n" | Where-Object { $_ -match 'dock: |island|WARN' } | Select-Object -Last 6 | ForEach-Object { Note "    $("$_".Trim())" }
        # The pointer rests at the edge as the window comes back.
        if ($Act -eq 'the pointer at the lower edge' -and -not $back) { Test-WayBack $what $shot $Hide $tile $full 1 }
        # Start closes, and the dock gives the keyboard back: with "Always" it
        # stays while it has that.
        if ($Act -in 'the Windows key', 'the dock''s own keys') { Send-Combo ([byte[]](0x1B)); Start-Sleep -Milliseconds 500 }
        return $true
    } finally {
        $clock = Stop-Full $full $true
        if ($Hide -ne 'always') { Assert-Back "$what, the window ended after it" $tile $clock $false }
        Send-PointerTo 100 60
        Start-Sleep -Milliseconds 800
    }
}

function Test-FinishedInstaller {
    $dock = Find-InstalledDock
    $file = Join-Path $script:DataDir 'settings.json'
    if (-not (Test-Path $file)) {
        $first = Start-Dock $dock
        Wait-Until -What 'settings.json' -Condition { Test-Path $file } | Out-Null
        Stop-Dock $dock $first.Process
    }
    $were = Get-Content $file -Raw
    $settings = $were | ConvertFrom-Json
    $clock = [pscustomobject]@{ id = 1; kind = 'analogClock'; size = 'L'; x = 24; y = 24 }
    $settings | Add-Member -NotePropertyName widgets -NotePropertyValue ([pscustomobject]@{ items = @($clock) }) -Force
    Set-Content -Path $file -Value ($settings | ConvertTo-Json -Depth 12) -Encoding utf8NoBOM
    (New-Object -ComObject Shell.Application).MinimizeAll()
    Start-Sleep -Milliseconds 1500
    $all = 'left alone for 20 s', 'Win+D again', 'the Windows key', 'the dock''s own keys', 'a click on a widget', 'a click on the bare desktop', 'the window ends', 'the pointer at the lower edge'
    $rounds = @(
        @{ Hide = 'never'; Kinds = [ordered]@{ borderless = $all; boxed = 'left alone for 20 s', 'the window ends', 'Win+D again'; video = 'left alone for 20 s', 'the window ends', 'Win+D again'; topmost = , 'left alone for 20 s' } }
        @{ Hide = 'inTheWay'; Kinds = [ordered]@{ borderless = 'left alone for 20 s', 'the window ends', 'the pointer at the lower edge', 'Win+D again' } }
        @{ Hide = 'always'; Kinds = [ordered]@{ borderless = 'the pointer at the lower edge', 'Win+D again', 'the dock''s own keys' } }
        # Last, since Explorer starts again.
        @{ Hide = 'never'; Kinds = [ordered]@{ borderless = , 'a new Explorer' } }
    )
    try {
        try { Test-AlwaysUnder $dock } catch { Fail "a window that always lies under the desktop: $($_.Exception.Message)" }
        foreach ($round in $rounds) {
            [void](Set-DockHide $round.Hide)
            Note "### Win+D over a full-screen app (KD-463), Hide $($round.Hide): the screen is $([KaleoCi.Native]::GetSystemMetrics(0)) x $([KaleoCi.Native]::GetSystemMetrics(1))"
            $at = Get-LogLength
            $run = Start-Dock $dock
            try {
                $script:dockPid = [KaleoCi.Full]::PidOf((Get-DockHwnd))
                Start-Sleep -Seconds 6
                $said = (Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'shortcut: focuses the dock' } | Select-Object -First 1
                if ($said -match 'Ctrl\+Win\+Alt\+D') { $script:DockKeys = [byte[]](0x11, 0x5B, 0x12, 0x44) }
                foreach ($kind in $round.Kinds.Keys) {
                    $number = 0
                    foreach ($act in $round.Kinds[$kind]) {
                        $number++
                        $goOn = $true
                        try { $goOn = @(Test-ShownDesktop $round.Hide $kind $act $number)[-1] } catch { Fail "Hide $($round.Hide), $kind, $act`: $($_.Exception.Message)" }
                        if ($run.Process.HasExited) { Fail 'the dock ended during the check'; return }
                        if (-not $goOn) { break }
                    }
                }
            } finally {
                if (-not $run.Process.HasExited) { Stop-Dock $dock $run.Process }
                if (-not (Test-TaskbarVisible)) { Start-Sleep -Seconds 2 }
                if (Test-TaskbarVisible) { Pass "Windows' taskbar is back after a quit" } else { Fail "Windows' taskbar is not back after a quit" }
            }
        }
    } finally {
        Get-Process pwsh -ErrorAction SilentlyContinue | Where-Object { $_.Id -ne $PID -and $_.MainWindowTitle -match '^Kaleo CI ' } | Stop-Process -Force -ErrorAction SilentlyContinue
        Set-Content -Path $file -Value $were -Encoding utf8NoBOM -NoNewline
    }
}

$null = Install-Dock $Installer
if ($ShownDesktop) {
    try { Test-FinishedInstaller } catch { Fail "the check stopped: $_" }
    $kinds = @($script:unjudged | Select-Object -Unique)
    Note "Verdict: $($script:failures.Count) failed; $($kinds.Count) kind(s) judged nothing$(if ($kinds) { " ($($kinds -join ', '))" })"
    foreach ($line in $script:failures) { Write-Host "  red: $line" }
    if ($script:failures.Count) { exit 1 }
    exit 0
}
$bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
# The half with the fault put back gets no moment of the Island: its two
# red lines are the dock's, and they are what proves the check sees it.
$scenario = 'renderer-limit,toast-cue' + $(if ($Expect -eq 'caught') { ',fullscreen-ignored' } else { ',island-timer-cue' })
$w = [KaleoCi.Native]::GetSystemMetrics(0); $h = [KaleoCi.Native]::GetSystemMetrics(1)
Note "### Full screen ($Expect): the screen is $w x $h, the test build runs with $scenario"
$run = Start-Dock $bench $scenario
$script:dockPid = [KaleoCi.Full]::PidOf((Get-DockHwnd))
$edgeWas = Get-DockEdge
try {
    if ($Expect -eq 'caught') {
        # The fault put back: one case is enough to see the check go red.
        Note '- borderless, on the bottom edge, with the dock taking no notice'
        Set-DockEdge 'bottom'
        Test-Full 'borderless' 'bottom' $false 'nothing'
    } else {
        foreach ($edge in 'bottom', 'top', 'left', 'right') {
            Note "- borderless, the dock on the $edge edge"
            Set-DockEdge $edge
            Test-Full 'borderless' $edge $false 'whole'
            Test-Full 'borderless' $edge $true 'nothing'
        }
        Set-DockEdge 'bottom'
        Note '- borderless, made smaller and left open, then over the whole screen again'
        Test-Shrink 'bottom'
        Note '- borderless, a small window in front of it and gone again'
        Test-InFront 'bottom'
        Note '- borderless, the resolution changed under it'
        Test-Resolution 'bottom'
        # One screen on the runner: the rule for several (the look at that
        # screen's windows decides, not Windows' word) is tested by rule.
        Skip-Case 'a second screen' 'The runner has one screen; the several-screens rule is tested in the core.'
        foreach ($kind in 'exclusive', 'video', 'topmost') {
            Note "- $kind"
            Test-Full $kind 'bottom' $false 'moments'
            Test-Full $kind 'bottom' $true 'nothing'
        }
        foreach ($kind in 'borderless', 'video', 'topmost') {
            Note "- $kind, Win+D there and back"
            Test-WinD $kind
        }
        # The dock starts again for this one too, told what Windows says.
        Note '- a clear, click-through overlay over the whole screen, while Windows says busy'
        if ($run.Process.HasExited) { Fail 'the dock ended during the check' }
        Stop-Dock $bench $run.Process
        Test-Overlay $bench $scenario
        $run = $script:overlayRun
        # Last, since the dock starts again for it with its own "hide" on.
        Note '- a maximised window with a resize frame and no title bar, the dock hidden automatically'
        if ($run.Process.HasExited) { Fail 'the dock ended during the check' }
        Stop-Dock $bench $run.Process
        $script:hideWas = Set-DockHide 'always'
        $run = Start-Dock $bench $scenario
        Wait-Until -TimeoutMs 30000 -What 'the dock again' -Condition { (Get-DockHwnd) -ne [IntPtr]::Zero } | Out-Null
        $script:dockPid = [KaleoCi.Full]::PidOf((Get-DockHwnd))
        # Past start-up, whose first hide waits.
        Start-Sleep -Seconds 3
        Test-Frame
    }
} catch {
    Fail "the full-screen check stopped: $_"
} finally {
    Get-Process pwsh -ErrorAction SilentlyContinue | Where-Object { $_.Id -ne $PID -and $_.MainWindowTitle -match '^Kaleo CI ' } | Stop-Process -Force -ErrorAction SilentlyContinue
    try { Set-DockEdge $edgeWas } catch { }
    if ($run.Process.HasExited) { Fail 'the dock ended during the check' }
    Stop-Dock $bench $run.Process
    if ($script:hideWas) { try { [void](Set-DockHide $script:hideWas) } catch { Note "  the dock's hide setting was not put back: $_" } }
}

$verdict = if ($Expect -eq 'caught') {
    if ($script:failures.Count -gt 0) { "caught: with the fault put back the check went red $($script:failures.Count) time(s), as it should" }
    else { 'NOT caught: with the fault put back the check stayed green' }
} else {
    if ($script:failures.Count -eq 0) { 'clean: every full-screen window that could be made had the whole screen' } else { "$($script:failures.Count) failed" }
}
$kinds = @($script:unjudged | Select-Object -Unique)
$verdict += if ($kinds.Count -gt 0) { "; $($kinds.Count) kind(s) judged nothing ($($kinds -join ', '))" } else { '; 0 kinds judged nothing' }
Note "Verdict: $verdict"
if ($env:GITHUB_STEP_SUMMARY) { ($script:notes -join "`n") + "`n" | Out-File -Append $env:GITHUB_STEP_SUMMARY }
($script:notes + $script:failures) -join "`n" | Set-Content (Join-Path $OutDir "full-screen-$Expect.txt")
if ($Expect -eq 'caught') {
    if ($script:failures.Count -eq 0) { throw 'the check did not see the fault that was put back' }
} elseif ($script:failures.Count -gt 0) {
    throw "$($script:failures.Count) failed:`n$($script:failures -join "`n")"
}
