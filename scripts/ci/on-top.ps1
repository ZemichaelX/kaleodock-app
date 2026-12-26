# The dock keeps its place on top of the plain windows (KD-405), on real
# Windows. On the owner's PC the hidden dock came in under a maximised
# window, or not at all, and the Island went: Windows said busy, the word it
# also has for a game, and the dock stepped back. The runner's Windows never
# says it for these, so the test build gives that answer itself
# (shell=busy), with the dock hiding by itself. In each case the Island has
# to be there, and at the screen's edge the dock comes in on top and takes a
# right-click:
#
# - the bare desktop in front;
# - a maximised window that draws its own title bar;
# - a clear topmost window that takes clicks over that one, as a screenshot
#   being picked or a recorder's;
# - a topmost tool window over it, solid by every other style;
# - the same as such a window goes: the dock and the Island are there
#   within a second, with the same window in front all along;
#
# and the net under it: the check takes the dock's place away itself, the
# way any program can (SetWindowPos with HWND_NOTOPMOST), and looks at what
# Windows says is at the dock's place:
#
# - a plain window clicked over the dock;
# - the same after a clear window over the whole screen came and went;
# - the dock hidden, a maximised window in front: it comes in at the
#   screen's edge over that window;
# and, for this build only:
# - its place taken again and again: it takes it back at most ten times,
#   says so once and rests. Hidden, its strip at the edge is back on top
#   within two seconds all the same, once a second at most, and the pointer
#   at the edge brings it in; also when its place is taken once more while
#   it rests, and nothing else happens until the rest is over (KD-425);
# - the same with the dock on screen: it rests, and has its place again
#   when the 30 s are over, with nothing else happening;
# - an open menu stays over the dock as the dock takes its place back.
#
# -Expect caught runs the test build with the faults put back (on-top-once:
# the dock asks once and never looks, and busy always counts) and passes
# only if every case it judged went red. A case this PC can't set up is NOT
# JUDGED, which is not a pass: either run fails for it, and the last line
# names them. What Snipping Tool's windows look like is printed at the end.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$BenchDir,
    [ValidateSet('clean', 'caught')] [string]$Expect = 'clean'
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
namespace KaleoCi {
public static class Order {
    [DllImport("user32.dll", SetLastError = true)] static extern bool SetWindowPos(IntPtr hwnd, IntPtr after, int x, int y, int w, int h, uint flags);
    [DllImport("user32.dll")] static extern int GetWindowLongW(IntPtr hwnd, int index);
    // HWND_NOTOPMOST; SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE.
    public static bool TakePlace(IntPtr dock) { return SetWindowPos(dock, new IntPtr(-2), 0, 0, 0, 0, 0x13); }
    // GWL_EXSTYLE, WS_EX_TOPMOST.
    public static bool Topmost(IntPtr hwnd) { return (GetWindowLongW(hwnd, -20) & 0x8) != 0; }
    // GWL_STYLE.
    public static uint StyleOf(IntPtr hwnd) { return unchecked((uint)GetWindowLongW(hwnd, -16)); }
    [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr hwnd);
    delegate bool EnumProc(IntPtr hwnd, IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc proc, IntPtr data);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr hwnd, StringBuilder text, int max);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr hwnd, StringBuilder name, int max);
    [DllImport("user32.dll")] static extern bool GetLayeredWindowAttributes(IntPtr hwnd, out uint key, out byte alpha, out uint flags);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hwnd, out Box box);
    [DllImport("user32.dll")] static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
    [StructLayout(LayoutKind.Sequential)] struct Box { public int Left, Top, Right, Bottom; }
    public static string ClassOf(IntPtr hwnd) { var name = new StringBuilder(128); GetClassNameW(hwnd, name, 128); return name.ToString(); }
    static string TitleOf(IntPtr hwnd) { var text = new StringBuilder(256); GetWindowTextW(hwnd, text, 256); return text.ToString(); }
    // Every shown top-level window.
    public static IntPtr[] Shown() {
        var found = new System.Collections.Generic.List<IntPtr>();
        EnumWindows((hwnd, data) => { if (IsWindowVisible(hwnd)) found.Add(hwnd); return true; }, IntPtr.Zero);
        return found.ToArray();
    }
    public static IntPtr Find(string title, uint pid) {
        foreach (var hwnd in Shown()) {
            uint of;
            GetWindowThreadProcessId(hwnd, out of);
            if (of == pid && TitleOf(hwnd) == title) return hwnd;
        }
        return IntPtr.Zero;
    }
    // Process, class, place, styles and the alpha of a layered window.
    public static string Describe(IntPtr hwnd) {
        if (hwnd == IntPtr.Zero) return "no window";
        uint pid;
        GetWindowThreadProcessId(hwnd, out pid);
        string name;
        try { name = System.Diagnostics.Process.GetProcessById((int)pid).ProcessName; } catch { name = "?"; }
        Box box;
        GetWindowRect(hwnd, out box);
        uint ex = unchecked((uint)GetWindowLongW(hwnd, -20)), key, flags;
        byte alpha;
        string blend = (ex & 0x80000) == 0 ? "" : GetLayeredWindowAttributes(hwnd, out key, out alpha, out flags) ? " layered, alpha " + alpha + " flags " + flags : " layered, an alpha per pixel";
        return name + " '" + ClassOf(hwnd) + "' '" + TitleOf(hwnd) + "' " + box.Left + "," + box.Top + "-" + box.Right + "," + box.Bottom + " style 0x" + StyleOf(hwnd).ToString("x8") + " exstyle 0x" + ex.ToString("x8") + blend;
    }
    // Keys down in this order, up in the other.
    public static void Press(byte[] keys) {
        foreach (var key in keys) keybd_event(key, 0, 0, UIntPtr.Zero);
        for (int i = keys.Length - 1; i >= 0; i--) keybd_event(keys[i], 0, 2, UIntPtr.Zero);
    }
}
}
'@

