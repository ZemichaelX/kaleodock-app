# Scratch: which ways to start an app again open a second window while one is
# open (KD-408). No Kaleo here: only what Windows does. Prints counts.
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
public static class Win {
    delegate bool Each(IntPtr hwnd, IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr data);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr hwnd, uint what);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr hwnd, StringBuilder text, int max);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr hwnd, StringBuilder text, int max);
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr hwnd, int what, out int value, int size);
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr hwnd, uint msg, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hwnd, int how);
    public static string Class(IntPtr hwnd) { var t = new StringBuilder(256); GetClassNameW(hwnd, t, 256); return t.ToString(); }
    public static string Title(IntPtr hwnd) { var t = new StringBuilder(256); GetWindowTextW(hwnd, t, 256); return t.ToString(); }
    public static IntPtr[] Open() {
        var found = new List<IntPtr>();
        EnumWindows((hwnd, data) => {
            int cloaked = 0;
            DwmGetWindowAttribute(hwnd, 14, out cloaked, 4);
            if (IsWindowVisible(hwnd) && cloaked == 0 && GetWindow(hwnd, 4) == IntPtr.Zero && Title(hwnd).Length > 0) found.Add(hwnd);
            return true;
        }, IntPtr.Zero);
        return found.ToArray();
    }
}
'@

$os = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
Write-Host "Windows: $($os.ProductName) $($os.DisplayVersion) build $($os.CurrentBuild).$($os.UBR)"
$launchTo = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced' -ErrorAction SilentlyContinue).LaunchTo
Write-Host "Explorer opens to (LaunchTo; empty is Windows' own): '$launchTo'"

function Get-New([IntPtr[]]$Before) { @([Win]::Open() | Where-Object { $Before -notcontains $_ }) }

# Waits until the number of new windows has been the same for 1.2 s, 5 s at most.
function Wait-New([IntPtr[]]$Before, [int]$AtLeast) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $same = [Diagnostics.Stopwatch]::StartNew()
    $count = -1
    while ($clock.ElapsedMilliseconds -lt 5000) {
        $now = @(Get-New $Before).Count
        if ($now -ne $count) { $count = $now; $same.Restart() }
        if ($count -ge $AtLeast -and $same.ElapsedMilliseconds -gt 1200) { break }
        Start-Sleep -Milliseconds 100
    }
    return @(Get-New $Before)
}

function Close-New([IntPtr[]]$Before) {
    foreach ($hwnd in (Get-New $Before)) { [void][Win]::PostMessageW($hwnd, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) }
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while (@(Get-New $Before).Count -gt 0 -and $clock.ElapsedMilliseconds -lt 8000) { Start-Sleep -Milliseconds 100 }
    $left = @(Get-New $Before).Count
    if ($left) { Write-Host "      $left window(s) would not close" }
}

# As the dock starts things: ShellExecuteEx with no verb.
function Open-One([string]$File, [string]$With) {
    $info = New-Object Diagnostics.ProcessStartInfo
    $info.FileName = $File
    $info.Arguments = $With
    $info.UseShellExecute = $true
    [void][Diagnostics.Process]::Start($info)
}

function Try-Again([string]$What, [string[]]$First, [string[]]$Again, [switch]$Minimized) {
    $before = [Win]::Open()
    try {
        Open-One $First[0] $First[1]
        $one = @(Wait-New $before 1)
        if ($one.Count -eq 0) { Write-Host "  $What`: NOTHING OPENED the first time"; return }
        if ($Minimized) { [void][Win]::ShowWindow($one[0], 6); Start-Sleep -Milliseconds 800 }
        Open-One $Again[0] $Again[1]
        $two = @(Wait-New $before 2)
        $front = [Win]::GetForegroundWindow()
        $said = if ($two.Count -gt $one.Count) { 'a second window' } else { 'NO second window' }
        $where = if ($two -contains $front) { if ($one -contains $front) { 'the first is in front' } else { 'the new one is in front' } } else { "in front: $([Win]::Class($front))" }
        Write-Host "  $What`: $said ($($one.Count) then $($two.Count); $where)"
    } catch {
        Write-Host "  $What`: $($_.Exception.Message)"
    } finally {
        Close-New $before
    }
}

$apps = 'shell:AppsFolder\'
$explorer = Join-Path $env:WINDIR 'explorer.exe'
$pin = @("${apps}Microsoft.Windows.Explorer", '')
Write-Host '== File Explorer, first opened from its pin'
Try-Again "its pin again (the dock today)" $pin $pin
Try-Again "explorer.exe" $pin @($explorer, '')
Try-Again "explorer.exe /n" $pin @($explorer, '/n')
Try-Again "explorer.exe /n," $pin @($explorer, '/n,')
Write-Host '== File Explorer, minimised first'
Try-Again 'its pin again' $pin $pin -Minimized
Try-Again 'explorer.exe /n' $pin @($explorer, '/n') -Minimized
Write-Host '== File Explorer, first opened with explorer.exe'
Try-Again 'its pin' @($explorer, '') $pin
Try-Again 'explorer.exe' @($explorer, '') @($explorer, '')

$listed = @((New-Object -ComObject Shell.Application).NameSpace('shell:AppsFolder').Items())
Write-Host '== Others by app id, the same way twice'
$want = 'Control Panel', 'This PC', 'Windows Tools', 'Notepad', 'Paint', 'Settings', 'Calculator', 'Terminal', 'Microsoft Edge'
foreach ($name in $want) {
    $item = $listed | Where-Object { $_.Name -eq $name } | Select-Object -First 1
    if ($null -eq $item) { Write-Host "  $name`: not listed here"; continue }
    $by = @("$apps$($item.Path)", '')
    Try-Again "$name ($($item.Path))" $by $by
}
Write-Host '== Control Panel other ways'
$panel = $listed | Where-Object { $_.Name -eq 'Control Panel' } | Select-Object -First 1
if ($panel) {
    $by = @("$apps$($panel.Path)", '')
    Try-Again 'control.exe' $by @((Join-Path $env:WINDIR 'System32\control.exe'), '')
    Try-Again 'explorer.exe /n,<its place>' $by @($explorer, '/n,shell:::{26EE0668-A00A-44D7-9371-BEB064C98683}')
}
exit 0
