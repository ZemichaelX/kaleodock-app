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
# -Expect caught runs the test build with the fault put back
# (fullscreen-ignored: the dock takes no notice of a full-screen app) and
# passes only if the check goes red.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$BenchDir,
    [Parameter(Mandatory)] [string]$OutDir,
    [ValidateSet('clean', 'caught')] [string]$Expect = 'clean'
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
$script:islandTimer = $false
$script:caseFrom = 0
$script:pointPrints = 0
$script:shots = 0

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
function Get-TilePoints([string]$Edge) {
    $any = New-Object Windows.Automation.PropertyCondition($Uia::IsControlElementProperty, $true)
    $script:tile = $null
    Wait-Until -TimeoutMs 10000 -What 'a dock tile' -Condition {
        $script:tile = @($Uia::FromHandle((Get-DockHwnd)).FindAll($Tree::Descendants, $any)) |
            Where-Object { $_.Current.Name -match '^File Explorer' } | Select-Object -First 1
        $null -ne $script:tile
    } | Out-Null
    $r = $script:tile.Current.BoundingRectangle
    $x = [int]($r.X + $r.Width / 2); $y = [int]($r.Y + $r.Height / 2)
    $w = [KaleoCi.Native]::GetSystemMetrics(0); $h = [KaleoCi.Native]::GetSystemMetrics(1)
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
        { $_ -in 'borderless', 'topmost', 'frame' } {
            $look = switch ($Kind) { 'topmost' { 'topmost' } 'frame' { 'frame' } default { 'opaque' } }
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

# Waits until the dock's log says Do not disturb was switched on (or off)
# since $From, 60 s at most, and says how long it took. False if it never
# does. The Island's moment in this check is that switch, so until then
# nothing of the Island is due.
function Wait-Switch([long]$From, [bool]$On) {
    $word = if ($On) { 'on' } else { 'off' }
    $done = "quiet: (Do Not Disturb|Kaleo-only quiet) switched[^`n]*\bon=$("$On".ToLower())"
    $clock = [Diagnostics.Stopwatch]::StartNew()
    try {
        Wait-Until -TimeoutMs 60000 -What "Do not disturb switched $word" -Condition { (Read-LogSince $From) -match $done } | Out-Null
        Note "  Do not disturb was switched $word $($clock.ElapsedMilliseconds) ms after it was asked for"
        return $true
    } catch {
        Note "  Do not disturb was not switched $word within 60 s of being asked for. The dock's log since:"
        (Read-LogSince $From) -split "`n" | Where-Object { $_ -match 'quiet' } | Select-Object -Last 8 | ForEach-Object { Note "    $("$_".Trim())" }
        return $false
    }
}

# A moment of the Island's own that Windows has no part in: the test build
# starts the Island's timer, which runs for the rest of the check. With
# it the Island has something to show before, during and after every
# full-screen window, so "hidden while the window is there" and "back
# after it" are judged for every kind, also where Windows' Do not disturb
# answers late (run 51596017160: a read of it took 121 s, and three kinds
# could not be judged). The Do not disturb moment and its own failures
# stay as they are.
function Start-IslandTimer {
    $script:islandTimer = $false
    try {
        Send-Cue 'KaleoBench.IslandTimer'
        Wait-Until -TimeoutMs 15000 -What 'the Island with its timer' -Condition { Test-Shown 'Kaleo Dock Island' } | Out-Null
        $script:islandTimer = $true
        Pass "the Island shows its own timer: a moment is due through every full-screen window"
    } catch {
        Fail "the Island's own timer did not show within 15 s of being asked for, so the Island is judged only where Do not disturb switches: $_"
    }
}

# One full-screen window from start to end. -With moments also sends a
# toast and an Island moment while it is there; -With whole clicks at the
# screen's edge too and has a second full-screen window come and go ten
# times.
function Test-Full([string]$Kind, [string]$Edge, [bool]$Kill, [ValidateSet('nothing', 'moments', 'whole')] [string]$With) {
    $Whole = $With -eq 'whole'
    $moments = $With -ne 'nothing'
    $due = $false
    $what = "$Kind, dock on the $Edge edge$(if ($Kill) { ', killed' } else { ', closed' })"
    $tile = Get-TilePoints $Edge
    $from = Get-LogLength
    $script:caseFrom = $from
    $full = Start-Full $Kind
    if ($null -eq $full) { return }
    try {
        # Windows tells the dock, which goes under.
        try {
            Wait-Until -TimeoutMs 3000 -What 'the dock under the full-screen window' -Condition { (Get-WindowAtPoint $tile.X $tile.Y) -eq $full.Hwnd } | Out-Null
        } catch { }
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
            # An Island moment (Do not disturb goes on): it waits too, and
            # shows once the window has gone. The moment is only due once
            # Do not disturb has been switched, and Kaleo sends a switch
            # only after Windows has answered the one before, which on a
            # runner takes seconds. The window is not closed before the
            # dock says the switch is done. Where it is not done within a
            # minute the case fails: that is a fault of its own, which a
            # person would see, and the Island after this window can't be
            # judged at all.
            $cue = Get-LogLength
            Send-Cue 'KaleoBench.QuietAuto.On'
            $due = Wait-Switch $cue $true
            if ($due) { Watch-Full "$what, an Island moment is due" $tile @($full.Hwnd) 2500 }
            else { Fail "$what`: Do not disturb was not switched on within 60 s of being asked for, so no moment of the Island was due and the Island after this window is not judged" }
        }
    } finally {
        $clock = Stop-Full $full $Kill
    }
    # With its own timer running the Island is due back after every window.
    Assert-Back $what $tile $clock ($script:islandTimer -or ($moments -and $due))
    if ($moments) {
        $cue = Get-LogLength
        Send-Cue 'KaleoBench.QuietAuto.Off'
        # Off before the next case asks for on: switches don't queue up.
        if (-not (Wait-Switch $cue $false)) { Fail "$what`: Do not disturb was not switched off within 60 s of being asked for" }
        # With its own timer running the Island stays; there is nothing to wait for.
        if (-not $script:islandTimer) { try { Wait-Until -TimeoutMs 15000 -What 'the Island hidden again' -Condition { -not (Test-Shown 'Kaleo Dock Island') } | Out-Null } catch { Note "  the Island still shows 15 s after Do not disturb went off" } }
    }
    Start-Sleep -Milliseconds 800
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
        try {
            Wait-Until -TimeoutMs 3000 -What 'the dock under the full-screen window' -Condition { (Get-WindowAtPoint $tile.X $tile.Y) -eq $full.Hwnd } | Out-Null
        } catch { }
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
        try {
            Wait-Until -TimeoutMs 3000 -What 'the dock under the full-screen window' -Condition { (Get-WindowAtPoint $tile.X $tile.Y) -eq $full.Hwnd } | Out-Null
        } catch { }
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
        try {
            Wait-Until -TimeoutMs 3000 -What 'the dock under the full-screen window' -Condition { (Get-WindowAtPoint $tile.X $tile.Y) -eq $full.Hwnd } | Out-Null
        } catch { }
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

$null = Install-Dock $Installer
$bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
$scenario = 'renderer-limit,quiet-auto,toast-cue,island-timer-cue' + $(if ($Expect -eq 'caught') { ',fullscreen-ignored' } else { '' })
$w = [KaleoCi.Native]::GetSystemMetrics(0); $h = [KaleoCi.Native]::GetSystemMetrics(1)
Note "### Full screen ($Expect): the screen is $w x $h, the test build runs with $scenario"
$run = Start-Dock $bench $scenario
$script:dockPid = [KaleoCi.Full]::PidOf((Get-DockHwnd))
$edgeWas = Get-DockEdge
try {
    Wait-Until -TimeoutMs 120000 -What 'Windows saying how Do not disturb stands' -Condition { (Read-LogSince 0) -match 'quiet: ready' } | Out-Null
    Start-IslandTimer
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
    try { Send-Cue 'KaleoBench.QuietAuto.Off' } catch { }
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
