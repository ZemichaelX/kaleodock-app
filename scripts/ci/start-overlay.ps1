# Whether Windows' own taskbar comes up over the dock when Start or search is
# used (KD-675): the owner saw "an overlay" after clicking Start. Windows
# shows its taskbar each time Start opens; rehide.rs hides it at once, and
# after more than ShowRate::MAX shows in five seconds takes it for a fight
# with another tool and leaves it up for 30 s.
#
# Each case acts as a person does, with real mouse and keyboard input. A
# thread of its own asks Windows every millisecond whether its taskbar is
# shown and whether it is what lies on top where it stands. Said for each:
# how often it was shown, the longest time it was on top, and whether the
# dock gave up hiding it. With auto-hide off and on, as users have both.
#
# -OutDir: the first picture of each time the taskbar was on top; also in
# the log as KALEO_SHOT.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [string]$OutDir = (Join-Path $env:RUNNER_TEMP 'start-overlay'),
    # The longest the taskbar may be on top, and no giving up.
    [int]$MostMs = 50
)
. $PSScriptRoot/Kaleo.ps1
. $PSScriptRoot/Win32.ps1
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing
$Uia = [Windows.Automation.AutomationElement]
$Tree = [Windows.Automation.TreeScope]
$null = New-Item -ItemType Directory -Force $OutDir
# The windows-11-arm image opens a prompt for WSL by itself, now and then: its
# window takes the front, and a popup of ours closes for it as for any app.
foreach ($exe in 'wsl.exe', 'wslconfig.exe') {
    $key = "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\$exe"
    $null = New-Item -Force $key
    Set-ItemProperty $key -Name Debugger -Value 'systray.exe'
}
Get-Process wsl -ErrorAction SilentlyContinue | Stop-Process -Force

