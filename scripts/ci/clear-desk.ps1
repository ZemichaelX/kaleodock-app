# Clears the runner's desk of Windows' own messages before a check looks at
# it. Some images open one as they start: "System Properties: Windows created
# a temporary paging file on your computer", and "Performance Options" behind
# it once that is closed. It lay over two widgets in run 51958826395, and the
# cases there were red for it.
#
# No inputs, and nothing needed but the checkout. Closed are only windows of
# Windows' own SystemProperties*.exe, and a dialog with one of the names below
# whose program is in the Windows folder; never anything by where it lies. A
# late one is waited for: the desk has to be clear for 3 s. Every other dialog
# is named and left alone.
#
# It never fails a job. A window that stays is said as a warning with NOT
# JUDGED, and KALEO_DESK_COVERED has its place for the steps after this one:
# what lies under it can't be judged there.
$QuietMs = 3000
$MostMs = 20000
$Titles = 'System Properties', 'Performance Options', 'Virtual Memory'

# The windows of Windows itself that a check doesn't expect, and the dialogs
# of anyone else, each with its program.
function Get-DeskWindows {
    foreach ($window in [KaleoCi.Desk]::All()) {
        $process = if ($window.Owner -ne 0) { Get-Process -Id $window.Owner -ErrorAction SilentlyContinue }
        $program = if ($process) { $process.ProcessName } else { 'no known program' }
        $settings = $program -like 'SystemProperties*'
        $named = $window.Class -eq '#32770' -and $Titles -contains $window.Title
        $windows = $process -and $process.Path -and $process.Path.StartsWith("$env:windir\", [StringComparison]::OrdinalIgnoreCase)
        if (-not $settings -and $window.Class -ne '#32770') { continue }
        [pscustomobject]@{
            Hwnd = $window.Hwnd; Owner = $window.Owner; Place = $window.Place
            Ours = $settings -or ($named -and $windows); Settings = $settings
            Name = "class $($window.Class), title '$($window.Title)', program $program, at $($window.Place)"
        }
    }
}

try {
    Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
namespace KaleoCi {
public class DeskWindow { public IntPtr Hwnd; public uint Owner; public string Class, Title, Place; }
public static class Desk {
    delegate bool EnumProc(IntPtr hwnd, IntPtr data);
    [StructLayout(LayoutKind.Sequential)] struct Box { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc proc, IntPtr data);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hwnd, out Box box);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr hwnd, StringBuilder name, int max);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr hwnd, StringBuilder text, int max);
    [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr hwnd, uint message, IntPtr wparam, IntPtr lparam);
    // WM_CLOSE, as the window's own close button sends.
    public static void Close(IntPtr hwnd) { PostMessageW(hwnd, 0x10, IntPtr.Zero, IntPtr.Zero); }
    // Every window that is on screen with a name.
    public static List<DeskWindow> All() {
        var all = new List<DeskWindow>();
        EnumWindows((hwnd, data) => {
            if (!IsWindowVisible(hwnd)) return true;
            var name = new StringBuilder(128); GetClassNameW(hwnd, name, 128);
            var title = new StringBuilder(256); GetWindowTextW(hwnd, title, 256);
            Box box; GetWindowRect(hwnd, out box);
            uint owner; GetWindowThreadProcessId(hwnd, out owner);
            if (title.Length > 0) all.Add(new DeskWindow { Hwnd = hwnd, Owner = owner, Class = name.ToString(), Title = title.ToString(),
                Place = box.Left + "," + box.Top + "," + box.Right + "," + box.Bottom });
            return true;
        }, IntPtr.Zero);
        return all;
    }
}
}
'@
    $tries = @{}
    $seen = 0
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $quiet = [Diagnostics.Stopwatch]::StartNew()
    while ($quiet.ElapsedMilliseconds -lt $QuietMs -and $clock.ElapsedMilliseconds -lt $MostMs) {
        $there = @(Get-DeskWindows | Where-Object Ours)
        foreach ($window in $there) {
            $quiet.Restart()
            $try = $tries[$window.Hwnd] = 1 + $tries[$window.Hwnd]
            if ($try -eq 1) {
                $seen++
                Write-Host "clear-desk: closing $($window.Name)"
            }
            # Asked twice a second. After 2 s its program is ended, which is
            # only ever the one that shows these settings.
            if ($try -le 4 -or -not $window.Settings) { [KaleoCi.Desk]::Close($window.Hwnd) }
            else {
                Write-Host "clear-desk: still there, ending its program: $($window.Name)"
                Stop-Process -Id $window.Owner -Force -ErrorAction SilentlyContinue
            }
        }
        Start-Sleep -Milliseconds 500
    }
    $left = @(Get-DeskWindows)
    $covering = @($left | Where-Object Ours)
    foreach ($window in $covering) { Write-Host "::warning::clear-desk: can't be closed, so what lies under it is NOT JUDGED: $($window.Name)" }
    foreach ($window in $left | Where-Object { -not $_.Ours }) { Write-Host "clear-desk: left alone: $($window.Name)" }
    if ($covering.Count -and $env:GITHUB_ENV) { "KALEO_DESK_COVERED=$(($covering | ForEach-Object Place) -join ';')" | Out-File $env:GITHUB_ENV -Append -Encoding utf8 }
    Write-Host "clear-desk: $($seen - $covering.Count) closed, $($covering.Count) still there, after $($clock.ElapsedMilliseconds) ms"
} catch {
    Write-Host "::warning::clear-desk: couldn't look at the desk: $($_.Exception.Message)"
}
exit 0
