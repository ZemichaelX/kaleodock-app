# Facts: what Windows' search puts over the dock, who gets a press there, and what closes it.
param([Parameter(Mandatory)] [string]$Installer, [string]$OutDir = (Join-Path $env:RUNNER_TEMP 'search-box'))
. $PSScriptRoot/Kaleo.ps1
. $PSScriptRoot/Win32.ps1
$null = New-Item -ItemType Directory -Force $OutDir
foreach ($exe in 'wsl.exe') { $key = "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\$exe"; $null = New-Item -Force $key; Set-ItemProperty $key -Name Debugger -Value 'systray.exe' }
Add-Type -TypeDefinition @'
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class SB {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Rt, B; }
  [StructLayout(LayoutKind.Sequential)] public struct P { public int X, Y; }
  public delegate bool E(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(E e, IntPtr l);
  [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(P p);
  [DllImport("user32.dll")] public static extern IntPtr GetAncestor(IntPtr h, uint f);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32.dll", EntryPoint="GetWindowLongPtrW")] public static extern IntPtr GetLong(IntPtr h, int i);
  [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int s);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  public static string Say(IntPtr h) { if (h == IntPtr.Zero) return "none"; var c = new StringBuilder(128); GetClassNameW(h, c, 128); var t = new StringBuilder(64); GetWindowTextW(h, t, 64); R r; GetWindowRect(h, out r); uint p; GetWindowThreadProcessId(h, out p); string n = "?"; try { n = System.Diagnostics.Process.GetProcessById((int)p).ProcessName; } catch {} int k; DwmGetWindowAttribute(h, 14, out k, 4); return string.Format("{0} [{1}] '{2}' {3},{4},{5},{6} vis={7} cloak={8} ex={9:X}", n, c, t, r.L, r.T, r.Rt, r.B, IsWindowVisible(h), k, (long)GetLong(h, -20)); }
  public static string At(int x, int y) { P p; p.X = x; p.Y = y; return Say(GetAncestor(WindowFromPoint(p), 2)); }
  public static List<string> Shell() { var l = new List<string>(); EnumWindows((h, _) => { var c = new StringBuilder(128); GetClassNameW(h, c, 128); var s = c.ToString(); int k; DwmGetWindowAttribute(h, 14, out k, 4); if (IsWindowVisible(h) && k == 0 && s != "Progman" && s != "WorkerW") l.Add(Say(h)); return true; }, IntPtr.Zero); return l; }
}
'@
function Keys([byte[]]$K) { foreach ($x in $K) { [SB]::keybd_event($x, 0, 0, [UIntPtr]::Zero) }; [array]::Reverse($K); foreach ($x in $K) { [SB]::keybd_event($x, 0, 2, [UIntPtr]::Zero) } }
function Press($X, $Y) { [void][SB]::SetCursorPos($X, $Y); Start-Sleep -Milliseconds 120; [SB]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 40; [SB]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
function Facts($What) { Write-Host "  -- $What"; Write-Host "     front: $([SB]::Say([SB]::GetForegroundWindow()))"; foreach ($p in @(65, 729), @(115, 729), @(350, 740), @(600, 745), @(840, 729), @(900, 300)) { Write-Host "     at $($p[0]),$($p[1]): $([SB]::At($p[0], $p[1]))" } }
Get-Process WWAHost -ErrorAction SilentlyContinue | Stop-Process -Force
Write-Host "  SearchboxTaskbarMode = $((Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Search' -ErrorAction SilentlyContinue).SearchboxTaskbarMode)"
$env:KALEO_LOG = 'debug'
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
function Save-Shot([string]$Name) {
    $w = [Windows.Forms.Screen]::PrimaryScreen.Bounds.Width; $h = [Windows.Forms.Screen]::PrimaryScreen.Bounds.Height
    $b = New-Object Drawing.Bitmap $w, $h; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $g.Dispose()
    $small = New-Object Drawing.Bitmap $b, ([int]($w / 2)), ([int]($h / 2)); $b.Dispose(); $small.Save((Join-Path $OutDir "$Name.jpg"), [Drawing.Imaging.ImageFormat]::Jpeg); $small.Dispose()
}
$dock = Install-Dock $Installer
$run = Start-Dock $dock
Start-Sleep 6
try {
$bad = 0; $all = 0
function Ours { $h = [SB]::GetForegroundWindow(); return ([SB]::Say($h) -match "Kaleo Dock search") }
foreach ($round in 1..3) {
    foreach ($wait in 150, 400, 700, 1000, 1300, 1600, 2000) {
        $log = Get-LogLength
        Keys @(0x5B, 0x53); Start-Sleep -Milliseconds $wait
        $at = [SB]::At(115, 729); $front = [SB]::Say([SB]::GetForegroundWindow())
        Press 115 729; $after = [SB]::At(115, 729); Start-Sleep -Milliseconds 1300
        $all++; $good = Ours; if (-not $good) { $bad++; Save-Shot "lost-$round-$wait" }
        Write-Host "  $(if ($good) { 'ok  ' } else { 'LOST' }) round $round, $wait ms after Win+S: front was $front | under the pointer $at | after $after | now $([SB]::Say([SB]::GetForegroundWindow()))"
        if (-not $good) { (Read-LogSince $log) -split "`n" | Where-Object { $_ -match 'DEBUG|INFO|WARN' } | Select-Object -Last 12 | ForEach-Object { Write-Host "       log | $($_.Trim())" }
            Press 115 729; Start-Sleep -Milliseconds 1300; Write-Host "       a second press: ours=$(Ours)" }
        Keys @(0x1B); Start-Sleep -Milliseconds 600; Keys @(0x1B); Start-Sleep -Milliseconds 900
    }
    # What came before in the run that lost them: our search opened and closed with Esc after the Windows key.
    foreach ($i in 1..3) { Keys @(0x5B); Start-Sleep -Milliseconds 1300; Press 115 729; Start-Sleep -Milliseconds 1300; Keys @(0x1B); Start-Sleep -Milliseconds 600 }
}
Write-Host "  lost: $bad of $all"
} finally {
    Get-ChildItem $OutDir -Filter *.jpg | Sort-Object Name | ForEach-Object {
        $data = [Convert]::ToBase64String([IO.File]::ReadAllBytes($_.FullName)); $size = 12000; $count = [Math]::Ceiling($data.Length / $size)
        for ($i = 0; $i -lt $count; $i++) { Write-Host "KALEO_SHOT $($_.Name) $($i + 1)/$count $($data.Substring($i * $size, [Math]::Min($size, $data.Length - $i * $size)))" }
    }
}