# What Bitmap and Graphics are built on, in the PowerShells that have it apart.
$under = @('System.Private.Windows.Core.dll', 'System.Private.Windows.GdiPlus.dll' | ForEach-Object { Join-Path $PSHOME $_ } | Where-Object { Test-Path $_ })
Add-Type -ReferencedAssemblies (@('System.Drawing.Common', 'System.Drawing.Primitives', 'System.Collections', 'System.Threading', 'System.Threading.Thread', 'System.Runtime.InteropServices', 'System.Diagnostics.Process', 'System.ComponentModel.Primitives', 'Microsoft.Win32.Primitives') + $under) -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
namespace KaleoCi {
public static class Overlay {
    [StructLayout(LayoutKind.Sequential)] struct RECT { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential)] struct POINT { public int X, Y; }
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowW(string cls, string title);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr parent, IntPtr after, string cls, string title);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(POINT point);
    [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr hwnd, uint flags);
    [DllImport("user32.dll")] static extern int GetSystemMetrics(int index);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr value);
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr hwnd, int attribute, out int value, int size);
    [DllImport("winmm.dll")] static extern uint timeBeginPeriod(uint ms);
    public static IntPtr TopAt(int x, int y) { POINT p; p.X = x; p.Y = y; return GetAncestor(WindowFromPoint(p), 2); }
    public static bool StartOpen() {
        IntPtr hwnd = IntPtr.Zero;
        while ((hwnd = FindWindowExW(IntPtr.Zero, hwnd, "Windows.UI.Core.CoreWindow", null)) != IntPtr.Zero) {
            int cloaked;
            if (!IsWindowVisible(hwnd) || DwmGetWindowAttribute(hwnd, 14, out cloaked, 4) != 0 || cloaked != 0) continue;
            uint pid; GetWindowThreadProcessId(hwnd, out pid);
            try { var name = Process.GetProcessById((int)pid).ProcessName; if (name == "StartMenuExperienceHost" || name == "SearchHost" || name == "SearchApp") return true; } catch (ArgumentException) {}
        }
        return false;
    }
    public sealed class Span { public double From, To; public string Where; public double Ms { get { return To - From; } } }
    public static readonly List<Span> Shown = new List<Span>(), OnTop = new List<Span>();
    public static int Looks; public static double WorstGap;
    static volatile bool stop; static Thread thread; static string shotTo; static int shots;
    public static void Begin(string path) {
        Shown.Clear(); OnTop.Clear(); Looks = 0; WorstGap = 0; stop = false; shotTo = path; shots = 0;
        thread = new Thread(Run) { IsBackground = true, Priority = ThreadPriority.Highest };
        thread.Start();
    }
    public static void End() { stop = true; thread.Join(); }
    static void Mark(List<Span> list, ref Span open, bool now, double at, string where) {
        if (now && open == null) { open = new Span { From = at, To = at, Where = where }; list.Add(open); }
        else if (open != null) { open.To = at; if (!now) open = null; }
    }
    static void Run() {
        timeBeginPeriod(1);
        SetThreadDpiAwarenessContext(new IntPtr(-4));
        var clock = Stopwatch.StartNew();
        Span shown = null, top = null; double last = 0;
        int w = GetSystemMetrics(0), h = GetSystemMetrics(1);
        while (!stop) {
            double at = clock.Elapsed.TotalMilliseconds;
            WorstGap = Math.Max(WorstGap, at - last); last = at; Looks++;
            IntPtr tray = FindWindowW("Shell_TrayWnd", null);
            bool visible = tray != IntPtr.Zero && IsWindowVisible(tray);
            RECT r = new RECT(); bool over = false; string where = "";
            if (visible && GetWindowRect(tray, out r)) {
                where = r.Left + "," + r.Top + "-" + r.Right + "," + r.Bottom;
                int from = Math.Max(r.Top, 0), to = Math.Min(r.Bottom, h), hits = 0;
                if (to - from > 4) for (int i = 1; i <= 7; i++) {
                    var p = new POINT { X = w * i / 8, Y = (from + to) / 2 };
                    if (GetAncestor(WindowFromPoint(p), 2) == tray) hits++;
                }
                over = hits >= 1;
                where += " " + hits + "/7";
            }
            Mark(Shown, ref shown, visible, at, where);
            bool first = over && top == null;
            Mark(OnTop, ref top, over, at, where);
            if (first && shots < 3) {
                shots++;
                int n = shots;
                var t = new Thread(() => {
                    SetThreadDpiAwarenessContext(new IntPtr(-4));
                    try {
                        using (var b = new Bitmap(w, 260, PixelFormat.Format24bppRgb)) using (var g = Graphics.FromImage(b)) {
                            g.CopyFromScreen(0, h - 260, 0, 0, b.Size);
                            using (var half = new Bitmap(b, w / 2, 130)) half.Save(shotTo + "-" + n + ".png", ImageFormat.Png);
                        }
                    } catch (Exception) {}
                });
                t.IsBackground = true; t.Start();
            }
            Thread.Sleep(1);
        }
    }
}
}
'@

function Send-Key([byte[]]$Keys) {
    foreach ($key in $Keys) { [KaleoCi.Keys]::keybd_event($key, 0, $(if ($key -eq 0x5B) { 1 } else { 0 }), [UIntPtr]::Zero) }
    $up = [byte[]]$Keys.Clone(); [array]::Reverse($up)
    foreach ($key in $up) { [KaleoCi.Keys]::keybd_event($key, 0, $(if ($key -eq 0x5B) { 3 } else { 2 }), [UIntPtr]::Zero) }
}
Add-Type -Namespace KaleoCi -Name Keys -MemberDefinition '[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, System.UIntPtr extra); [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(System.IntPtr hwnd, out uint pid);'

