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
        Move-Pointer $start.X $start.Y
        Start-Sleep -Milliseconds 600
        $at = Get-WindowAtPoint $start.X $start.Y; $t = New-Object Text.StringBuilder 128; [void][KaleoCi.Native]::GetWindowTextW($at, $t, 128)
        Write-Host "       under the pointer: $at '$t'"
        Push-Here
        foreach ($ms in 60, 120, 200, 400, 800) { Start-Sleep -Milliseconds $ms; Save-Screen "$n-1-start-click-$ms" }
        Say-State 'Start clicked'
        Push-Here; Start-Sleep -Milliseconds 1200; Say-State 'Start clicked again'
        Close-All
        Move-Pointer $search.X $search.Y; Push-Here
        foreach ($ms in 60, 200, 800) { Start-Sleep -Milliseconds $ms; Save-Screen "$n-2-search-click-$ms" }
        Say-State 'search clicked'
        foreach ($i in 1..5) {
            Move-Pointer $start.X $start.Y; Push-Here; Start-Sleep -Milliseconds 1200; Say-State "round $i, Start clicked"
            if ($i -eq 1) { Save-Screen "$n-3-start-after-search" }
            Move-Pointer $search.X $search.Y; Push-Here; Start-Sleep -Milliseconds 1200; Say-State "round $i, search clicked"
        }
        Send-Key ([byte[]](0x1B)); Start-Sleep -Milliseconds 800; Say-State 'Esc'
        Send-Key ([byte[]](0x5B)); Start-Sleep -Milliseconds 1200; Say-State 'the Windows key'; Save-Screen "$n-4-windows-key"
        Close-All
        (Read-LogSince $log) -split "`n" | Where-Object { $_ -match 'start|search|panels|WARN|taskbar|handoff|keyboard' } | Select-Object -First 70 | ForEach-Object { Write-Host "       log | $($_.Trim())" }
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
if ($script:bad.Count) { throw "$($script:bad.Count) case(s) with Windows' taskbar over the dock: $($script:bad -join ' | ')" }
