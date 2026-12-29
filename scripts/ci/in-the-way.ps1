# "Hide the dock: when a window is in the way", on real Windows (Figma
# "Auto-hide - motion and rules"). Each case runs $Runs times, and any
# failure fails the job. What the dock does is read from Windows, not from
# its log:
#
# - it starts to leave: its shadow window goes, before the glass moves;
# - it is gone: its window is clipped to the strip at the screen edge;
# - it starts to come back: that clip opens;
# - it is back: the shadow is there again.
#
# A window is in the way for 120 ms before the dock starts to leave
# (autohide.rs, IN_THE_WAY_FOR), and the slide takes about 0.3 s (the
# Island's close spring, 640/50): the dock is gone within 600 ms.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [int]$Runs = 20,
    [int]$SampleSeconds = 30
)
. "$PSScriptRoot\Kaleo.ps1"
# Idle and memory are measured with the Island as everybody has it, on
# Automatic, not as the other checks hold it (Kaleo.ps1, KD-419).
Remove-Item Env:\KALEO_ISLAND -ErrorAction SilentlyContinue
. "$PSScriptRoot\Win32.ps1"
. "$PSScriptRoot\Memory.ps1"
Add-Type -Path (Join-Path $PSScriptRoot 'Wakes.cs')
Add-Type -TypeDefinition @'
using System;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
namespace KaleoCi {
public static class InTheWay {
    [StructLayout(LayoutKind.Sequential)] struct RECT { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] static extern int GetWindowRgnBox(IntPtr hwnd, out RECT box);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
    static readonly Stopwatch Clock = new Stopwatch();
    public static IntPtr Dock, Shadow;
    // The strip a hidden dock keeps is 2 px (autohide.rs, STRIP_PX).
    public static bool Strip() {
        RECT box;
        return GetWindowRgnBox(Dock, out box) >= 2 && box.Bottom - box.Top <= 2;
    }
    [DllImport("user32.dll")] static extern bool MoveWindow(IntPtr hwnd, int x, int y, int w, int h, bool paint);
    // Has the window at one top for `ms`, then at another. Says how long it
    // was there at most: from before the first move to after the second.
    public static double Pass(IntPtr hwnd, int x, int over, int off, int w, int h, int ms) {
        var clock = Stopwatch.StartNew();
        MoveWindow(hwnd, x, over, w, h, true);
        while (clock.Elapsed.TotalMilliseconds < ms) Thread.SpinWait(200);
        MoveWindow(hwnd, x, off, w, h, true);
        return clock.Elapsed.TotalMilliseconds;
    }
    public static bool ShadowShown() { return IsWindowVisible(Shadow); }
    public static void Start() { Clock.Restart(); }
    // Since Start: when the dock starts to leave (or come back) and when it
    // has. -1: not within `limit` ms.
    // What the dock's region was when the last Wait saw it begin: kind
    // (0 error, 1 empty, 2 one rectangle, 3 more) and box, and whether the
    // shadow showed. A dock that starts to come in has a region taller than
    // the strip; anything else is named, not taken for it.
    public static string Seen = "";
    public static string Region() {
        RECT box;
        int kind = GetWindowRgnBox(Dock, out box);
        return "region kind " + kind + " box " + box.Left + "," + box.Top + "-" + box.Right + "," + box.Bottom + ", shadow " + (ShadowShown() ? "shown" : "hidden");
    }
    public static double[] Wait(bool leaves, int limit) {
        double began = -1;
        Seen = "";
        while (Clock.ElapsedMilliseconds < limit) {
            if (began < 0 && (leaves ? !ShadowShown() : !Strip())) { began = Clock.Elapsed.TotalMilliseconds; Seen = Region(); }
            if (began >= 0 && (leaves ? Strip() : ShadowShown())) return new[] { began, Clock.Elapsed.TotalMilliseconds };
            Thread.Sleep(1);
        }
        return new[] { began, -1 };
    }
    // Whether the dock stays as it is for `ms`.
    public static bool Stays(bool away, int ms) {
        var clock = Stopwatch.StartNew();
        while (clock.ElapsedMilliseconds < ms) {
            if (away ? !Strip() : (Strip() || !ShadowShown())) return false;
            Thread.Sleep(2);
        }
        return true;
    }
    delegate bool EnumProc(IntPtr hwnd, IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc proc, IntPtr data);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr hwnd, StringBuilder name, int max);
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr hwnd, int attribute, out int value, int size);
    [DllImport("dwmapi.dll", EntryPoint = "DwmGetWindowAttribute")] static extern int DwmGetFrame(IntPtr hwnd, int attribute, out RECT value, int size);
    // The classes of the windows on screen whose box overlaps this one.
    public static string Over(int left, int top, int right, int bottom) {
        var found = new StringBuilder();
        EnumWindows((hwnd, data) => {
            int cloaked;
            RECT frame;
            if (!IsWindowVisible(hwnd) || (DwmGetWindowAttribute(hwnd, 14, out cloaked, 4) == 0 && cloaked != 0)) return true;
            if (DwmGetFrame(hwnd, 9, out frame, 16) != 0) return true;
            if (frame.Left >= right || frame.Right <= left || frame.Top >= bottom || frame.Bottom <= top) return true;
            var name = new StringBuilder(128);
            GetClassNameW(hwnd, name, 128);
            found.Append(name).Append("; ");
            return true;
        }, IntPtr.Zero);
        return found.ToString();
    }
    // The Windows key alone (0), or with another.
    public static void WithWin(byte key) {
        keybd_event(0x5B, 0, 1, UIntPtr.Zero);
        if (key != 0) {
            keybd_event(key, 0, 0, UIntPtr.Zero);
            keybd_event(key, 0, 2, UIntPtr.Zero);
        }
        keybd_event(0x5B, 0, 3, UIntPtr.Zero);
    }
    public static void Press(byte key) {
        keybd_event(key, 0, 0, UIntPtr.Zero);
        keybd_event(key, 0, 2, UIntPtr.Zero);
    }
}
}
'@