$script:rows = [System.Collections.Generic.List[string]]::new()
$script:red = [System.Collections.Generic.List[string]]::new()
$script:green = [System.Collections.Generic.List[string]]::new()
$script:unjudged = [System.Collections.Generic.List[string]]::new()
$tookBack = 'it was not on top of the plain windows; it is again'
$rests = "something keeps taking the dock's place on top"
$stripBack = 'its strip at the edge was under a window'

# Where the log stood at the last verdict: what a case that failed did is
# printed with it.
$script:caseFrom = 0
function Say([string]$Word, [string]$Case, [string]$Why) {
    $line = "$Word | $Case | $Why"
    Write-Host "  $line"
    $script:rows.Add($line)
    if ($Word -eq 'FAIL' -and $Expect -eq 'clean') {
        $said = @((Read-LogSince $script:caseFrom) -split "`n" | Where-Object { $_.Trim() })
        Write-Host "    the dock's log of this case, $($said.Count) lines$(if ($said.Count -gt 60) { ', the last 60' }):"
        foreach ($one in $said | Select-Object -Last 60) { Write-Host "    log | $($one.Trim())" }
    }
    $script:caseFrom = Get-LogLength
}
function Pass([string]$Case, [string]$Why) { $script:green.Add($Case); Say 'PASS' $Case $Why }
function Fail([string]$Case, [string]$Why) { $script:red.Add($Case); Say 'FAIL' $Case $Why }
function Skip([string]$Case, [string]$Why) { $script:unjudged.Add($Case); Say 'NOT JUDGED' $Case $Why }

function Get-Dock { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock') }
function Test-DockAt($At) { (Get-WindowAtPoint $At.X $At.Y) -eq (Get-Dock) }
function Get-Lines([long]$From, [string]$Text) { @((Read-LogSince $From) -split "`n" | Where-Object { $_.Contains($Text) }) }

# Whether the dock is at $At for all of 2 s, given 2 s to get there.
function Test-Stays($At) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while (-not (Test-DockAt $At)) {
        if ($clock.ElapsedMilliseconds -gt 2000) { return $false }
        Start-Sleep -Milliseconds 20
    }
    $clock.Restart()
    while ($clock.ElapsedMilliseconds -lt 2000) {
        if (-not (Test-DockAt $At)) { return $false }
        Start-Sleep -Milliseconds 20
    }
    return $true
}

# Takes the dock's place away. $true once it was really gone: Windows shows
# the dock without it, or the dock has already said that it took it back.
function Take-Place([long]$From) {
    $dock = Get-Dock
    $said = @(Get-Lines $From $tookBack).Count
    if (-not [KaleoCi.Order]::TakePlace($dock)) { return $false }
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ($clock.ElapsedMilliseconds -lt 1500) {
        if (-not [KaleoCi.Order]::Topmost($dock)) { return $true }
        if (@(Get-Lines $From $tookBack).Count -gt $said) { return $true }
        Start-Sleep -Milliseconds 10
    }
    return $false
}

