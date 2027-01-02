# Whether Windows' own Alt+Tab ever comes up while Kaleo's is on and held
# (KD-652): the owner sees "a sudden switch" to it. Seventeen windows, the
# machine kept busy, Alt and Tab held as a keyboard holds them. Every few
# milliseconds it is asked which switcher is on the screen. At the end one Tab
# is slipped past Kaleo's hook: the alarm must hear Windows' switcher then.
param([Parameter(Mandatory)] [string]$Installer, [string]$OutDir = (Join-Path $env:RUNNER_TEMP 'alt-tab-hold'), [int]$Rounds = 4)
. $PSScriptRoot/Kaleo.ps1
. $PSScriptRoot/Win32.ps1
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing
$null = New-Item -ItemType Directory -Force $OutDir
Add-Type -ReferencedAssemblies 'System.Collections', 'System.Threading', 'System.Threading.Thread', 'System.Runtime.InteropServices', 'System.Linq' -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
namespace KaleoCi {
public static class Hold {
    delegate bool Each(IntPtr hwnd, IntPtr p);
    [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr p);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr hwnd, StringBuilder s, int n);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr hwnd, StringBuilder s, int n);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr hwnd, int a, out int v, int size);
    [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
    static bool On(IntPtr h) { int c; return IsWindowVisible(h) && DwmGetWindowAttribute(h, 14, out c, 4) == 0 && c == 0; }
    public static string Now() {
        var said = new List<string>(); var front = GetForegroundWindow();
        EnumWindows((h, p) => {
            var c = new StringBuilder(128); GetClassNameW(h, c, 128); var name = c.ToString();
            if (name == "XamlExplorerHostIslandWindow" || name == "MultitaskingViewFrame" || name == "TaskSwitcherWnd") { if (On(h)) said.Add("windows:" + name + (h == front ? ":front" : "")); }
            else { var t = new StringBuilder(64); GetWindowTextW(h, t, 64); if (t.ToString() == "Kaleo Dock switcher" && On(h)) said.Add("kaleo"); }
            return true; }, IntPtr.Zero);
        said.Sort(); return string.Join("+", said);
    }
    public static readonly List<string> Seen = new List<string>();
    static volatile bool stop; static Thread watch; static readonly List<Thread> busy = new List<Thread>();
    public static void Watch() {
        Seen.Clear(); stop = false; var clock = Stopwatch.StartNew();
        watch = new Thread(() => { string last = null; while (!stop) { var n = Now(); if (n != last) { Seen.Add(clock.ElapsedMilliseconds + " ms: " + (n == "" ? "none" : n)); last = n; } Thread.Sleep(5); } }) { IsBackground = true, Priority = ThreadPriority.Highest };
        watch.Start();
    }
    public static void End() { stop = true; watch.Join(); }
    static volatile bool rest = true;
    public static void Busy(int threads) { rest = false; for (int i = 0; i < threads; i++) { var t = new Thread(() => { double x = 1; while (!rest) x = Math.Sqrt(x + 1); }) { IsBackground = true }; t.Start(); busy.Add(t); } }
    public static void Rest() { rest = true; foreach (var t in busy) t.Join(); busy.Clear(); }
}
}
'@
function Down([byte]$k, [uint64]$Mark = 0) { [KaleoCi.Hold]::keybd_event($k, 0, 0, [UIntPtr]$Mark) }
function Up([byte]$k, [uint64]$Mark = 0) { [KaleoCi.Hold]::keybd_event($k, 0, 2, [UIntPtr]$Mark) }
function Save-Screen([string]$Name) {
    $w = [KaleoCi.Native]::GetSystemMetrics(0); $h = [KaleoCi.Native]::GetSystemMetrics(1)
    $b = New-Object Drawing.Bitmap $w, $h; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $g.Dispose()
    $small = New-Object Drawing.Bitmap $b, ([int]($w / 2)), ([int]($h / 2)); $b.Dispose(); $small.Save((Join-Path $OutDir "$Name.jpg"), [Drawing.Imaging.ImageFormat]::Jpeg); $small.Dispose()
}
$dock = Install-Dock $Installer
$env:KALEO_LOG = 'debug'
$run = Start-Dock $dock
$bad = 0
try {
    Start-Sleep -Seconds 8
    Get-Process WWAHost, CloudExperienceHost*, UserOOBEBroker, WebExperienceHostApp -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    [KaleoCi.Hold]::keybd_event(0x1B, 0, 0, [UIntPtr]::Zero); [KaleoCi.Hold]::keybd_event(0x1B, 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 800
    $Uia = [Windows.Automation.AutomationElement]; $Tree = [Windows.Automation.TreeScope]
    # Kaleo's Alt+Tab is off at first: on, from the dock's own menu.
    $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock')
    $start = $Uia::FromHandle($hwnd).FindFirst($Tree::Descendants, (New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, 'Start'))).Current.BoundingRectangle
    Move-Pointer ([int]($start.X + $start.Width / 2)) ([int]($start.Y + $start.Height / 2)); Start-Sleep -Milliseconds 300
    [KaleoCi.Native]::mouse_event(8, 0, 0, 0, [UIntPtr]::Zero); [KaleoCi.Native]::mouse_event(16, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 1200
    $row = $null
    foreach ($w in $Uia::RootElement.FindAll($Tree::Children, [Windows.Automation.Condition]::TrueCondition)) {
        if ($row -or $w.Current.Name -notmatch 'Kaleo') { continue }
        $row = $w.FindAll($Tree::Descendants, [Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -match "Kaleo Dock.s Alt\+Tab" } | Select-Object -First 1
    }
    if (-not $row) { Save-Screen 'menu'; throw "no row for Kaleo's Alt+Tab in the dock's menu" }
    $r = $row.Current.BoundingRectangle; Send-Click ([int]($r.X + $r.Width / 2)) ([int]($r.Y + $r.Height / 2)); Start-Sleep -Milliseconds 1500
    $maps = 1..17 | ForEach-Object { Start-Process charmap.exe -PassThru; Start-Sleep -Milliseconds 250 }
    Start-Sleep -Seconds 3
    $cores = [Environment]::ProcessorCount
    foreach ($case in 'held still', 'Tab held', 'Tab held, busy', 'picked with the mouse, Tab still held') {
        foreach ($round in 1..$Rounds) {
            $log = Get-LogLength
            if ($case -match 'busy') { [KaleoCi.Hold]::Busy($cores * 2) }
            [KaleoCi.Hold]::Watch()
            Down 0x12; Start-Sleep -Milliseconds 80; Down 0x09
            if ($case -eq 'held still') { Up 0x09; Start-Sleep -Seconds 7 }
            else {
                $until = [Diagnostics.Stopwatch]::StartNew(); Start-Sleep -Milliseconds 500; $picked = $false
                while ($until.ElapsedMilliseconds -lt 7000) {
                    Down 0x12; Down 0x09; Start-Sleep -Milliseconds 30
                    if ($case -match 'mouse' -and -not $picked -and $until.ElapsedMilliseconds -gt 2000) {
                        $picked = $true
                        $s = Get-WindowRect ([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock switcher'))
                        Send-Click ([int]($s.Left + 130)) ([int]($s.Top + 130))
                    }
                }
                Up 0x09
            }
            Save-Screen "$($case -replace '\W+', '-')-$round"
            Up 0x12; Start-Sleep -Milliseconds 900
            [KaleoCi.Hold]::End()
            if ($case -match 'busy') { [KaleoCi.Hold]::Rest() }
            $said = (Read-LogSince $log) -split "`n" | Where-Object { $_ -match 'shortcuts: ' } | ForEach-Object { $_.Trim() -replace '^\S+T', '' }
            $theirs = @([KaleoCi.Hold]::Seen | Where-Object { $_ -match 'windows:' }).Count
            if ($theirs) { $bad++ }
            Write-Host "$(if ($theirs) { '  FAIL' } else { '  ok  ' }) $case, round $round`: $([KaleoCi.Hold]::Seen -join ' | ')"
            $said | Where-Object { $_ -match 'WARN|own Alt|late|unheard|chose|reinstalled' } | Select-Object -Last 8 | ForEach-Object { Write-Host "       log | $_" }
            Start-Sleep -Milliseconds 800
        }
    }
    # One Tab that Kaleo's hook takes for its own and lets by.
    foreach ($case in 'slipped past, Kaleo shut', 'slipped past, Kaleo open') { foreach ($round in 1, 2) {
        $log = Get-LogLength
        [KaleoCi.Hold]::Watch()
        Down 0x12; Start-Sleep -Milliseconds 80
        if ($case -match 'open') { Down 0x09; Up 0x09; Start-Sleep -Milliseconds 1200 }
        Down 0x09 0x4B444B59; Up 0x09 0x4B444B59
        Start-Sleep -Milliseconds 1500
        Save-Screen "$($case -replace '\W+', '-')-$round"
        Up 0x12; Start-Sleep -Milliseconds 900
        [KaleoCi.Hold]::End()
        $said = (Read-LogSince $log) -split "`n" | Where-Object { $_ -match 'shortcuts: ' } | ForEach-Object { $_.Trim() -replace '^\S+T', '' }
        $came = @([KaleoCi.Hold]::Seen | Where-Object { $_ -match 'windows:' }).Count
        $heard = @($said | Where-Object { $_ -match "own Alt\+Tab came" }).Count
        if ($came -and -not $heard) { $bad++ }
        Write-Host "$(if ($came -and -not $heard) { '  FAIL' } else { '  ok  ' }) $case, round $round`: Windows' came $($came -gt 0), heard $heard`: $([KaleoCi.Hold]::Seen -join ' | ')"
        $said | Select-Object -Last 8 | ForEach-Object { Write-Host "       log | $_" }
        Start-Sleep -Milliseconds 800
    } }
} finally {
    Up 0x09; Up 0x12; [KaleoCi.Hold]::Rest()
    $maps | Stop-Process -Force -ErrorAction SilentlyContinue
    Remove-Item Env:\KALEO_LOG -ErrorAction SilentlyContinue
    Stop-Dock $dock $run.Process
}
if ($bad) { throw "$bad case(s) with Windows' own Alt+Tab, or with it unheard" }