$SW_MAXIMIZE = 3; $SW_MINIMIZE = 6; $SW_RESTORE = 9
$W = 420; $H = 260
$awayX = 100; $awayY = 60
$rows = [ordered]@{}
$failures = @()

function Move-Window([IntPtr]$Hwnd, [int]$X, [int]$Y) { [void][KaleoCi.Native]::MoveWindow($Hwnd, $X, $Y, $W, $H, $true) }

# Where a window's top goes so that the box Windows draws ends at $Bottom.
function Get-TopFor([IntPtr]$Hwnd, [int]$Bottom) {
    return $Bottom - $H + ((Get-WindowRect $Hwnd).Bottom - (Get-FrameBounds $Hwnd).Bottom)
}

# Drags the window down to just above the dock, a step a frame, as a hand
# does. The next move is the one that reaches the dock.
function Move-NearDock([IntPtr]$Hwnd, [int]$X) {
    $to = Get-TopFor $Hwnd ($glass.Top - 12)
    foreach ($step in 1..10) {
        Move-Window $Hwnd $X (40 + [int](($to - 40) * $step / 10))
        Start-Sleep -Milliseconds 16
    }
}

# Both windows at the top of the screen, the pointer away, the dock shown.
# -Settle is for the first reset only: the two windows have just opened
# where Windows put them, maybe over the dock, which may still be leaving
# for one when they move away. There the dock gets a few tries within 6 s
# to be back and calm for 300 ms. Every later reset is strict.
function Reset-Desktop([switch]$Settle) {
    [void][KaleoCi.Native]::SetCursorPos($awayX, $awayY)
    foreach ($hwnd in $one, $two) {
        # Twice: a minimised window that was maximised comes back maximised
        # first. Left maximised, a later maximise changes nothing and the
        # case has no window in the dock's way (runs 2, 4, 6... on 2530f598).
        [void][KaleoCi.Native]::ShowWindow($hwnd, $SW_RESTORE)
        [void][KaleoCi.Native]::ShowWindow($hwnd, $SW_RESTORE)
    }
    Move-Window $one 140 40
    Move-Window $two 580 40
    if ($Settle) {
        $clock = [Diagnostics.Stopwatch]::StartNew()
        $tries = 0
        while ($clock.ElapsedMilliseconds -lt 6000) {
            $tries++
            $back = -not [KaleoCi.InTheWay]::Strip() -and [KaleoCi.InTheWay]::ShadowShown()
            if ($back -and [KaleoCi.InTheWay]::Stays($false, 300)) {
                if ($tries -gt 1) { Write-Host "  the dock settled after the windows opened, on try $tries ($($clock.ElapsedMilliseconds) ms)" }
                return
            }
            Start-Sleep -Milliseconds 100
        }
        throw "the dock did not settle with nothing in its way within 6 s of the windows opening, $tries tries: $([KaleoCi.InTheWay]::Region())"
    }
    Wait-Until -TimeoutMs 6000 -What 'the dock back on screen' -Condition { -not [KaleoCi.InTheWay]::Strip() -and [KaleoCi.InTheWay]::ShadowShown() } | Out-Null
    if (-not [KaleoCi.InTheWay]::Stays($false, 300)) { throw "the dock did not stay with nothing in its way: $([KaleoCi.InTheWay]::Region())" }
}