# Clicks the plain window's title bar, as the user does: it comes in front.
function Click-Plain($Process) {
    $r = Get-FrameBounds $Process.MainWindowHandle
    Send-Click ([int]($r.Left + 120)) ([int]($r.Top + 12))
    Start-Sleep -Milliseconds 400
    return [KaleoCi.Native]::GetForegroundWindow() -eq $Process.MainWindowHandle
}

function Open-Plain {
    $process = Start-Process notepad -PassThru
    Wait-Until -What 'the plain window' -Condition { $process.Refresh(); $process.MainWindowHandle -ne [IntPtr]::Zero } | Out-Null
    return $process
}

# The plain window over the middle of the dock: its title bar above it.
function Set-OverDock($Process, $At) {
    [void][KaleoCi.Native]::ShowWindow($Process.MainWindowHandle, 9)
    [void][KaleoCi.Native]::MoveWindow($Process.MainWindowHandle, $At.X - 240, $At.Y - 220, 480, 300, $true)
    Start-Sleep -Milliseconds 300
    $r = Get-FrameBounds $Process.MainWindowHandle
    return $r.Left -lt $At.X -and $r.Right -gt $At.X -and $r.Top -lt $At.Y -and $r.Bottom -gt $At.Y
}

function Judge([string]$Case, $At, [string]$What) {
    if (Test-Stays $At) { Pass $Case "the dock is $What" }
    else { Fail $Case "Windows finds another window at the dock's place; the dock is topmost: $([KaleoCi.Order]::Topmost((Get-Dock)))" }
}

function Test-Plain($Plain, $At) {
    $case = 'a plain window clicked over the dock'
    $from = Get-LogLength
    if (-not (Set-OverDock $Plain $At)) { Skip $case 'the plain window did not go over the dock'; return }
    if (-not (Test-DockAt $At)) { Skip $case 'the dock was not on top before the case began'; return }
    if (-not (Take-Place $from)) { Skip $case "Windows did not take the dock's place away"; return }
    if (-not (Click-Plain $Plain)) { Skip $case 'the plain window did not come in front'; return }
    Judge $case $At 'on top of it'
}