function Get-Centre([string]$Name) {
    Move-Pointer 200 200
    Start-Sleep -Milliseconds 700
    $script:at = $null
    Wait-Until -TimeoutMs 15000 -What "dock button $Name" -Condition {
        $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock')
        if ($hwnd -eq [IntPtr]::Zero) { return $false }
        $is = New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, $Name)
        $found = $Uia::FromHandle($hwnd).FindFirst($Tree::Descendants, $is)
        if (-not $found) { return $false }
        $r = $found.Current.BoundingRectangle
        $script:at = [pscustomobject]@{ X = [int]($r.X + $r.Width / 2); Y = [int]($r.Y + $r.Height / 2) }
        return $true
    } | Out-Null
    return $script:at
}
function Push-Here { [KaleoCi.Native]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 40; [KaleoCi.Native]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
function Close-All {
    for ($i = 0; $i -lt 4 -and [KaleoCi.Overlay]::StartOpen(); $i++) { Send-Key ([byte[]](0x1B)); Start-Sleep -Milliseconds 500 }
}

$script:bad = @(); $script:rows = @()
function Test-Case([string]$Name, [scriptblock]$Act, [int]$After = 6000) {
    Close-All
    Start-Sleep -Milliseconds 5500
    $log = Get-LogLength
    $script:opened = 0
    [KaleoCi.Overlay]::Begin((Join-Path $OutDir ($Name -replace '[^\w]+', '-')))
    & $Act
    Start-Sleep -Milliseconds $After
    [KaleoCi.Overlay]::End()
    $said = Read-LogSince $log
    $shows = ([regex]::Matches($said, 'Windows showed it again')).Count
    $gaveUp = $said -match 'the taskbar keeps coming back'
    $tops = @([KaleoCi.Overlay]::OnTop)
    $worst = if ($tops.Count) { ($tops | Measure-Object Ms -Maximum).Maximum } else { 0 }
    $total = if ($tops.Count) { ($tops | Measure-Object Ms -Sum).Sum } else { 0 }
    $line = '{0}: Start opened {1}x, shown {2}x by the log and {3}x by the watch, on top {4}x, longest {5:N0} ms, {6:N0} ms in all, gave up: {7} ({8} looks, worst gap {9:N0} ms)' -f $Name, $script:opened, $shows, [KaleoCi.Overlay]::Shown.Count, $tops.Count, $worst, $total, $gaveUp, [KaleoCi.Overlay]::Looks, [KaleoCi.Overlay]::WorstGap
    $fault = $gaveUp -or $worst -gt $MostMs
    Write-Host "$(if ($fault) { '  FAIL' } else { '  ok  ' }) $line"
    foreach ($t in $tops | Select-Object -First 12) { Write-Host ('       on top from {0:N0} for {1:N0} ms at {2}' -f $t.From, $t.Ms, $t.Where) }
    if ($fault) { $script:bad += $Name; ($said -split "`n" | Where-Object { $_ -match 'taskbar|band|placed|WARN' } | Select-Object -First 40) | ForEach-Object { Write-Host "       log | $($_.Trim())" } }
    $script:rows += $line
}
# What is open after a step: Windows' Start or search, Kaleo's search, and
# the program in front.
function Say-State([string]$Step) {
    $ours = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock search')
    $front = [KaleoCi.Native]::GetForegroundWindow()
    $id = [uint32]0; [void][KaleoCi.Keys]::GetWindowThreadProcessId($front, [ref]$id)
    $name = (Get-Process -Id $id -ErrorAction SilentlyContinue).ProcessName
    $title = New-Object Text.StringBuilder 128; [void][KaleoCi.Native]::GetWindowTextW($front, $title, 128)
    $panel = $ours -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($ours)
    Write-Host "       $Step`: Windows' Start=$([KaleoCi.Overlay]::StartOpen()) Kaleo's search=$panel front=$name '$title'"
}
# The whole screen, a third of its size.
function Save-Screen([string]$Name) {
    $w = [KaleoCi.Native]::GetSystemMetrics(0); $h = [KaleoCi.Native]::GetSystemMetrics(1)
    $b = New-Object Drawing.Bitmap $w, $h; $g = [Drawing.Graphics]::FromImage($b)
    $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $g.Dispose()
    $small = New-Object Drawing.Bitmap $b, ([int]($w / 2)), ([int]($h / 2)); $b.Dispose()
    $small.Save((Join-Path $OutDir "$Name.jpg"), [Drawing.Imaging.ImageFormat]::Jpeg); $small.Dispose()
}
function Count-Start { if ([KaleoCi.Overlay]::StartOpen()) { $script:opened++ } }

# Windows 11's own first-start page covers a fresh machine: not what is tested.
Get-Process WWAHost, CloudExperienceHost*, UserOOBEBroker, WebExperienceHostApp -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
$dock = Install-Dock $Installer
$was = Get-SavedAutoHide
$run = $null
Get-CimInstance Win32_OperatingSystem | ForEach-Object { Write-Host "Windows: $($_.Caption) $($_.Version)" }
try {
    foreach ($auto in $false, $true) {
        Set-UserAutoHide $auto
        Start-Sleep -Seconds 2
        $env:KALEO_LOG = 'debug'
        $run = Start-Dock $dock
        Start-Sleep -Seconds 12
        $tag = if ($auto) { 'auto-hide on' } else { 'auto-hide off' }
        Write-Host "== $tag"
        $start = Get-Centre 'Start'
        $search = Get-Centre 'Search'
        Write-Host "  Start at $($start.X),$($start.Y), search at $($search.X),$($search.Y), screen $([KaleoCi.Native]::GetSystemMetrics(0)) x $([KaleoCi.Native]::GetSystemMetrics(1)), scale $(Get-DisplayScale)"
        $n = if ($auto) { 'on' } else { 'off' }
        # The watch itself: the taskbar put up by hand has to be seen.
        if (-not $auto) {
            $tray = [KaleoCi.Native]::FindWindowW('Shell_TrayWnd', [NullString]::Value)
            [KaleoCi.Overlay]::Begin((Join-Path $OutDir 'control'))
            $log = Get-LogLength
            foreach ($i in 1..3) { [void][KaleoCi.Native]::ShowWindow($tray, 5); Start-Sleep -Milliseconds 700 }
            [KaleoCi.Overlay]::End()
            Write-Host "  control: taskbar put up 3 times by hand, watch saw it $([KaleoCi.Overlay]::Shown.Count)x ($(([KaleoCi.Overlay]::Shown | ForEach-Object { [int]$_.Ms }) -join ', ') ms), on top $([KaleoCi.Overlay]::OnTop.Count)x, the log $(([regex]::Matches((Read-LogSince $log), 'Windows showed it again')).Count)x"
        }
        Save-Screen "$n-0-rest"
        $log = Get-LogLength
        Write-Host '  step by step'
        # Never both: Windows' Start or search, and a popup of ours.
        function Test-Both([string]$Step) {
            Say-State $Step
            $windows = [KaleoCi.Overlay]::StartOpen()
            $ours = @('Kaleo Dock search', 'Kaleo Dock Control Center', 'Kaleo Dock clock', 'Kaleo Dock menu', 'Kaleo Dock notifications' | Where-Object {
                $h = [KaleoCi.Native]::FindWindowW([NullString]::Value, $_); $h -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($h) })
            if ($windows -and $ours.Count) { Write-Host "  FAIL $tag, $Step`: Windows' Start and $($ours -join ', ') at once"; $script:bad += "$tag, $Step"; Save-Screen "$n-both-$($script:bad.Count)" }
            else { Write-Host "  ok   $tag, $Step`: not both (Windows=$windows, ours=$($ours -join ', '))" }
            return
        }
        function Test-Ours([string]$Step, [string]$Title) {
            $h = [KaleoCi.Native]::FindWindowW([NullString]::Value, $Title)
            $good = $h -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($h) -and [KaleoCi.Native]::GetForegroundWindow() -eq $h
            if ($good) { Write-Host "  ok   $tag, $Step`: '$Title' has the keyboard" } else { Write-Host "  FAIL $tag, $Step`: '$Title' hasn't the keyboard"; $script:bad += "$tag, $Step" ; Save-Screen "$n-none-$($script:bad.Count)" }
        }
        function Push-At($At) { Move-Pointer $At.X $At.Y; Push-Here; Start-Sleep -Milliseconds 1300 }
        $clock = $null
        foreach ($button in @($Uia::FromHandle([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock')).FindAll($Tree::Descendants, (New-Object Windows.Automation.PropertyCondition($Uia::ControlTypeProperty, [Windows.Automation.ControlType]::Button))))) {
            Write-Host "       button '$($button.Current.Name)' at $([int]$button.Current.BoundingRectangle.X),$([int]$button.Current.BoundingRectangle.Y)"
            if ($button.Current.Name -match '\d:\d\d') { $r = $button.Current.BoundingRectangle; $clock = [pscustomobject]@{ X = [int]($r.X + $r.Width / 2); Y = [int]($r.Y + $r.Height / 2) } }
        }
        # The first Start since Windows began, by its own key: what it does here is Windows' own.
        Send-Key ([byte[]](0x5B)); Start-Sleep -Milliseconds 1300; Say-State 'the Windows key, first of all'
        # A press right after Start went is taken for the one that closed it.
        Close-All; Start-Sleep -Seconds 1
        Push-At $start; Test-Both 'Start clicked'
        if (-not [KaleoCi.Overlay]::StartOpen()) { Write-Host "  FAIL $tag, Start did not open"; $script:bad += "$tag, Start did not open"; Save-Screen "$n-no-start" }
        Push-At $start; Test-Both 'Start clicked again'
        if ([KaleoCi.Overlay]::StartOpen()) { Write-Host "  FAIL $tag, Start did not close"; $script:bad += "$tag, Start did not close" }
        foreach ($i in 1..12) {
            Push-At $start; Test-Both "round $i, Start"
            if (-not [KaleoCi.Overlay]::StartOpen()) { Write-Host "  FAIL $tag, round $i, Start did not open"; $script:bad += "$tag, round $i, Start did not open" }
            Push-At $search; Test-Both "round $i, search after Start"; Test-Ours "round $i, search after Start" 'Kaleo Dock search'
            if ($i -eq 1) { Save-Screen "$n-1-search-after-start" }
        }
        Send-Key ([byte[]](0x1B)); Start-Sleep -Milliseconds 800; Test-Both 'Esc'
        # Going on elsewhere at once: search closes and doesn't come back for it.
        foreach ($i in 1..3) {
            Push-At $start; Move-Pointer $search.X $search.Y; Push-Here; Start-Sleep -Milliseconds 450
            Move-Pointer 900 300; Push-Here; Start-Sleep -Milliseconds 1300; Say-State "round $i, a press elsewhere 0.45 s after search"
            $h = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock search')
            if ($h -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($h)) { Write-Host "  FAIL $tag, round $i, search stays after a press elsewhere"; $script:bad += "$tag, round $i, search stays after a press elsewhere" }
            else { Write-Host "  ok   $tag, round $i, a press elsewhere closes search" }
            Close-All
        }
        foreach ($i in 1..3) {
            Push-At $search; Send-Key ([byte[]](0x5B)); Start-Sleep -Milliseconds 1300; Test-Both "round $i, the Windows key over our search"
            Close-All
        }
        foreach ($i in 1..3) {
            Send-Key ([byte[]](0x5B)); Start-Sleep -Milliseconds 1300
            Push-At $search; Test-Both "round $i, our search after the Windows key"; Test-Ours "round $i, our search after the Windows key" 'Kaleo Dock search'
            Send-Key ([byte[]](0x1B)); Start-Sleep -Milliseconds 600
        }
        foreach ($i in 1..3) {
            Send-Key ([byte[]](0x5B, 0x53)); Start-Sleep -Milliseconds 1600; Say-State "round $i, Windows' search (Win+S)"
            # As the search box on the taskbar, Windows 11's search lies over the middle of the dock,
            # see-through and all, until it closes: a press there never comes to us (KD-681).
            $h = [KaleoCi.Native]::GetForegroundWindow()
            if ([KaleoCi.Overlay]::TopAt($search.X, $search.Y) -eq $h) { Write-Host "       round $i, Windows' search lies over the dock's"; Send-Key ([byte[]](0x1B)); Start-Sleep -Milliseconds 800; Close-All; continue }
            Push-At $search; Test-Both "round $i, our search after Windows' search"; Test-Ours "round $i, our search after Windows' search" 'Kaleo Dock search'
            if ($i -eq 1) { Save-Screen "$n-2-search-after-windows-search" }
            Send-Key ([byte[]](0x1B)); Start-Sleep -Milliseconds 600; Close-All
        }
        # Typed in Start: Windows shows its results, and Esc there only empties the field.
        Send-Key ([byte[]](0x5B)); Start-Sleep -Milliseconds 1300; foreach ($k in 0x4E, 0x4F, 0x54) { Send-Key ([byte[]]($k)); Start-Sleep -Milliseconds 120 }; Start-Sleep -Milliseconds 1200
        Say-State 'typed into Start'; Save-Screen "$n-3-typed"
        Push-At $search; Test-Both 'our search after typing into Start'; Save-Screen "$n-4-search-after-typed"
        Send-Key ([byte[]](0x1B)); Start-Sleep -Milliseconds 600; Close-All
        if ($clock) {
            Push-At $start; Push-At $clock; Test-Both 'the clock after Start'
            Send-Key ([byte[]](0x1B)); Start-Sleep -Milliseconds 600; Close-All
        }
        Push-At $start; Move-Pointer $start.X $start.Y
        [KaleoCi.Native]::mouse_event(8, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 40; [KaleoCi.Native]::mouse_event(16, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 1300
        Test-Both "the dock's menu after Start"; Save-Screen "$n-5-menu-after-start"
        Send-Key ([byte[]](0x1B)); Start-Sleep -Milliseconds 600; Close-All
        (Read-LogSince $log) -split "`n" | Where-Object { $_ -match 'apps: |panels|popups|menus|WARN|taskbar' -and $_ -notmatch 'page_us' } | Select-Object -First 320 | ForEach-Object { Write-Host "       log | $($_.Trim())" }
        if (-not $env:KD_STEPS_ONLY) {
        Test-Case "$tag, Start clicked open and shut, 4 times" {
            Move-Pointer $start.X $start.Y
            foreach ($i in 1..4) { Push-Here; Start-Sleep -Milliseconds 1500; Count-Start; Push-Here; Start-Sleep -Milliseconds 1200 }
        }
        Test-Case "$tag, Start clicked 10 times in 4 s" {
            Move-Pointer $start.X $start.Y
            foreach ($i in 1..10) { Push-Here; Start-Sleep -Milliseconds 360; Count-Start }
        }
        Test-Case "$tag, the Windows key 10 times in 4 s" {
            foreach ($i in 1..10) { Send-Key ([byte[]](0x5B)); Start-Sleep -Milliseconds 400; Count-Start }
        }
        Test-Case "$tag, Start, then a click on the desktop, 5 times" {
            foreach ($i in 1..5) { Move-Pointer $start.X $start.Y; Push-Here; Start-Sleep -Milliseconds 900; Count-Start; Move-Pointer 40 300; Push-Here; Start-Sleep -Milliseconds 500 }
        }
        Test-Case "$tag, Start, then search, 5 times" {
            foreach ($i in 1..5) { Move-Pointer $start.X $start.Y; Push-Here; Start-Sleep -Milliseconds 700; Count-Start; Move-Pointer $search.X $search.Y; Push-Here; Start-Sleep -Milliseconds 700 }
            Send-Key ([byte[]](0x1B))
        }
        Test-Case "$tag, search clicked open and shut, 6 times" {
            Move-Pointer $search.X $search.Y
            foreach ($i in 1..12) { Push-Here; Start-Sleep -Milliseconds 600; Count-Start }
            Send-Key ([byte[]](0x1B))
        }
        Test-Case "$tag, Windows' own search (Win+S), 4 times" {
            foreach ($i in 1..8) { Send-Key ([byte[]](0x5B, 0x53)); Start-Sleep -Milliseconds 800; Count-Start }
        }
        Test-Case "$tag, Start left open for 8 s" {
            Move-Pointer $start.X $start.Y
            Push-Here; Start-Sleep -Milliseconds 8000; Count-Start
        }
        }
        Close-All
        Stop-Dock $dock $run.Process
        $run = $null
        Start-Sleep -Seconds 2
    }
} finally {
    Remove-Item Env:\KALEO_LOG -ErrorAction SilentlyContinue
    if ($run -and -not $run.Process.HasExited) { try { Stop-Dock $dock $run.Process } catch { Write-Host $_ } }
    if ($null -ne $was) { Set-UserAutoHide $was }
    Get-ChildItem $OutDir | Sort-Object Name | Select-Object -First 34 | ForEach-Object {
        $data = [Convert]::ToBase64String([IO.File]::ReadAllBytes($_.FullName)); $size = 12000
        $count = [Math]::Ceiling($data.Length / $size)
        for ($i = 0; $i -lt $count; $i++) { Write-Host "KALEO_SHOT $($_.Name) $($i + 1)/$count $($data.Substring($i * $size, [Math]::Min($size, $data.Length - $i * $size)))" }
    }
}
Write-Host '== All'
$script:rows | ForEach-Object { Write-Host "  $_" }
if ($script:bad.Count) { $script:bad | ForEach-Object { Write-Host "  red: $_" }; throw "$($script:bad.Count) case(s) with Windows' taskbar over the dock: $($script:bad -join ' | ')" }