# Brings the hidden dock in at the screen's edge, all the way.
function Show-DockAtEdge {
    [KaleoCi.InTheWay]::Start()
    Send-PointerTo $icon.X ($screenH - 1)
    if ([KaleoCi.InTheWay]::Wait($false, 3000)[1] -lt 0) { throw 'the edge did not bring the dock in' }
}

function Get-PreviewHwnd { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock previews') }
function Test-PreviewsShown {
    $p = Get-PreviewHwnd
    return $p -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($p)
}

# Notepad's icon in the dock: the test's own windows are open under it.
function Get-AppIcon {
    $button = New-Object Windows.Automation.PropertyCondition(
        [Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
    $all = @([Windows.Automation.AutomationElement]::FromHandle([KaleoCi.InTheWay]::Dock).FindAll([Windows.Automation.TreeScope]::Descendants, $button))
    $app = $all | Where-Object { $_.Current.Name -match 'Notepad' } | Select-Object -First 1
    if ($null -eq $app) { throw "Notepad's icon is not in the dock: $(($all | ForEach-Object { $_.Current.Name }) -join ' | ')" }
    $r = $app.Current.BoundingRectangle
    return [pscustomobject]@{ X = [int]($r.X + $r.Width / 2); Y = [int]($r.Y + $r.Height / 2) }
}

# Has the first window over the dock and the dock gone.
function Cover-Dock {
    Move-NearDock $one $overX
    [KaleoCi.InTheWay]::Start()
    Move-Window $one $overX (Get-TopFor $one ($glass.Top + 20))
    return [KaleoCi.InTheWay]::Wait($true, 3000)
}

function Assert-Between([double]$Ms, [double]$From, [double]$To, [string]$What) {
    $seen = [KaleoCi.InTheWay]::Seen
    if ($Ms -lt $From -or $Ms -gt $To) { throw "$What after $([math]::Round($Ms)) ms, not $From to $To$(if ($seen) { " ($seen then)" })" }
}

function Assert-Gone([double[]]$Times, [string]$What) {
    # The clock starts before the window moves, so never too early.
    Assert-Between $Times[0] 120 600 "$What`: the dock started to leave"
    Assert-Between $Times[1] 0 600 "$What`: the dock was gone"
}

function Assert-OnTop {
    $x = [int](($glass.Left + $glass.Right) / 2); $y = [int](($glass.Top + $glass.Bottom) / 2)
    if ((Get-WindowAtPoint $x $y) -ne [KaleoCi.InTheWay]::Dock) { throw 'the dock came in, but not over the window' }
}

# Runs one case $Runs times. $Do returns the time it is judged by.
function Test-Case([string]$Name, [scriptblock]$Do) {
    $times = @()
    foreach ($run in 1..$Runs) {
        try {
            Reset-Desktop
            $times += [math]::Round((& $Do))
        } catch {
            $script:failures += "$Name, run $run`: $_"
            Write-Host "  $Name, run $run`: $_"
        }
    }
    $sorted = @($times | Sort-Object)
    $script:rows[$Name] = if ($sorted.Count) { "$($sorted.Count) of $Runs | $($sorted[0]) | $($sorted[[int][math]::Floor($sorted.Count / 2)]) | $($sorted[-1])" } else { "0 of $Runs | | |" }
    Write-Host "$Name | $($script:rows[$Name])"
}

# The share of all CPUs the dock's processes use over $Seconds, and how
# often the watch's own thread woke.
function Measure-Cpu([int]$RootId, [int]$Seconds, [scriptblock]$While = { Start-Sleep -Milliseconds 250 }) {
    $tree = @(Get-DockProcessTree $RootId)
    $pids = [int[]]@($tree | ForEach-Object { [int]$_.ProcessId })
    $spent = { ($pids | ForEach-Object { (Get-Process -Id $_ -ErrorAction SilentlyContinue).TotalProcessorTime.TotalMilliseconds } | Measure-Object -Sum).Sum }
    $threads = [KaleoCi.Wakes]::Take($pids)
    $before = & $spent
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ($clock.Elapsed.TotalSeconds -lt $Seconds) { & $While }
    $ms = $clock.Elapsed.TotalMilliseconds
    $after = & $spent
    $watch = @([KaleoCi.Wakes]::Since($threads, $pids) | Where-Object Name -eq 'in-the-way')
    return [pscustomobject]@{
        Percent = [math]::Round(100 * ($after - $before) / ($ms * [Environment]::ProcessorCount), 3)
        WatchWakes = [math]::Round((($watch | Measure-Object Wakes -Sum).Sum ?? 0) / ($ms / 1000), 1)
        WatchMegaCycles = [math]::Round((($watch | Measure-Object MegaCycles -Sum).Sum ?? 0) / ($ms / 1000), 2)
    }
}

function Open-Window {
    $process = Start-Process notepad -PassThru
    Wait-Until -What 'the test window' -Condition { $process.Refresh(); $process.MainWindowHandle -ne [IntPtr]::Zero } | Out-Null
    return $process
}

$null = Install-Dock $Installer
$dock = Find-InstalledDock
$settingsFile = Join-Path $script:DataDir 'settings.json'
$run = $null
$opened = @()
try {
    # A first start writes the settings, then the mode goes in.
    $run = Start-Dock $dock
    Wait-Until -What 'settings.json' -Condition { Test-Path $settingsFile } | Out-Null
    Stop-Dock $dock $run.Process
    $run = $null
    $settings = Get-Content $settingsFile -Raw | ConvertFrom-Json
    $settings.dock | Add-Member -NotePropertyName hide -NotePropertyValue 'inTheWay' -Force
    Set-Content -Path $settingsFile -Value ($settings | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM

    [void][KaleoCi.Native]::SetCursorPos($awayX, $awayY)
    $run = Start-Dock $dock
    [KaleoCi.InTheWay]::Dock = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock')
    Wait-Until -What "the dock's shadow" -Condition {
        $shadow = Get-ShadowWindow
        [KaleoCi.InTheWay]::Shadow = $shadow
        $shadow -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($shadow)
    } | Out-Null
    # Waited for: right after a start the page may not have told Windows yet
    # what is in it, and one look gave up all ten cases (KD-615, run
    # 52172500922).
    $asked = [Diagnostics.Stopwatch]::StartNew()
    $script:glassIs = $null
    Wait-Until -TimeoutMs 8000 -What "the dock's glass, right after its shadow" -Condition { $script:glassIs = Get-DockGlassRect; $null -ne $script:glassIs } | Out-Null
    $glass = $script:glassIs
    Write-Host "the dock's glass was found $($asked.ElapsedMilliseconds) ms after its shadow"
    $screenH = [KaleoCi.Native]::GetSystemMetrics(1)
    $middle = [int](($glass.Left + $glass.Right) / 2)
    $overX = $middle - [int]($W / 2)
    # Past start-up, whose first hide waits 1.5 s.
    Start-Sleep -Seconds 3
    # KD-067: a dock that hides for a window in the way keeps no room, as
    # with "Always": windows use the whole screen.
    $work = Get-WorkArea
    if ($work.Bottom -ne $work.ScreenHeight) {
        throw "the dock kept room with 'When a window is in the way': the work area ends at $($work.Bottom) of $($work.ScreenHeight)"
    }
    $opened = @((Open-Window), (Open-Window))
    $one = $opened[0].MainWindowHandle
    $two = $opened[1].MainWindowHandle

    Reset-Desktop -Settle
    $icon = Get-AppIcon
    # Its box ends where the dock's begins. The invisible border Windows
    # puts round it reaches over the dock, and must not count.
    Move-Window $one $overX (Get-TopFor $one $glass.Top)
    if (-not [KaleoCi.InTheWay]::Stays($false, 1500)) { throw 'the dock left for a window that only touches its box' }

    Test-Case 'A window reaches the dock: it starts to leave' {
        $times = Cover-Dock
        Assert-Gone $times 'the window reached the dock'
        $times[0]
    }
    Test-Case 'A window there for 40 ms: the dock stays' {
        # A slow runner can hold the window there for longer, and the dock
        # may leave then: that try says nothing, so it is made again.
        foreach ($try in 1..5) {
            Reset-Desktop
            Move-NearDock $one $overX
            $over = Get-TopFor $one ($glass.Top + 20)
            $off = Get-TopFor $one ($glass.Top - 12)
            $there = [KaleoCi.InTheWay]::Pass($one, $overX, $over, $off, $W, $H, 40)
            $stays = [KaleoCi.InTheWay]::Stays($false, 1500)
            if ($there -lt 100) { break }
        }
        if ($there -ge 100) { throw "five tries, and the window was never there for less than 100 ms: $([math]::Round($there)) ms" }
        if (-not $stays) { throw "the dock left for a window that was there for $([math]::Round($there)) ms" }
        $there
    }
    Test-Case 'The window moves off: the dock starts to come back' {
        Assert-Gone (Cover-Dock) 'the window reached the dock'
        [KaleoCi.InTheWay]::Start()
        Move-Window $one $overX 40
        $times = [KaleoCi.InTheWay]::Wait($false, 4000)
        Assert-Between $times[0] 700 1200 'the dock started to come back'
        if ($times[1] -lt 0) { throw 'the dock never finished coming back' }
        $times[0]
    }
    Test-Case 'The pointer rests on the edge: it comes in over the window' {
        Assert-Gone (Cover-Dock) 'the window reached the dock'
        [KaleoCi.InTheWay]::Start()
        Send-PointerTo $middle ($screenH - 1)
        $times = [KaleoCi.InTheWay]::Wait($false, 3000)
        Assert-Between $times[0] 100 600 'the dock started to come in'
        Assert-OnTop
        [KaleoCi.InTheWay]::Start()
        Send-PointerTo $awayX $awayY
        $left = [KaleoCi.InTheWay]::Wait($true, 4000)
        # HIDE_AFTER, 300 ms (KD-414); a slow runner's half a second on top.
        Assert-Between $left[0] 250 800 'the pointer left, the dock started to leave'
        $times[0]
    }
    Test-Case "The pointer goes from an app's icon to its menu: the dock stays, and leaves after it" {
        Assert-Gone (Cover-Dock) 'the window reached the dock'
        Show-DockAtEdge
        Send-Click $icon.X $icon.Y $true
        # Off the dock at once, before the menu is there.
        Send-PointerTo $icon.X ($glass.Top - 60)
        $clock = [Diagnostics.Stopwatch]::StartNew()
        while (-not (Test-MenuShown)) {
            if ([KaleoCi.InTheWay]::Strip()) { throw "the dock left after $($clock.ElapsedMilliseconds) ms, before the menu was there" }
            if ($clock.ElapsedMilliseconds -gt 5000) { throw 'no menu opened' }
            Start-Sleep -Milliseconds 5
        }
        $opened = $clock.ElapsedMilliseconds
        if (-not [KaleoCi.InTheWay]::Stays($false, 1500)) { throw 'the dock left with its menu open' }
        [KaleoCi.InTheWay]::Start()
        [KaleoCi.InTheWay]::Press(0x1B)
        $left = [KaleoCi.InTheWay]::Wait($true, 4000)
        Assert-Between $left[0] 0 900 'the menu closed, the dock started to leave'
        $opened
    }
    Test-Case "The pointer goes from an app's icon to its previews: the dock stays, and leaves after it" {
        Assert-Gone (Cover-Dock) 'the window reached the dock'
        Show-DockAtEdge
        Send-PointerTo $icon.X $icon.Y
        Wait-Until -TimeoutMs 5000 -What 'the previews' -Condition { Test-PreviewsShown } | Out-Null
        Start-Sleep -Milliseconds 300
        # Over the gap and onto the card, as a hand moves: 150 ms.
        $card = Get-WindowRect (Get-PreviewHwnd)
        $to = [int](($card.Top + $card.Bottom) / 2)
        foreach ($step in 1..10) {
            Send-PointerTo $icon.X ([int]($icon.Y + ($to - $icon.Y) * $step / 10))
            Start-Sleep -Milliseconds 15
        }
        if (-not [KaleoCi.InTheWay]::Stays($false, 1500)) { throw 'the dock left with the pointer on its previews' }
        [KaleoCi.InTheWay]::Start()
        Send-PointerTo $awayX $awayY
        $left = [KaleoCi.InTheWay]::Wait($true, 4000)
        # The previews close 250 ms after the pointer, the dock looks every
        # 300 ms.
        Assert-Between $left[0] 200 1200 'the pointer left the previews, the dock started to leave'
        $left[0]
    }
    Test-Case 'The Windows key: it comes in over the window' {
        Assert-Gone (Cover-Dock) 'the window reached the dock'
        [KaleoCi.InTheWay]::Start()
        [KaleoCi.InTheWay]::WithWin(0)
        try {
            $times = [KaleoCi.InTheWay]::Wait($false, 2000)
            Assert-Between $times[0] 0 600 'the dock started to come in'
        } finally {
            [KaleoCi.InTheWay]::Press(0x1B) # Esc closes Start
            Start-Sleep -Milliseconds 300
        }
        $times[0]
    }
    Test-Case 'A window maximised: it starts to leave' {
        [KaleoCi.InTheWay]::Start()
        [void][KaleoCi.Native]::ShowWindow($one, $SW_MAXIMIZE)
        $times = [KaleoCi.InTheWay]::Wait($true, 3000)
        # Windows sizes the window before it says so.
        Assert-Between $times[0] 120 850 'maximised: the dock started to leave'
        Assert-Between $times[1] 0 850 'maximised: the dock was gone'
        # No room is kept, and nothing resizes when the dock comes in.
        $before = Get-FrameBounds $one
        if ($before.Bottom -lt $screenH) { throw "a maximised window ends at $($before.Bottom), not at the screen's edge $screenH" }
        Send-PointerTo $middle ($screenH - 1)
        [KaleoCi.InTheWay]::Start()
        if ([KaleoCi.InTheWay]::Wait($false, 3000)[1] -lt 0) { throw 'the edge did not bring the dock in over the maximised window' }
        $after = Get-FrameBounds $one
        if ($after.Bottom -ne $before.Bottom -or $after.Top -ne $before.Top) { throw 'the maximised window was resized as the dock came in' }
        $times[0]
    }
    Test-Case 'That window minimised: the dock starts to come back' {
        [KaleoCi.InTheWay]::Start()
        [void][KaleoCi.Native]::ShowWindow($one, $SW_MAXIMIZE)
        if ([KaleoCi.InTheWay]::Wait($true, 3000)[1] -lt 0) { throw 'maximised: the dock did not leave' }
        [KaleoCi.InTheWay]::Start()
        [void][KaleoCi.Native]::ShowWindow($one, $SW_MINIMIZE)
        $times = [KaleoCi.InTheWay]::Wait($false, 4000)
        Assert-Between $times[0] 700 1400 'minimised: the dock started to come back'
        $times[0]
    }
    Test-Case 'Two windows, one moves off: it stays away' {
        Assert-Gone (Cover-Dock) 'the window reached the dock'
        Move-Window $two ($overX + 60) (Get-TopFor $two ($glass.Top + 20))
        Start-Sleep -Milliseconds 100
        Move-Window $one $overX 40
        if (-not [KaleoCi.InTheWay]::Stays($true, 1500)) { throw 'the dock came back with a window still in its way' }
        [KaleoCi.InTheWay]::Start()
        Move-Window $two 580 40
        $times = [KaleoCi.InTheWay]::Wait($false, 4000)
        Assert-Between $times[0] 700 1200 'the second window moved off, the dock started to come back'
        $times[0]
    }

    # With nothing in the way, what the Windows key opens leaves the dock be.
    # What came up is printed: a pane this Windows doesn't have proves
    # nothing, and a new class name is the first thing to look for.
    $panes = [ordered]@{ Start = 0; Search = 0x53; 'Quick settings' = 0x41; Notifications = 0x4E; 'Task view' = 0x09; Clipboard = 0x56; Widgets = 0x57 }
    foreach ($pane in $panes.Keys) {
        try {
            Reset-Desktop
            [KaleoCi.InTheWay]::WithWin([byte]$panes[$pane])
            $stays = [KaleoCi.InTheWay]::Stays($false, 2000)
            Write-Host "  $pane | over the dock: $([KaleoCi.InTheWay]::Over($glass.Left, $glass.Top, $glass.Right, $glass.Bottom))"
            if (-not $stays) { throw "the dock left as Windows opened: $pane" }
        } catch { $failures += "$_" }
        [KaleoCi.InTheWay]::Press(0x1B)
        Start-Sleep -Milliseconds 600
    }

    # Nothing moves: nothing may wake. Then the pointer alone, which
    # Windows tells every such watch about; that one is only reported.
    Reset-Desktop
    Start-Sleep -Seconds 15
    $idle = Measure-Cpu $run.Process.Id $SampleSeconds
    $script:step = 0
    $pointer = Measure-Cpu $run.Process.Id 10 {
        $script:step++
        [void][KaleoCi.Native]::SetCursorPos(100 + ($script:step % 300), 330)
        Start-Sleep -Milliseconds 8
    }
    if ($idle.Percent -ge 1) { $failures += "idle CPU with the mode on: $($idle.Percent)%, the budget is 1%" }
    # Its last look after a change is 0.5 s later, and then nothing.
    if ($idle.WatchWakes -gt 5) { $failures += "the watch woke $($idle.WatchWakes) times a second with nothing moving" }
    if ($run.Process.HasExited) { $failures += 'the dock ended during the test' }
} finally {
    Get-Content $script:LogFile -Tail 40 -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "  log | $_" }
    foreach ($process in $opened) { if (-not $process.HasExited) { $process | Stop-Process -Force -ErrorAction SilentlyContinue } }
    if ($run -and -not $run.Process.HasExited) { Stop-Dock $dock $run.Process }
}

@"
### The dock hides when a window is in the way

| Case | Passed | Fastest, ms | Median, ms | Slowest, ms |
|---|---|---|---|---|
$(($rows.GetEnumerator() | ForEach-Object { "| $($_.Key) | $($_.Value) |" }) -join "`n")

| With the mode on | CPU, % of all | The watch's wakes a second | Its million cycles a second |
|---|---|---|---|
| Nothing moves ($SampleSeconds s) | $($idle.Percent) | $($idle.WatchWakes) | $($idle.WatchMegaCycles) |
| The pointer moves (10 s) | $($pointer.Percent) | $($pointer.WatchWakes) | $($pointer.WatchMegaCycles) |

"@ | Tee-Object -Variable summary | Out-File -Append $env:GITHUB_STEP_SUMMARY
Write-Host $summary
if ($failures.Count) { throw "$($failures.Count) failed:`n$($failures -join "`n")" }