function Test-Overlay($Plain, $At) {
    $case = 'a clear window over the whole screen came and went'
    $from = Get-LogLength
    $pwsh = (Get-Process -Id $PID).Path
    $overlay = Start-Process $pwsh -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-Sta', '-File', "`"$(Join-Path $PSScriptRoot 'over-all.ps1')`"", '-Look', 'clear'
    try {
        Wait-Until -TimeoutMs 30000 -What 'the clear window' -Condition { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI over all') -ne [IntPtr]::Zero } | Out-Null
        # Past what the dock does about it: its five looks take 1 s.
        Start-Sleep -Seconds 3
        if (-not (Take-Place $from)) { Skip $case "Windows did not take the dock's place away"; return }
    } catch {
        Skip $case "the clear window did not come up: $_"
        return
    } finally {
        if (-not $overlay.HasExited) { Stop-Process -Id $overlay.Id -Force -ErrorAction SilentlyContinue }
    }
    Start-Sleep -Seconds 2
    if (-not (Set-OverDock $Plain $At)) { Skip $case 'the plain window did not go over the dock'; return }
    if (-not (Click-Plain $Plain)) { Skip $case 'the plain window did not come in front'; return }
    Judge $case $At 'on top of the plain window after it'
}

function Test-Menu($Plain) {
    $case = 'an open menu stays over the dock'
    [void][KaleoCi.Native]::ShowWindow($Plain.MainWindowHandle, 6)
    Start-Sleep -Milliseconds 500
    try {
        $empty = Get-DockEmptyPoint
        [void](Open-ContextMenu $empty.X $empty.Y)
    } catch { Skip $case "no menu opened: $_"; return }
    $from = Get-LogLength
    $menu = Get-MenuWindow
    $before = Get-WindowRect $menu
    if (-not (Take-Place $from)) { Skip $case "Windows did not take the dock's place away" }
    else {
        Start-Sleep -Milliseconds 600
        $after = Get-WindowRect $menu
        if (-not [KaleoCi.Order]::Topmost((Get-Dock))) { Fail $case 'the dock did not take its place back with a menu open' }
        elseif (-not (Test-MenuShown)) { Fail $case 'the menu closed, or the dock lies over it' }
        elseif ("$($before.Left),$($before.Top)" -ne "$($after.Left),$($after.Top)") { Fail $case 'the menu moved' }
        else { Pass $case 'the dock has its place again and the menu is still open over it' }
    }
    Send-Click 100 60
    Start-Sleep -Milliseconds 500
}

function Set-DockHide([string]$Mode) {
    $file = Join-Path $script:DataDir 'settings.json'
    $settings = Get-Content $file -Raw | ConvertFrom-Json
    $settings.dock | Add-Member -NotePropertyName hide -NotePropertyValue $Mode -Force
    Set-Content -Path $file -Value ($settings | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM
}

# The pointer away and the dock gone by itself.
function Wait-Hidden($At) {
    Send-PointerTo 100 60
    try { Wait-Until -TimeoutMs 10000 -What 'the dock hidden' -Condition { -not (Test-DockAt $At) } | Out-Null } catch { return $false }
    # Its slide is over.
    Start-Sleep -Milliseconds 800
    return $true
}

function Test-Reveal($Plain, $At) {
    $case = 'the dock comes in over a maximised window'
    $from = Get-LogLength
    [void][KaleoCi.Native]::ShowWindow($Plain.MainWindowHandle, 3)
    if (-not (Wait-Hidden $At)) { Skip $case 'the dock did not hide by itself'; return }
    if (-not (Take-Place $from)) { Skip $case "Windows did not take the dock's place away"; return }
    if (-not (Click-Plain $Plain)) { Skip $case 'the maximised window did not come in front'; return }
    if ((Get-WindowAtPoint $At.X $At.Y) -ne $Plain.MainWindowHandle) { Skip $case "the maximised window is not at the dock's place"; return }
    Send-PointerTo $At.X ([KaleoCi.Native]::GetSystemMetrics(1) - 1)
    Judge $case $At 'on top of it'
}

# A window of over-all.ps1 with this look: its process and its handle, or
# $null with the reason in $script:whyNot.
function Open-OverAll([string]$Look) {
    $pwsh = (Get-Process -Id $PID).Path
    $app = Start-Process $pwsh -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-Sta', '-File', "`"$(Join-Path $PSScriptRoot 'over-all.ps1')`"", '-Look', $Look
    $script:made = [IntPtr]::Zero
    try {
        Wait-Until -TimeoutMs 30000 -What "the window ($Look)" -Condition {
            $script:made = [KaleoCi.Order]::Find('Kaleo CI over all', [uint32]$app.Id)
            $script:made -ne [IntPtr]::Zero
        } | Out-Null
    } catch { $script:whyNot = "$_"; Close-OverAll $app; return $null }
    return [pscustomobject]@{ Process = $app; Hwnd = $script:made }
}
function Close-OverAll($Process) {
    if ($Process -and -not $Process.HasExited) { Stop-Process -Id $Process.Id -Force -ErrorAction SilentlyContinue }
}

function Test-IslandShown {
    $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock Island')
    return $hwnd -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($hwnd)
}

# Asks the test build for the Island's own timer, so the Island has
# something to show from here on. $true once the dock's log has the ask.
function Send-IslandTimer {
    $from = Get-LogLength
    $script:cue = $null
    try {
        Wait-Until -TimeoutMs 5000 -What "the cue for the Island's timer" -Condition {
            try { $script:cue = [Threading.EventWaitHandle]::OpenExisting('Local\KaleoBench.IslandTimer'); $true } catch { $false }
        } | Out-Null
        [void]$script:cue.Set()
        Wait-Until -TimeoutMs 10000 -What "the Island's timer asked for" -Condition { (Read-LogSince $from) -match 'island: a Scene asks for its timer' } | Out-Null
        return $true
    } catch { return $false } finally { if ($script:cue) { $script:cue.Dispose() } }
}

# One case while Windows says busy, its windows in place and the dock
# hidden: the Island is on the screen, and with the pointer at the edge the
# dock comes in, Windows finds it at its place for 2 s, and a right-click
# on it opens its menu.
function Judge-Busy([string]$Case, $At) {
    $wrong = @()
    try { Wait-Until -TimeoutMs 5000 -What 'the Island' -Condition { Test-IslandShown } | Out-Null } catch { $wrong += 'the Island is not on the screen' }
    Send-PointerTo $At.X ([KaleoCi.Native]::GetSystemMetrics(1) - 1)
    if (-not (Test-Stays $At)) {
        $wrong += "the dock is not at its place, Windows finds $([KaleoCi.Order]::Describe((Get-WindowAtPoint $At.X $At.Y)))"
    } else {
        try {
            $empty = Get-DockEmptyPoint
            [void](Open-ContextMenu $empty.X $empty.Y)
            Send-Click 100 60
            Wait-Until -TimeoutMs 3000 -What 'the menu closed' -Condition { -not (Test-MenuShown) } | Out-Null
        } catch { $wrong += "a right-click on the dock: $_" }
    }
    if (-not (Test-IslandShown)) { $wrong += 'the Island is gone at the end' }
    if ($wrong.Count) { Fail $Case ($wrong -join '; ') } else { Pass $Case 'the dock came in on top, its menu opened and the Island was there' }
}

# A clear window goes and Windows goes on saying busy, the maximised window
# $Frame in front before, during and after: nothing but the window itself
# tells the dock. It and the Island are there within a second, and once the
# dock has hidden again it still comes in at the edge.
function Judge-Gone([string]$Case, $At, [IntPtr]$Frame) {
    $clear = Open-OverAll 'aside'
    if ($null -eq $clear) { Skip $Case "the clear window did not come up: $script:whyNot"; return }
    try {
        Start-Sleep -Seconds 2
        Write-Host "  the clear window: $([KaleoCi.Order]::Describe($clear.Hwnd))"
        $front = [KaleoCi.Native]::GetForegroundWindow()
        if ($front -ne $Frame) { Skip $Case "the maximised window is not in front: $([KaleoCi.Order]::Describe($front))"; return }
        Send-PointerTo $At.X ([KaleoCi.Native]::GetSystemMetrics(1) - 1)
        Start-Sleep -Seconds 2
        Close-OverAll $clear.Process
        $gone = [Diagnostics.Stopwatch]::StartNew()
        $late = @{}
        while ($gone.ElapsedMilliseconds -lt 3000) {
            $now = [int]$gone.ElapsedMilliseconds
            if (-not (Test-DockAt $At)) { $late['the dock is not on top'] = $now }
            if (-not (Test-IslandShown)) { $late['the Island is not on the screen'] = $now }
            if ([KaleoCi.Native]::GetForegroundWindow() -ne $Frame) { $late['front'] = $now }
            Start-Sleep -Milliseconds 20
        }
    } finally { Close-OverAll $clear.Process }
    if ([KaleoCi.Native]::IsWindowVisible($clear.Hwnd)) { Skip $Case 'the clear window is still there'; return }
    if ($late.ContainsKey('front')) { Skip $Case 'another window came in front as the clear one went'; return }
    $wrong = @($late.Keys | Where-Object { $late[$_] -gt 1000 } | ForEach-Object { "$_ $($late[$_]) ms after the clear window went" })
    if ($wrong.Count) { Fail $Case ($wrong -join '; '); return }
    if (-not (Wait-Hidden $At)) { Skip $Case 'the dock did not hide by itself afterwards'; return }
    Judge-Busy $Case $At
}

# A window of over-all.ps1 with this look comes over the whole screen while
# the dock is hidden, topmost and taking the clicks, as a picker does.
function Judge-Under([string]$Case, [string]$Look, $At) {
    if (-not (Wait-Hidden $At)) { Skip $Case 'the dock did not hide by itself'; return }
    $over = Open-OverAll $Look
    if ($null -eq $over) { Skip $Case "the window over it did not come up: $script:whyNot"; return }
    try {
        Start-Sleep -Seconds 2
        Write-Host "  the window over it: $([KaleoCi.Order]::Describe($over.Hwnd))"
        if (-not [KaleoCi.Order]::Topmost($over.Hwnd) -or (Get-WindowAtPoint $At.X $At.Y) -ne $over.Hwnd) { Skip $Case "the window over it does not take the clicks at the dock's place" }
        else { Judge-Busy $Case $At }
    } finally {
        Close-OverAll $over.Process
        Start-Sleep -Seconds 1
    }
}

# The owner's cases (KD-405): what Windows said busy of on that PC while no
# app had the screen. The dock hides by itself, and the test build is given
# the answer. Starts the dock itself and leaves it running in $script:run.
function Test-Busy([string]$Bench, [string]$Scenario, $At) {
    $desktop = 'busy with the bare desktop in front'
    $alone = 'busy over a maximised window with its own title bar'
    $under = 'busy with a clear window that takes clicks over that one'
    $tool = 'busy with a solid tool window over that one'
    $after = 'busy as a clear window goes, the same window in front'
    $from = Get-LogLength
    $script:run = Start-Dock $Bench "$Scenario,island-timer-cue,shell=busy"
    # Past start-up, the first hide and the looks for a full-screen app.
    Start-Sleep -Seconds 5
    $why = if (@(Get-Lines $from "Windows' word on full screen is given").Count -eq 0) { 'the test build did not give the answer busy' }
    elseif (-not (Send-IslandTimer)) { "the test build did not take the cue for the Island's timer" }
    if ($why) { foreach ($case in $desktop, $alone, $under, $tool, $after) { Skip $case $why }; return }

    # The runner keeps a terminal of its own open: every window is put away,
    # and one that isn't says so in the line below.
    (New-Object -ComObject Shell.Application).MinimizeAll()
    Start-Sleep -Milliseconds 1500
    $left = [KaleoCi.Native]::GetForegroundWindow()
    if ([KaleoCi.Order]::ClassOf($left) -notin 'Progman', 'WorkerW') {
        if ((Get-WindowAtPoint 100 60) -eq $left) { [void][KaleoCi.Native]::ShowWindow($left, 6); Start-Sleep -Milliseconds 500 }
        Send-Click 100 60
        Start-Sleep -Milliseconds 800
    }
    $front = [KaleoCi.Native]::GetForegroundWindow()
    if ([KaleoCi.Order]::ClassOf($front) -notin 'Progman', 'WorkerW') { Skip $desktop "the desktop is not in front: $([KaleoCi.Order]::Describe($front))" }
    elseif (-not (Wait-Hidden $At)) { Skip $desktop 'the dock did not hide by itself' }
    else { Judge-Busy $desktop $At }

    $w = [KaleoCi.Native]::GetSystemMetrics(0); $h = [KaleoCi.Native]::GetSystemMetrics(1)
    $frame = $null
    try {
        Send-PointerTo 100 60
        $frame = Open-OverAll 'frame'
        if ($null -eq $frame) { foreach ($case in $alone, $under, $tool, $after) { Skip $case "the maximised window did not come up: $script:whyNot" }; return }
        Start-Sleep -Seconds 1
        $style = [KaleoCi.Order]::StyleOf($frame.Hwnd)
        $box = Get-FrameBounds $frame.Hwnd
        Write-Host "  the window: $([KaleoCi.Order]::Describe($frame.Hwnd)), maximised $([KaleoCi.Order]::IsZoomed($frame.Hwnd)), seen at $($box.Left),$($box.Top)-$($box.Right),$($box.Bottom), on $w x $h"
        # WS_THICKFRAME without all of WS_CAPTION, over the whole screen.
        $staged = [KaleoCi.Order]::IsZoomed($frame.Hwnd) -and ($style -band 0x40000) -ne 0 -and ($style -band 0xC00000) -ne 0xC00000 -and
            $box.Left -le 0 -and $box.Top -le 0 -and $box.Right -ge $w -and $box.Bottom -ge $h
        if (-not $staged) { foreach ($case in $alone, $under, $tool, $after) { Skip $case 'this PC did not make the window as meant (the line above)' }; return }
        if (-not (Wait-Hidden $At)) { Skip $alone 'the dock did not hide by itself' }
        elseif ((Get-WindowAtPoint $At.X $At.Y) -ne $frame.Hwnd) { Skip $alone "the maximised window is not at the dock's place" }
        else { Judge-Busy $alone $At }

        Judge-Under $under 'dimmed' $At
        Judge-Under $tool 'tool' $At
        # The maximised window in front again.
        Send-Click 100 60
        Start-Sleep -Milliseconds 500
        Judge-Gone $after $At $frame.Hwnd
    } finally {
        if ($frame) { Close-OverAll $frame.Process }
        Send-PointerTo 100 60
        foreach ($line in @(Get-Lines $from 'whole screen') | Select-Object -Last 6) { Write-Host "  the dock's log: $("$line".Trim())" }
    }
}

# What Snipping Tool's windows look like to the dock as it picks, for the
# rule on clear windows: read and printed, no verdict. This Windows may not
# have it. As it records it can't be read here.
function Write-Snipping {
    $before = [KaleoCi.Order]::Shown()
    [KaleoCi.Order]::Press([byte[]](0x5B, 0x10, 0x53)) # Win+Shift+S
    Start-Sleep -Seconds 5
    $new = @([KaleoCi.Order]::Shown() | Where-Object { $_ -notin $before })
    if ($new.Count -eq 0) { Write-Host '  NOTE | Win+Shift+S opened no window here: the styles of Snipping Tool are not read' }
    foreach ($hwnd in $new) { Write-Host "  NOTE | after Win+Shift+S: $([KaleoCi.Order]::Describe($hwnd))" }
    [KaleoCi.Order]::Press([byte[]](, 0x1B)) # Esc
    Start-Sleep -Seconds 1
}

# Takes the dock's place 40 times. $true once it has given in and rests;
# $script:rested then runs since that.
function Start-Fight([string]$Case) {
    # Past the five seconds the case before counts in.
    Start-Sleep -Seconds 6
    $from = Get-LogLength
    $dock = Get-Dock
    $refused = 0
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $script:rested = $null
    foreach ($turn in 1..40) {
        if (-not [KaleoCi.Order]::TakePlace($dock)) { $refused++ }
        Start-Sleep -Milliseconds 60
        if (-not $script:rested -and @(Get-Lines $from $rests).Count) { $script:rested = [Diagnostics.Stopwatch]::StartNew() }
    }
    if (-not $script:rested) { $script:rested = [Diagnostics.Stopwatch]::StartNew() }
    $took = [math]::Round($clock.ElapsedMilliseconds / 1000, 1)
    $back = @(Get-Lines $from $tookBack).Count
    $rest = @(Get-Lines $from $rests).Count
    $strip = @(Get-Lines $from $stripBack).Count
    if ($refused -gt 0 -or $back -eq 0) { Skip $Case "Windows refused $refused of 40, and the dock took its place back $back times: nothing to count"; return $false }
    $said = "taken 40 times in $took s, taken back $back times (at most 10), rested $rest time(s) (once), its strip put back $strip time(s) meanwhile"
    if ($back -gt 10 -or $rest -ne 1 -or $strip -gt [math]::Ceiling($took)) { Fail $Case $said; return $false }
    Pass $Case $said
    return $true
}

# The dock hidden and a maximised window in front from here to the end, so
# no change of the window in front tells the dock anything.
function Test-Fight($Plain, $At) {
    $case = 'its place taken again and again'
    if (-not (Wait-Hidden $At)) { Skip $case 'the dock did not hide by itself'; return }
    if (-not (Click-Plain $Plain)) { Skip $case 'the maximised window did not come in front'; return }
    Send-PointerTo 100 60
    if (-not (Start-Fight $case)) { return }
    $dock = Get-Dock
    $edge = [KaleoCi.Native]::GetSystemMetrics(1) - 1

    $case = 'its strip is back on top while it rests'
    $script:dockNow = $dock
    try { Wait-Until -TimeoutMs 2000 -What 'the strip on top' -Condition { [KaleoCi.Order]::Topmost($script:dockNow) } | Out-Null } catch { Write-Host "  $_" }
    $finds = Get-WindowAtPoint $At.X $edge
    if ($finds -eq $dock) { Pass $case "Windows finds it at the edge, $([math]::Round($script:rested.ElapsedMilliseconds / 1000, 1)) s after it gave in" }
    else { Fail $case "2 s later Windows finds $([KaleoCi.Order]::Describe($finds)) at the edge" }

    $case = 'a reveal while it rests'
    if ($script:rested.Elapsed.TotalSeconds -gt 25) { Skip $case 'the rest was nearly over' }
    else {
        Send-PointerTo $At.X $edge
        Judge $case $At 'on top of the maximised window'
    }

    $case = 'the edge after the rest, with nothing else happening'
    if (-not (Wait-Hidden $At)) { Skip $case 'the dock did not hide by itself'; return }
    if ($script:rested.Elapsed.TotalSeconds -gt 28) { Skip $case 'the rest was over before its place was taken once more'; return }
    if (-not [KaleoCi.Order]::TakePlace($dock)) { Skip $case "Windows did not take the dock's place away"; return }
    Start-Sleep -Seconds ([int][math]::Ceiling(33 - $script:rested.Elapsed.TotalSeconds))
    if ([KaleoCi.Native]::GetForegroundWindow() -ne $Plain.MainWindowHandle) { Skip $case 'another window came in front meanwhile'; return }
    Send-PointerTo $At.X $edge
    Judge $case $At 'on top of the maximised window'
}

# The same with the dock on screen all the time, a plain window over it.
function Test-FightShown($Plain, $At) {
    $case = 'its place taken again and again, on screen'
    if (-not (Set-OverDock $Plain $At)) { Skip $case 'the plain window did not go over the dock'; return }
    if (-not (Click-Plain $Plain)) { Skip $case 'the plain window did not come in front'; return }
    if (-not (Start-Fight $case)) { return }
    $dock = Get-Dock
    $case = 'on screen it has its place again after the rest, with nothing else happening'
    Start-Sleep -Seconds 2
    if ([KaleoCi.Order]::Topmost($dock)) { Fail $case 'it says it rests and has its place all the same'; return }
    Start-Sleep -Seconds ([int][math]::Ceiling(33 - $script:rested.Elapsed.TotalSeconds))
    if ([KaleoCi.Native]::GetForegroundWindow() -ne $Plain.MainWindowHandle) { Skip $case 'another window came in front meanwhile'; return }
    Judge $case $At 'on top of the plain window'
}

$null = Install-Dock $Installer
$bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
$scenario = 'renderer-limit' + $(if ($Expect -eq 'caught') { ',on-top-once' })
$run = $null
$plain = $null
try {
    Send-PointerTo 100 60
    $run = Start-Dock $bench $scenario
    Start-Sleep -Seconds 4
    $glass = Get-DockGlassRect
    if ($null -eq $glass) { throw "the dock's glass was not found" }
    $at = [pscustomobject]@{ X = [int](($glass.Left + $glass.Right) / 2); Y = [int](($glass.Top + $glass.Bottom) / 2) }
    Write-Host "The dock keeps its place ($Expect): looked at $($at.X), $($at.Y), the test build runs with $scenario"
    $plain = Open-Plain
    Test-Plain $plain $at
    if ($Expect -eq 'caught') {
        # The fault leaves the dock where the case put it: a new one for
        # each case, so each begins with the dock on top.
        Stop-Dock $bench $run.Process
        $run = Start-Dock $bench $scenario
        Start-Sleep -Seconds 4
    }
    Test-Overlay $plain $at
    if ($Expect -eq 'clean') { Test-FightShown $plain $at; Test-Menu $plain }
    Stop-Dock $bench $run.Process
    Set-DockHide 'always'
    $run = Start-Dock $bench $scenario
    Start-Sleep -Seconds 4
    Test-Reveal $plain $at
    if ($Expect -eq 'clean') { Test-Fight $plain $at }
    [void][KaleoCi.Native]::ShowWindow($plain.MainWindowHandle, 6)
    Stop-Dock $bench $run.Process
    $run = $null
    Test-Busy $bench $scenario $at
    if ($Expect -eq 'clean') { Write-Snipping }
    if ($run -and $run.Process.HasExited) { $script:red.Add('the dock ended'); Say 'FAIL' 'the dock' 'it ended during the check' }
} finally {
    Get-Content $script:LogFile -Tail 40 -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "  log | $_" }
    if ($plain -and -not $plain.HasExited) { Stop-Process -Id $plain.Id -Force -ErrorAction SilentlyContinue }
    if ($run -and -not $run.Process.HasExited) { Stop-Dock $bench $run.Process }
    try { Set-DockHide 'never' } catch { Write-Host "  the dock's hide setting was not put back: $_" }
}

$count = "$($script:unjudged.Count) NOT JUDGED$(if ($script:unjudged.Count) { ": $($script:unjudged -join '; ')" })"
$verdict = if ($Expect -eq 'caught') { "with the fault put back $($script:red.Count) went red as they should, $($script:green.Count) stayed green; $count" }
else { "$($script:green.Count) passed, $($script:red.Count) failed; $count" }
if ($env:GITHUB_STEP_SUMMARY) {
    "### The dock keeps its place on top ($Expect)`n`n| | Case | |`n|---|---|---|`n$(($script:rows | ForEach-Object { "| $_ |" }) -join "`n")`n`n$verdict`n" | Out-File -Append $env:GITHUB_STEP_SUMMARY
}
Write-Host $verdict
$wrong = if ($Expect -eq 'caught') { $script:green.Count } else { $script:red.Count }
if ($wrong -gt 0 -or $script:unjudged.Count -gt 0) { throw $verdict }
