# A file held over an app's icon in the dock (docs/dock-behaviour.md, "A
# file dragged over the dock"), with a real drag: a small window starts
# DoDragDrop of a file, as File Explorer does, and the mouse carries it.
#
# What only Windows can answer, and this is here to answer: does Windows
# let the dock bring another app's window forward in the middle of another
# program's drag, and is the drag still alive afterwards. Windows limits who
# may take the front, and during a drag the last input went to the program
# that drags.
#
# With the dock set to hide, a file held at its edge brings it out and it
# stays while the file is over it, on all four edges (KD-285).
#
# Cases: a quick pass over the icon brings nothing forward; a rest on the
# icon of an app with one window brings that window forward within 1.5 s,
# Windows' taskbar stays hidden, and a drop elsewhere still arrives; a rest
# on the icon of an app with two windows opens the previews, and a rest on
# one of them brings that window forward. A case that could not be judged
# says NOT JUDGED and is never counted as passed; the last line says how
# many passed, failed and judged nothing.
#
# With -BenchDir (the test build): the dock must still hear a file after
# the things that can give its web view new windows (KD-298): the page
# process recycled, a long hide, and a new browser process. After each,
# one rest on an icon and one drop on the File shelf's tile.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$OutDir,
    [string]$BenchDir = ''
)
. $PSScriptRoot/Kaleo.ps1
. $PSScriptRoot/Win32.ps1
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

# What Windows itself finds under a dragged file: the window at a point and
# its parents, and which of them is registered to take a drop. A drag asks
# the window under the pointer, then each parent, and stops at the first
# that is registered; a chain with none means nobody is asked at all.
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
namespace KaleoCi {
    public static class DropProbe {
        [StructLayout(LayoutKind.Sequential)] struct POINT { public int X, Y; }
        [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(POINT point);
        [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr hwnd, uint flags);
        [DllImport("user32.dll")] static extern IntPtr GetDesktopWindow();
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr hwnd, StringBuilder name, int max);
        [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint processId);
        [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
        [DllImport("user32.dll")] static extern bool IsWindowEnabled(IntPtr hwnd);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr GetPropW(IntPtr hwnd, string name);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowLongW(IntPtr hwnd, int index);
        [StructLayout(LayoutKind.Sequential)] struct RECT { public int Left, Top, Right, Bottom; }
        [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);
        [DllImport("user32.dll")] static extern int GetWindowRgnBox(IntPtr hwnd, out RECT box);
        [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr hwnd, int attribute, out int value, int size);

        // Where a window is on the screen and what of it Windows lets
        // through: its rectangle, and the box of its region in the window's
        // own pixels (kind 0 none or error, 1 empty, 2 one rectangle, 3
        // more), with that box on the screen beside it.
        public static string Place(IntPtr hwnd) {
            RECT rect, box;
            if (!GetWindowRect(hwnd, out rect)) return "no window";
            int kind = GetWindowRgnBox(hwnd, out box);
            // Cloaked (DWMWA_CLOAKED, 14): on the screen for nobody.
            int cloaked;
            if (DwmGetWindowAttribute(hwnd, 14, out cloaked, 4) != 0) cloaked = -1;
            return string.Format(
                "window {0},{1}-{2},{3}; region kind {4} box {5},{6}-{7},{8}, on the screen {9},{10}-{11},{12}; shown={13} enabled={14} ex=0x{15:x8} cloaked={16}",
                rect.Left, rect.Top, rect.Right, rect.Bottom, kind, box.Left, box.Top, box.Right, box.Bottom,
                rect.Left + box.Left, rect.Top + box.Top, rect.Left + box.Right, rect.Top + box.Bottom,
                IsWindowVisible(hwnd), IsWindowEnabled(hwnd), GetWindowLongW(hwnd, -20), cloaked);
        }

        // One line per window, from the one at the point up to its top
        // window: class, process, shown, enabled, extended style, and
        // whether it is registered for drops.
        public static string[] At(int x, int y) {
            var lines = new List<string>();
            var hwnd = WindowFromPoint(new POINT { X = x, Y = y });
            var desktop = GetDesktopWindow();
            for (var depth = 0; hwnd != IntPtr.Zero && hwnd != desktop && depth < 12; depth++) {
                var name = new StringBuilder(128);
                GetClassNameW(hwnd, name, 128);
                uint process;
                uint thread = GetWindowThreadProcessId(hwnd, out process);
                var takes = GetPropW(hwnd, "OleDropTargetInterface") != IntPtr.Zero;
                lines.Add(string.Format(
                    "{0} class={1} process={2} thread={3} shown={4} enabled={5} ex=0x{6:x8} takes drops={7}",
                    depth, name, process, thread, IsWindowVisible(hwnd), IsWindowEnabled(hwnd),
                    GetWindowLongW(hwnd, -20), takes ? "yes" : "no"));
                hwnd = GetAncestor(hwnd, 1); // GA_PARENT
            }
            return lines.ToArray();
        }
    }
}
'@
$script:passed = 0
$script:failed = 0
$script:unjudged = @()
function Pass([string]$What) { Write-Host "  PASS $What"; $script:passed++ }
function Fail([string]$What) { Write-Host "  FAIL $What"; $script:failed++ }
function Skip-Case([string]$What, [string]$Why) { Write-Host "  NOT JUDGED $What`: $Why"; $script:unjudged += $What }
function Check([bool]$Condition, [string]$What) { if ($Condition) { Pass $What } else { Fail $What } }
function Note([string]$What) { Write-Host "  note $What" }

$Uia = [Windows.Automation.AutomationElement]
$Tree = [Windows.Automation.TreeScope]
$IsButton = New-Object Windows.Automation.PropertyCondition($Uia::ControlTypeProperty, [Windows.Automation.ControlType]::Button)

function Get-DockHwnd { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock') }
function Get-PreviewHwnd { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock previews') }
function Test-PreviewsShown {
    $p = Get-PreviewHwnd
    return $p -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($p)
}

function Get-Buttons([IntPtr]$Hwnd) {
    if ($Hwnd -eq [IntPtr]::Zero) { return @() }
    return @($Uia::FromHandle($Hwnd).FindAll($Tree::Descendants, $IsButton) | Where-Object { $_.Current.Name -ne '' })
}

function Wait-AppButton([string]$Pattern, [int]$TimeoutMs = 15000) {
    $script:found = $null
    try {
        Wait-Until -TimeoutMs $TimeoutMs -What "a dock button like $Pattern" -Condition {
            $script:found = Get-Buttons (Get-DockHwnd) | Where-Object { $_.Current.Name -match $Pattern } | Select-Object -First 1
            $null -ne $script:found
        } | Out-Null
    } catch {
        Note "dock buttons now: $((Get-Buttons (Get-DockHwnd) | ForEach-Object { $_.Current.Name }) -join ' | ')"
    }
    return $script:found
}

function Get-Centre($Element) {
    $r = $Element.Current.BoundingRectangle
    return [pscustomobject]@{ X = [int]($r.X + $r.Width / 2); Y = [int]($r.Y + $r.Height / 2) }
}

function Get-NotepadWindows {
    @(Get-Process notepad -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne [IntPtr]::Zero })
}

$notes = Join-Path ([IO.Path]::GetTempPath()) 'kaleo-drag-notes'
New-Item -ItemType Directory -Force -Path $notes | Out-Null
function Set-NotepadWindows([int]$Count) {
    while ((Get-NotepadWindows).Count -lt $Count) {
        $before = (Get-NotepadWindows).Count
        $file = Join-Path $notes "Window $($before + 1).txt"
        Set-Content -Path $file -Value '' -NoNewline
        Start-Process notepad -ArgumentList "`"$file`"" | Out-Null
        Wait-Until -TimeoutMs 10000 -What "Notepad window $($before + 1)" -Condition { (Get-NotepadWindows).Count -gt $before } | Out-Null
    }
}

# The mouse, as real input. Moves go in steps: a drag hears each of them.
$script:at = [pscustomobject]@{ X = 0; Y = 0 }
function Move-To([int]$X, [int]$Y, [int]$Steps = 16, [int]$StepMs = 12) {
    $from = $script:at
    for ($i = 1; $i -le $Steps; $i++) {
        Send-PointerTo ([int]($from.X + ($X - $from.X) * $i / $Steps)) ([int]($from.Y + ($Y - $from.Y) * $i / $Steps))
        Start-Sleep -Milliseconds $StepMs
    }
    $script:at = [pscustomobject]@{ X = $X; Y = $Y }
}
function Send-Button([bool]$Down) {
    [KaleoCi.Native]::mouse_event($(if ($Down) { 0x0002 } else { 0x0004 }), 0, 0, 0, [UIntPtr]::Zero)
}

# The drag's own windows (DragSource.ps1) and what they wrote.
$script:said = Join-Path $OutDir 'drag.txt'
$carried = Join-Path $notes 'carried.txt'
Set-Content -Path $carried -Value 'carried by drag-hold.ps1'
function Get-Said { if (Test-Path $script:said) { @(Get-Content $script:said) } else { @() } }
function Wait-Said([string]$Pattern, [int]$TimeoutMs = 4000) {
    try {
        Wait-Until -TimeoutMs $TimeoutMs -What "the drag's windows saying $Pattern" -Condition { @(Get-Said | Where-Object { $_ -match $Pattern }).Count -gt 0 } | Out-Null
        return $true
    } catch { return $false }
}
function Start-DragWindows([string]$Kind = 'list', [string]$File = $carried) {
    Remove-Item $script:said -ErrorAction SilentlyContinue
    $process = Start-Process (Get-Process -Id $PID).Path -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-Sta', '-File', "`"$(Join-Path $PSScriptRoot 'DragSource.ps1')`"", '-Carried', "`"$File`"", '-Out', "`"$script:said`"", '-Kind', $Kind
    if (-not (Wait-Said '^ready$' 30000)) { throw "the drag's windows did not come up" }
    return $process
}
# Where DragSource.ps1 puts its two windows.
$SourceAt = [pscustomobject]@{ X = 120; Y = 260 }
$TargetAt = [pscustomobject]@{ X = 320; Y = 260 }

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

# The File shelf pinned to the dock, as the dock's menu writes it: one more
# widget in the saved layout, and its id in the list of those in the dock.
# Returns the settings file's text as it was. The dock must not be running.
function Add-ShelfTile {
    $file = Join-Path $script:DataDir 'settings.json'
    $was = Get-Content $file -Raw
    $settings = $was | ConvertFrom-Json
    if (-not $settings.PSObject.Properties['widgets']) { $settings | Add-Member -NotePropertyName widgets -NotePropertyValue ([pscustomobject]@{ items = @() }) }
    $items = @($settings.widgets.items) + [pscustomobject]@{ id = 9001; kind = 'fileShelf'; size = 'S'; x = 24; y = 24 }
    $settings.widgets | Add-Member -NotePropertyName items -NotePropertyValue $items -Force
    $inDock = @(if ($settings.widgets.PSObject.Properties['dock']) { $settings.widgets.dock }) + 9001
    $settings.widgets | Add-Member -NotePropertyName dock -NotePropertyValue $inDock -Force
    Set-Content -Path $file -Value ($settings | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM
    return $was
}

# A cue for the test build (a named event it waits on).
function Send-Bench([string]$Name) {
    $handle = [Threading.EventWaitHandle]::OpenExisting("Local\$Name")
    try { [void]$handle.Set() } finally { $handle.Dispose() }
}

# How many files the File shelf's tile in the dock says it holds, -1 when
# there is no such tile.
function Get-ShelfCount {
    $tile = Get-Buttons (Get-DockHwnd) | Where-Object { $_.Current.Name -match '^File shelf' } | Select-Object -First 1
    if ($null -eq $tile) { return -1 }
    if ($tile.Current.Name -match '^File shelf, (\d+) file') { return [int]$Matches[1] }
    return 0
}

# KD-298: does the dock still hear a file after $After? One rest on
# Notepad's icon, which must bring Notepad forward, and one drop on the
# File shelf's tile, which must park the file. $Round names a file of its
# own for the drop: the shelf keeps one file once, so the same file
# dropped again would not count up. $From is where the dock's log stood
# before $After began.
function Test-StillHears([string]$After, [int]$Round, [long]$From) {
    $rest = "a rest on an icon after $After"
    $park = "a drop on the File shelf's tile after $After"
    $took = @((Read-LogSince $From) -split "`n" | Where-Object { $_ -match 'drop target:' -and $_ -notmatch 'a drag came over' })
    if ($took.Count) { foreach ($line in $took) { Write-Host "    log | $($line.Trim())" } }
    else { Note "the dock's log has no new 'drop target:' line since $After began: its windows answered as before, or nobody looked again" }
    $button = Wait-AppButton '^Notepad, 1 window'
    if ($null -eq $button) { Skip-Case $rest 'Notepad is not in the dock'; Skip-Case $park 'Notepad is not in the dock'; return }
    $icon = Get-Centre $button
    $notepad = (Get-NotepadWindows)[0].MainWindowHandle
    $folder = Join-Path $notes "after-$Round"
    New-Item -ItemType Directory -Force -Path $folder | Out-Null
    $file = Join-Path $folder 'carried.txt'
    Set-Content -Path $file -Value "carried by drag-hold.ps1, round $Round"
    $own = $null
    try { $own = Start-DragWindows 'list' $file } catch { Skip-Case $rest "the drag's windows did not come up: $($_.Exception.Message)"; Skip-Case $park 'no drag'; return }
    try {
        $log = Get-LogLength
        if (-not (Start-Drag)) {
            Skip-Case $rest "the drag did not begin: $((Get-Said) -join ', ')"
            Send-Button $false
        } elseif ((Get-Front) -eq $notepad) {
            Skip-Case $rest 'Notepad was in front before the file reached the dock'
            [void](Complete-Drag)
        } else {
            Move-To $icon.X $icon.Y
            $ms = Wait-Front $notepad 1500
            Check ($ms -ge 0) "after $After, Notepad's window is in front within 1.5 s of the file resting on its icon$(if ($ms -ge 0) { " (after $ms ms)" })"
            if ($ms -lt 0) { Write-DropChain $icon.X $icon.Y "on Notepad's icon after $After" }
            Check (Complete-Drag) "after $After, the drag was still alive: the drop arrived on the other window"
        }
        Write-HoldLog $log

        $tile = Wait-AppButton '^File shelf' 15000
        $had = Get-ShelfCount
        if ($null -eq $tile -or $had -lt 0) {
            Skip-Case $park 'the dock does not show the File shelf tile that was pinned to it'
        } else {
            $on = Get-Centre $tile
            $log = Get-LogLength
            if (-not (Start-Drag)) {
                Skip-Case $park "the drag did not begin: $((Get-Said) -join ', ')"
                Send-Button $false
            } else {
                Move-To $on.X $on.Y
                Start-Sleep -Milliseconds 300
                Send-Button $false
                if (-not (Wait-Said '^ended')) {
                    Skip-Case $park "the drag did not end when the button was let go: $((Get-Said) -join ', ')"
                } else {
                    $now = -1
                    try { Wait-Until -TimeoutMs 5000 -What 'the tile counting one more' -Condition { (Get-ShelfCount) -eq ($had + 1) } | Out-Null; $now = $had + 1 } catch { $now = Get-ShelfCount }
                    Check ($now -eq $had + 1) "after $After, the File shelf's tile holds one file more within 5 s of the drop ($had before, $now now)"
                    if ($now -ne $had + 1) { Write-DropChain $on.X $on.Y "on the File shelf's tile after $After" }
                    $loads = @((Read-LogSince $log) -split "`n" | Where-Object { $_ -match 'step="?page_started' }).Count
                    Check ($loads -eq 0) "after $After, the dock's page did not start loading anything after the drop$(if ($loads) { " ($loads load(s) in the log)" })"
                }
            }
            Write-HoldLog $log
        }
    } finally {
        Send-Button $false
        if ($own -and -not $own.HasExited) { Stop-Process -Id $own.Id -Force -ErrorAction SilentlyContinue }
    }
}

# The dock's page process recycled by one of the test build's cues, and
# the cue that ends it. True when the recycle happened; a recycle the dock
# skipped judges nothing.
function Invoke-Recycle([string]$Cue, [string]$Back, [string]$What, [string[]]$Cases) {
    $from = Get-LogLength
    Send-Bench $Cue
    try {
        Wait-Until -TimeoutMs 30000 -What "the recycle's log line" -Condition { (Read-LogSince $from) -match 'memory: (recycled page process|recycle skipped)' } | Out-Null
    } catch { } finally { Send-Bench $Back }
    $said = @((Read-LogSince $from) -split "`n" | Where-Object { $_ -match 'memory: (recycled page process|recycle skipped|the reloaded dock page)' })
    foreach ($line in $said) { Write-Host "    log | $($line.Trim())" }
    if (-not ($said -match 'recycled page process')) {
        foreach ($case in $Cases) { Skip-Case "$case after $What" 'the dock did not recycle its page process' }
        return $false
    }
    # The dock's page loads again in a new process and draws.
    Start-Sleep -Seconds 3
    return $true
}

# The File shelf and Pinned files out on the desktop, as Settings writes
# them. Returns the settings as they were. The dock must not be running.
function Add-DeskWidgets {
    $file = Join-Path $script:DataDir 'settings.json'
    $was = Get-Content $file -Raw
    $settings = $was | ConvertFrom-Json
    if (-not $settings.PSObject.Properties['widgets']) { $settings | Add-Member -NotePropertyName widgets -NotePropertyValue ([pscustomobject]@{ items = @() }) }
    # To the right of the drag's own two windows.
    $items = @($settings.widgets.items) +
        [pscustomobject]@{ id = 9002; kind = 'fileShelf'; size = 'S'; x = 600; y = 40 } +
        [pscustomobject]@{ id = 9003; kind = 'pinnedFiles'; size = 'S'; x = 600; y = 330 }
    $settings.widgets | Add-Member -NotePropertyName items -NotePropertyValue $items -Force
    Set-Content -Path $file -Value ($settings | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM
    return $was
}

function Get-WidgetsHwnd { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock widgets') }

# A widget on the desktop by the name it gives a screen reader, or
# nothing when it does not show within $TimeoutMs.
function Find-Widget([string]$Name, [int]$TimeoutMs = 15000) {
    $script:foundWidget = $null
    try {
        Wait-Until -TimeoutMs $TimeoutMs -What "the $Name" -Condition {
            $hwnd = Get-WidgetsHwnd
            if ($hwnd -eq [IntPtr]::Zero) { return $false }
            $all = [Windows.Automation.AutomationElement]::FromHandle($hwnd).FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)
            $script:foundWidget = $all | Where-Object { $_.Current.Name -eq $Name } | Select-Object -First 1
            $null -ne $script:foundWidget
        } | Out-Null
    } catch { }
    return $script:foundWidget
}

# KD-298, the widgets' window: a file let go on the File shelf on the
# desktop is parked, and one let go on Pinned files is pinned. Each drop
# carries a file of its own. What the dock's log says is the proof: no
# file's name is in it, only that one was taken.
# Puts away what stands over a place on the desktop. The widgets sit
# behind every window, and in run 51752052594 the runner's own terminal
# stood over both of them: the file was held and let go over the terminal
# (CASCADIA_HOSTING_WINDOW_CLASS), and eight checks went red that had
# judged nothing of the widgets. Only a window that is neither Kaleo's nor
# one of this script's own is minimised, each is named, and what was put
# away is returned so that it can be brought back. Nothing is judged here:
# a place that stays covered fails the case's own checks as before.
function Clear-Place([int]$X, [int]$Y, [string]$Where, [int[]]$Keep) {
    $away = @()
    for ($n = 0; $n -lt 8; $n++) {
        $top = Get-WindowAtPoint $X $Y
        if ($top -eq [IntPtr]::Zero) { break }
        [uint32]$owner = 0
        [void][KaleoCi.Layers]::GetWindowThreadProcessId($top, [ref]$owner)
        $process = if ($owner -ne 0) { Get-Process -Id $owner -ErrorAction SilentlyContinue }
        $name = if ($process) { $process.ProcessName } else { 'unknown' }
        $class = New-Object Text.StringBuilder 128
        [void][KaleoCi.Layers]::GetClassNameW($top, $class, 128)
        # Kaleo's own (the widgets' window and its web view), this script
        # and its drag windows, and the desktop itself stay. A folder
        # window of Explorer's is no desktop and goes like any other.
        $kaleo = $name -match '^(kaleo-dock|kaleo-dock-bench|msedgewebview2)$'
        $desktop = $name -eq 'explorer' -and "$class" -match '^(Progman|WorkerW|Shell_TrayWnd)$'
        if ($kaleo -or $desktop -or $owner -eq $PID -or $Keep -contains [int]$owner) { break }
        Note "$Where is under a window of $name (class $class): it is minimised for these drops"
        [void][KaleoCi.Native]::ShowWindow($top, 6) # SW_MINIMIZE
        $away += $top
        Start-Sleep -Milliseconds 400
    }
    return , $away
}

function Test-DeskDrops([string]$After, [int]$Round) {
    $widgets = @(
        @{ Name = 'File shelf widget'; What = 'the File shelf on the desktop'; Kept = 'shelf: files parked[^\n]*\bnew=1'; Says = 'parks' },
        @{ Name = 'Pinned files widget'; What = 'Pinned files on the desktop'; Kept = 'pinned files: dropped'; Says = 'pins' }
    )
    $n = 0
    foreach ($widget in $widgets) {
        $n++
        $case = "a drop on $($widget.What) after $After"
        $face = Find-Widget $widget.Name
        if ($null -eq $face) { Skip-Case $case "the desktop does not show a '$($widget.Name)'"; continue }
        $on = Get-Centre $face
        $folder = Join-Path $notes "desk-$Round-$n"
        New-Item -ItemType Directory -Force -Path $folder | Out-Null
        $file = Join-Path $folder 'carried.txt'
        Set-Content -Path $file -Value "carried by drag-hold.ps1 to the desktop, round $Round"
        $own = $null
        try { $own = Start-DragWindows 'list' $file } catch { Skip-Case $case "the drag's windows did not come up: $($_.Exception.Message)"; continue }
        $away = @()
        try {
            # The widget has to be what the file is over.
            $away = Clear-Place $on.X $on.Y $widget.What @([int]$own.Id)
            $log = Get-LogLength
            if (-not (Start-Drag)) {
                Skip-Case $case "the drag did not begin: $((Get-Said) -join ', ')"
                Send-Button $false
                continue
            }
            Move-To $on.X $on.Y
            Start-Sleep -Milliseconds 300
            Check ((Get-Answer) -eq 'Copy') "after $After, over $($widget.What) the drag is answered Copy (it is '$(Get-Answer)')"
            if ((Get-Answer) -ne 'Copy') { Write-DropChain $on.X $on.Y "on $($widget.What)" }
            Send-Button $false
            if (-not (Wait-Said '^ended')) {
                Skip-Case $case "the drag did not end when the button was let go: $((Get-Said) -join ', ')"
            } else {
                $kept = $false
                try { Wait-Until -TimeoutMs 5000 -What "the dock's log saying the file was taken" -Condition { (Read-LogSince $log) -match $widget.Kept } | Out-Null; $kept = $true } catch { }
                Check $kept "after $After, $($widget.What) $($widget.Says) a dropped file within 5 s"
                $loads = @((Read-LogSince $log) -split "`n" | Where-Object { $_ -match 'step="?page_started' }).Count
                Check ($loads -eq 0) "after $After, no page started loading anything after the drop on $($widget.What)$(if ($loads) { " ($loads load(s) in the log)" })"
            }
            foreach ($line in @((Read-LogSince $log) -split "`n" | Where-Object { $_ -match 'shelf: files parked|pinned files: dropped' })) { Write-Host "    log | $($line.Trim())" }
            Write-HoldLog $log
        } finally {
            Send-Button $false
            if ($own -and -not $own.HasExited) { Stop-Process -Id $own.Id -Force -ErrorAction SilentlyContinue }
            # Back as they were, without taking the keyboard.
            foreach ($window in $away) { [void][KaleoCi.Native]::ShowWindow($window, 4) } # SW_SHOWNOACTIVATE
        }
    }
}

# KD-305: a dock that hides is asked where its File shelf's tile is as the
# file reaches the strip at the screen's edge, when its glass still stands
# off the screen. It must say again once it has slid in, or the tile is
# told too far out and refuses the file. The dock runs with "hide always"
# and the shelf pinned to it.
function Test-HiddenTile([string]$Edge, [int]$Round) {
    $case = "a drop on the File shelf's tile of a hidden dock on the $Edge edge"
    Write-Host "== A file dropped on the File shelf's tile of a dock that was hidden, on the $Edge edge"
    try { Set-DockEdge $Edge } catch { Skip-Case $case "the dock did not move to the $Edge edge: $($_.Exception.Message)"; return }
    $middle = [pscustomobject]@{ X = [int]([KaleoCi.Native]::GetSystemMetrics(0) / 2); Y = [int]([KaleoCi.Native]::GetSystemMetrics(1) / 2) }
    Send-PointerTo $middle.X $middle.Y
    $script:at = $middle
    try {
        Wait-Until -TimeoutMs 10000 -What 'the dock hidden by itself' -Condition { -not (Test-DockIn) } | Out-Null
    } catch { Skip-Case $case 'the dock did not hide by itself'; return }
    $spot = Get-EdgePoint $Edge
    if ($null -eq $spot -or "$($spot.X)" -eq '' -or "$($spot.Y)" -eq '') { Skip-Case $case "no point for the $Edge edge"; return }
    $folder = Join-Path $notes "hidden-$Round"
    New-Item -ItemType Directory -Force -Path $folder | Out-Null
    $file = Join-Path $folder 'carried.txt'
    Set-Content -Path $file -Value "carried by drag-hold.ps1 to a hidden dock, round $Round"
    $own = $null
    try { $own = Start-DragWindows 'list' $file } catch { Skip-Case $case "the drag's windows did not come up: $($_.Exception.Message)"; return }
    try {
        $log = Get-LogLength
        if (-not (Start-Drag)) { Skip-Case $case "the drag did not begin: $((Get-Said) -join ', ')"; Send-Button $false; return }
        Move-To $spot.X $spot.Y
        $out = $false
        try { Wait-Until -TimeoutMs 2000 -What 'the dock out for the file' -Condition { Test-DockIn } | Out-Null; $out = $true } catch { }
        if (-not $out) { Skip-Case $case 'the dock did not come out for the file, so its tile could not be reached'; [void](Complete-Drag); return }
        # Slid in and at rest.
        Start-Sleep -Milliseconds 500
        $tile = Wait-AppButton '^File shelf' 5000
        $had = Get-ShelfCount
        if ($null -eq $tile -or $had -lt 0) { Skip-Case $case 'the dock that came out shows no File shelf tile'; [void](Complete-Drag); return }
        $on = Get-Centre $tile
        Move-To $on.X $on.Y
        Start-Sleep -Milliseconds 300
        Check ((Get-Answer) -eq 'Copy') "on the $Edge edge, over the tile of the dock that came out the drag is answered Copy (it is '$(Get-Answer)')"
        if ((Get-Answer) -ne 'Copy') { Write-DropChain $on.X $on.Y "on the File shelf's tile, $Edge edge" }
        Send-Button $false
        if (-not (Wait-Said '^ended')) { Skip-Case $case "the drag did not end when the button was let go: $((Get-Said) -join ', ')"; return }
        $now = -1
        try { Wait-Until -TimeoutMs 5000 -What 'the tile counting one more' -Condition { (Get-ShelfCount) -eq ($had + 1) } | Out-Null; $now = $had + 1 } catch { $now = Get-ShelfCount }
        Check ($now -eq $had + 1) "on the $Edge edge, the tile of the dock that had been hidden holds one file more within 5 s of the drop ($had before, $now now)"
        foreach ($line in @((Read-LogSince $log) -split "`n" | Where-Object { $_ -match 'the places that take a file changed|shelf: files parked' })) { Write-Host "    log | $($line.Trim())" }
        Write-HoldLog $log
        Save-Screen "hidden-tile-$Edge"
    } finally {
        Send-Button $false
        if ($own -and -not $own.HasExited) { Stop-Process -Id $own.Id -Force -ErrorAction SilentlyContinue }
    }
}

# Whether the dock is in view: hidden, its window is clipped to a strip a
# few pixels deep at the screen's edge.
function Test-DockIn {
    $r = Get-DockWindowRect
    if ($null -eq $r) { return $false }
    return [math]::Min($r.Right - $r.Left, $r.Bottom - $r.Top) -gt 10
}

# The middle of a screen edge, on its outermost pixel.
function Get-EdgePoint([string]$Edge) {
    $w = [KaleoCi.Native]::GetSystemMetrics(0); $h = [KaleoCi.Native]::GetSystemMetrics(1)
    switch ($Edge) {
        'bottom' { [pscustomobject]@{ X = [int]($w / 2); Y = $h - 1 } }
        'top' { [pscustomobject]@{ X = [int]($w / 2); Y = 0 } }
        'left' { [pscustomobject]@{ X = 0; Y = [int]($h / 2) } }
        'right' { [pscustomobject]@{ X = $w - 1; Y = [int]($h / 2) } }
    }
}

# KD-285: a file held at the edge of a dock that hides brings it out after
# a short rest, as the pointer does, and it stays out while the file is
# over it.
function Test-HiddenDock([string]$Edge) {
    $what = "a file at the $Edge edge of a hidden dock"
    Write-Host "== A file held at the $Edge edge of a dock that hides"
    try { Set-DockEdge $Edge } catch { Skip-Case $what "the dock did not move to the $Edge edge: $($_.Exception.Message)"; return }
    Send-PointerTo ([int]([KaleoCi.Native]::GetSystemMetrics(0) / 2)) ([int]([KaleoCi.Native]::GetSystemMetrics(1) / 2))
    $script:at = [pscustomobject]@{ X = [int]([KaleoCi.Native]::GetSystemMetrics(0) / 2); Y = [int]([KaleoCi.Native]::GetSystemMetrics(1) / 2) }
    try {
        Wait-Until -TimeoutMs 10000 -What 'the dock hidden by itself' -Condition { -not (Test-DockIn) } | Out-Null
    } catch {
        Skip-Case $what 'the dock did not hide by itself, so nothing could bring it out'
        return
    }
    # A control, before any drag: the plain pointer rested on the same
    # point. Whether the dock comes out for it in this very staging, and
    # what Windows finds under it as it arrives, says whether a file that
    # brings nothing out is the drag's doing or the staging's. A note,
    # never a verdict.
    # In a variable of its own: PowerShell does not tell `$edge` from the
    # parameter `$Edge`, a string, and a point assigned to it became text.
    # Until this line the file was held at 0,0, never at the dock's edge.
    $spot = Get-EdgePoint $Edge
    if ($null -eq $spot -or "$($spot.X)" -eq '' -or "$($spot.Y)" -eq '') { Skip-Case $what "no point for the $Edge edge"; return }
    Move-To $spot.X $spot.Y
    $under = @([KaleoCi.DropProbe]::At($spot.X, $spot.Y))
    $place = [KaleoCi.DropProbe]::Place((Get-DockHwnd))
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $came = -1
    while ($clock.ElapsedMilliseconds -le 1500) {
        if (Test-DockIn) { $came = [int]$clock.ElapsedMilliseconds; break }
        Start-Sleep -Milliseconds 20
    }
    Note "control, the plain pointer at $($spot.X),$($spot.Y): the dock $(if ($came -ge 0) { "came out after $came ms" } else { 'did not come out within 1.5 s' })"
    Note "control, as the pointer arrived Windows found under it: $(if ($under.Count) { $under[0] } else { 'nothing' })"
    Note "control, the hidden dock then: $place"
    Send-PointerTo ([int]([KaleoCi.Native]::GetSystemMetrics(0) / 2)) ([int]([KaleoCi.Native]::GetSystemMetrics(1) / 2))
    $script:at = [pscustomobject]@{ X = [int]([KaleoCi.Native]::GetSystemMetrics(0) / 2); Y = [int]([KaleoCi.Native]::GetSystemMetrics(1) / 2) }
    try {
        Wait-Until -TimeoutMs 10000 -What 'the dock hidden again after the control' -Condition { -not (Test-DockIn) } | Out-Null
    } catch {
        Skip-Case $what 'the dock did not hide again after the pointer had been at its edge'
        return
    }
    $from = Get-LogLength
    if (-not (Start-Drag)) {
        Skip-Case $what "the drag did not begin: $((Get-Said) -join ', ')"
        Send-Button $false
        return
    }
    Move-To $spot.X $spot.Y
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $out = -1
    while ($clock.ElapsedMilliseconds -le 1500) {
        if (Test-DockIn) { $out = [int]$clock.ElapsedMilliseconds; break }
        Start-Sleep -Milliseconds 20
    }
    Check ($out -ge 0) "the dock comes out within 1.5 s of the file resting at its edge$(if ($out -ge 0) { " (after $out ms)" })"
    if ($out -lt 0) {
        Write-DropChain $spot.X $spot.Y "at the $Edge edge of the hidden dock"
        # Whether the hidden dock's strip is under that point at all.
        Note "the hidden dock: $([KaleoCi.DropProbe]::Place((Get-DockHwnd)))"
    }
    # Longer than the dock waits before it hides again (300 ms), eight
    # times over.
    $left = 0
    $clock.Restart()
    while ($clock.ElapsedMilliseconds -le 2600) {
        if (-not (Test-DockIn)) { $left++ }
        Start-Sleep -Milliseconds 50
    }
    if ($out -ge 0) { Check ($left -eq 0) "the dock stays out for 2.6 s while the file is held over it$(if ($left) { " (gone in $left of the looks)" })" }
    Check (-not (Test-TaskbarVisible)) "Windows' taskbar stayed hidden while the file was at the edge"
    Check (Complete-Drag) 'the drag was still alive: the drop arrived on the other window'
    $hid = $false
    try { Wait-Until -TimeoutMs 6000 -What 'the dock hidden again' -Condition { -not (Test-DockIn) } | Out-Null; $hid = $true } catch { }
    if ($out -ge 0) { Check $hid 'the dock hides again once the file has left it' }
    Write-HoldLog $from
    Save-Screen "hidden-$Edge"
}

# Presses on the drag's source window and waits for the drag to begin.
function Start-Drag {
    Remove-Item $script:said -ErrorAction SilentlyContinue
    Move-To $SourceAt.X $SourceAt.Y
    Start-Sleep -Milliseconds 200
    Send-Button $true
    return Wait-Said '^started$'
}

# Lets the file go over the drop window. True when the drop arrived.
function Complete-Drag {
    Move-To $TargetAt.X $TargetAt.Y
    # A last small move, so the window under the file hears it arrive.
    Move-To ($TargetAt.X + 6) ($TargetAt.Y + 4) 3
    Start-Sleep -Milliseconds 200
    Send-Button $false
    return Wait-Said '^dropped files=1$'
}

function Get-Front { [KaleoCi.Native]::GetForegroundWindow() }

# The whole screen as a picture, in $OutDir and in the log (KALEO_SHOT).
function Save-Screen([string]$Name) {
    $width = [KaleoCi.Native]::GetSystemMetrics(0)
    $height = [KaleoCi.Native]::GetSystemMetrics(1)
    $bitmap = New-Object Drawing.Bitmap $width, $height
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    $graphics.CopyFromScreen(0, 0, 0, 0, $bitmap.Size)
    $graphics.Dispose()
    $file = Join-Path $OutDir "$Name.png"
    $bitmap.Save($file, [Drawing.Imaging.ImageFormat]::Png)
    $bitmap.Dispose()
    $data = [Convert]::ToBase64String([IO.File]::ReadAllBytes($file))
    $size = 12000
    $count = [Math]::Ceiling($data.Length / $size)
    for ($i = 0; $i -lt $count; $i++) {
        Write-Host "KALEO_SHOT drag-$Name $($i + 1)/$count $($data.Substring($i * $size, [Math]::Min($size, $data.Length - $i * $size)))"
    }
}

# Waits up to $WithinMs for $Hwnd to be the window in front. Returns the ms
# it took, or -1.
function Wait-Front([IntPtr]$Hwnd, [int]$WithinMs) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ($clock.ElapsedMilliseconds -le $WithinMs) {
        if ((Get-Front) -eq $Hwnd) { return [int]$clock.ElapsedMilliseconds }
        Start-Sleep -Milliseconds 20
    }
    return -1
}

# What the dock's log says of this case: every "drag hold" line, and
# whether Windows refused to bring the window forward.
function Write-HoldLog([long]$From) {
    $log = Read-LogSince $From
    $lines = @($log -split "`n" | Where-Object { $_ -match 'drag hold:|drop target:|did not bring the window to the front' })
    foreach ($line in $lines) { Write-Host "    log | $($line.Trim())" }
    $refused = @($lines | Where-Object { $_ -match 'did not bring the window to the front' }).Count
    Note "the dock's log has $refused 'Windows did not bring the window to the front' line(s) in this case"
    # A file's name or path must never be in the log.
    Check (-not ($log -match 'carried\.txt')) "the dock's log does not name the file that was dragged"
}

# Why the dock did or didn't act, from outside it: what Windows finds
# under the file where it rests (the chain a drag walks), the processes
# that are the dock's, and what the drag itself was answered there. Never
# a verdict, only notes for whoever reads a red case.
function Write-DropChain([int]$X, [int]$Y, [string]$Where) {
    $ours = @(Get-Process -Name 'kaleo-dock', 'msedgewebview2' -ErrorAction SilentlyContinue | ForEach-Object { "$($_.ProcessName)=$($_.Id)" })
    Note "under the file $Where ($X,$Y), from the window at the point up; processes: $($ours -join ' ')"
    foreach ($line in [KaleoCi.DropProbe]::At($X, $Y)) { Write-Host "    window | $line" }
    # One answer per window the file crossed, in order; the last is the
    # answer where it rests now.
    $answers = @(Get-Said | Where-Object { $_ -match '^answer=' } | ForEach-Object { $_ -replace '^answer=', '' })
    if ($answers.Count) {
        Note "the drag was answered on its way: $($answers -join ' | ')"
        Note "the answer where the file rests: $($answers[-1])"
    } else {
        Note 'the drag was answered: nothing was said'
    }
}

# What the drag is answered where the file is now: the last answer its
# source was given. '' when nothing was said.
function Get-Answer {
    $answers = @(Get-Said | Where-Object { $_ -match '^answer=' } | ForEach-Object { $_ -replace '^answer=', '' })
    if ($answers.Count) { return $answers[-1] }
    return ''
}

$dock = $null
$run = $null
$windows = $null
$hideWas = $null
$edgeWas = $null
try {
    $null = Install-Dock $Installer
    $dock = Find-InstalledDock
    Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
    $env:KALEO_LOG = 'debug'
    $started = Get-LogLength
    $run = Start-Dock $dock
    Remove-Item Env:\KALEO_LOG -ErrorAction SilentlyContinue
    Start-Sleep -Seconds 2
    # What the dock's own windows answered when Kaleo's drop target went on
    # them (one line, again only when the answer changes).
    $took = @((Read-LogSince $started) -split "`n" | Where-Object { $_ -match 'drop target:' })
    if ($took.Count) { foreach ($line in $took) { Write-Host "    log | $($line.Trim())" } } else { Note "the dock's log has no 'drop target:' line since it started" }
    Set-NotepadWindows 1
    $button = Wait-AppButton '^Notepad, 1 window'
    if ($null -eq $button) { throw 'Notepad never showed in the dock' }
    $icon = Get-Centre $button
    $windows = Start-DragWindows
    $notepad = (Get-NotepadWindows)[0].MainWindowHandle

    Write-Host '== A file passed quickly over an icon brings nothing forward'
    $from = Get-LogLength
    if (-not (Start-Drag)) {
        Skip-Case 'a quick pass over the icon' "the drag did not begin: $((Get-Said) -join ', ')"
        Send-Button $false
    } elseif ((Get-Front) -eq $notepad) {
        Skip-Case 'a quick pass over the icon' 'Notepad was in front before the file reached the dock'
        [void](Complete-Drag)
    } else {
        Move-To $icon.X $icon.Y
        Start-Sleep -Milliseconds 250
        Move-To $TargetAt.X $TargetAt.Y
        Check ((Wait-Front $notepad 1200) -lt 0) 'a file that rested 250 ms on the icon and left: Notepad did not come forward'
        Check (Complete-Drag) 'the drag was still alive: the drop arrived on the other window'
        Write-HoldLog $from
    }

    # KD-302: the page answers a moment after it is told where the file is,
    # so its word on the icon can come when the file has already left. A
    # late word that started a wait brought the window forward for a file
    # long gone. Twenty flicks across the icon in two steps each way.
    Write-Host '== A file flicked across an icon twenty times brings nothing forward'
    $flick = 'twenty quick flicks across the icon'
    $from = Get-LogLength
    if (-not (Start-Drag)) {
        Skip-Case $flick "the drag did not begin: $((Get-Said) -join ', ')"
        Send-Button $false
    } elseif ((Get-Front) -eq $notepad) {
        Skip-Case $flick 'Notepad was in front before the file reached the dock'
        [void](Complete-Drag)
    } else {
        $above = [pscustomobject]@{ X = $icon.X; Y = [math]::Max(0, $icon.Y - 220) }
        Move-To $above.X $above.Y
        $came = 0
        for ($n = 1; $n -le 20; $n++) {
            Move-To $icon.X $icon.Y 2 6
            Move-To $above.X $above.Y 2 6
            Start-Sleep -Milliseconds 40
            if ((Get-Front) -eq $notepad) { $came = $n; break }
        }
        # Longer than a rest would take, in case a wait was started.
        if ($came -eq 0 -and (Wait-Front $notepad 1200) -ge 0) { $came = 21 }
        Check ($came -eq 0) "twenty flicks across Notepad's icon and Notepad did not come forward$(if ($came -eq 21) { ': it came after the last flick' } elseif ($came) { ": it came at flick $came" })"
        Check (-not (Test-PreviewsShown)) 'no previews opened for a file that only passed'
        Check (Complete-Drag) 'the drag was still alive: the drop arrived on the other window'
        Write-HoldLog $from
    }

    # KD-313: the file crosses an icon, leaves the dock and is back over
    # plain glass within milliseconds. The page's word about the icon can
    # arrive when the file is over the dock again, and must not count: the
    # file rests on plain glass, and nothing may come forward.
    Write-Host '== A file that crossed an icon, left the dock and came back onto plain glass brings nothing forward'
    $back = 'a file back on plain glass after crossing an icon'
    $from = Get-LogLength
    $dockRect = Get-DockWindowRect
    if ($null -eq $dockRect) {
        Skip-Case $back "the dock's window was not found"
    } elseif (-not (Start-Drag)) {
        Skip-Case $back "the drag did not begin: $((Get-Said) -join ', ')"
        Send-Button $false
    } elseif ((Get-Front) -eq $notepad) {
        Skip-Case $back 'Notepad was in front before the file reached the dock'
        [void](Complete-Drag)
    } else {
        # Plain glass: the dock's own padding at its left end, level with
        # the icons, where no button is.
        $glass = [pscustomobject]@{ X = $dockRect.Left + 5; Y = $icon.Y }
        $names = @(Get-Buttons (Get-DockHwnd) | Where-Object {
                $r = $_.Current.BoundingRectangle
                $glass.X -ge $r.X -and $glass.X -lt ($r.X + $r.Width) -and $glass.Y -ge $r.Y -and $glass.Y -lt ($r.Y + $r.Height)
            } | ForEach-Object { $_.Current.Name })
        if ($names.Count) {
            Skip-Case $back "the point taken for plain glass ($($glass.X),$($glass.Y)) is on '$($names -join "', '")'"
            [void](Complete-Drag)
        } else {
            $above = [pscustomobject]@{ X = $icon.X; Y = [math]::Max(0, $icon.Y - 220) }
            $came = 0
            for ($n = 1; $n -le 10; $n++) {
                Move-To $above.X $above.Y 2 6
                # Across the icon, out above the dock, and straight back
                # onto plain glass.
                Move-To $icon.X $icon.Y 2 4
                Move-To $above.X $above.Y 1 2
                Move-To $glass.X $glass.Y 1 2
                # Longer than a rest takes, on plain glass.
                if ((Wait-Front $notepad 900) -ge 0) { $came = $n; break }
            }
            Check ($came -eq 0) "ten times across Notepad's icon, out and back onto plain glass, and Notepad did not come forward$(if ($came) { ": it came at round $came" })"
            Check (-not (Test-PreviewsShown)) 'no previews opened for a file resting on plain glass'
            Check (Complete-Drag) 'the drag was still alive: the drop arrived on the other window'
        }
        Write-HoldLog $from
    }

    Write-Host '== A file rested on the icon of an app with one window brings that window forward'
    $from = Get-LogLength
    if (-not (Start-Drag)) {
        Skip-Case 'a rest on the icon of an app with one window' "the drag did not begin: $((Get-Said) -join ', ')"
        Send-Button $false
    } elseif ((Get-Front) -eq $notepad) {
        Skip-Case 'a rest on the icon of an app with one window' 'Notepad was in front before the file reached the dock'
        [void](Complete-Drag)
    } else {
        Move-To $icon.X $icon.Y
        $took = Wait-Front $notepad 1500
        Check ($took -ge 0) "Notepad's window is in front within 1.5 s of the file resting on its icon$(if ($took -ge 0) { " (after $took ms)" } else { ": in front is '$((Get-Process | Where-Object { $_.MainWindowHandle -eq (Get-Front) } | Select-Object -First 1).ProcessName)'" })"
        Check (-not (Test-TaskbarVisible)) "Windows' taskbar stayed hidden while the file was over the dock"
        Check (-not (Test-PreviewsShown)) 'no previews opened for an app with one window'
        Write-DropChain $icon.X $icon.Y "on Notepad's icon"
        # KD-300: a drop on an app's icon does nothing, so the pointer must
        # not promise a copy there. The window came forward all the same.
        Check ((Get-Answer) -eq 'None') "over an app's icon the drag is answered None, not Copy (it is '$(Get-Answer)')"
        $alive = @(Get-Said | Where-Object { $_ -match '^ended' }).Count -eq 0
        Check $alive 'the drag did not end when the window came forward'
        Check (Complete-Drag) 'the drag was still alive: the drop arrived on the other window'
        Write-HoldLog $from
        Save-Screen 'one-window'
    }

    # The same rest once more, with the file carried as File Explorer
    # carries it (the shell's own data object), not as a program's own list
    # of files. A dock that acts for one and not for the other is refusing
    # the data, not the drag: the two rounds side by side say which.
    Write-Host '== The same rest, with the file as File Explorer hands it over'
    $shell = 'a rest on the icon with the file as File Explorer hands it'
    if ($windows -and -not $windows.HasExited) { Stop-Process -Id $windows.Id -Force -ErrorAction SilentlyContinue }
    $windows = $null
    try { $windows = Start-DragWindows 'shell' } catch { Skip-Case $shell "the drag's windows did not come up for it: $($_.Exception.Message)" }
    if ($null -ne $windows) {
        $from = Get-LogLength
        if (-not (Start-Drag)) {
            Skip-Case $shell "the drag did not begin: $((Get-Said) -join ', ')"
            Send-Button $false
        } elseif ((Get-Front) -eq $notepad) {
            Skip-Case $shell 'Notepad was in front before the file reached the dock'
            [void](Complete-Drag)
        } else {
            Move-To $icon.X $icon.Y
            $took = Wait-Front $notepad 1500
            Check ($took -ge 0) "with Explorer's kind of file, Notepad's window is in front within 1.5 s of the rest on its icon$(if ($took -ge 0) { " (after $took ms)" })"
            Write-DropChain $icon.X $icon.Y "on Notepad's icon, Explorer's kind of file"
            Check (Complete-Drag) 'the drag was still alive: the drop arrived on the other window'
            Write-HoldLog $from
        }
        Stop-Process -Id $windows.Id -Force -ErrorAction SilentlyContinue
    }
    # The rest of the check drags a program's own list again.
    $windows = Start-DragWindows

    # A file let go over the dock stays a file: it must never take the
    # page's place (a web view left to itself shows a dropped file where
    # the page was). Let go on an app's icon, where a drop does nothing.
    Write-Host '== A file dropped on the dock leaves the dock as it is'
    $dropped = 'a file dropped on an icon'
    $from = Get-LogLength
    if (-not (Start-Drag)) {
        Skip-Case $dropped "the drag did not begin: $((Get-Said) -join ', ')"
        Send-Button $false
    } else {
        Move-To $icon.X $icon.Y
        Start-Sleep -Milliseconds 200
        Send-Button $false
        if (-not (Wait-Said '^ended')) {
            Skip-Case $dropped "the drag did not end when the button was let go: $((Get-Said) -join ', ')"
        } else {
            $ended = (Get-Said | Where-Object { $_ -match '^ended' }) -join ', '
            Note "the drag said: $ended"
            Check ($ended -match 'effect=None') "a file let go on an app's icon is not taken: the drag ends with None ($ended)"
            # Time for a page that was going anywhere to have gone.
            Start-Sleep -Milliseconds 1500
            Check (-not $run.Process.HasExited) 'the dock is still running after the drop'
            Check ($null -ne (Wait-AppButton '^Notepad, 1 window' 3000)) "after the drop the dock still shows its apps: the file did not take the page's place"
            $shown = 0
            try {
                $all = [Windows.Automation.AutomationElement]::FromHandle((Get-DockHwnd)).FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)
                $shown = @($all | Where-Object { $_.Current.Name -match 'carried by drag-hold' }).Count
            } catch { Note "the dock's content could not be read for the file's text: $($_.Exception.Message)" }
            Check ($shown -eq 0) "the file's own text is nowhere in the dock"
            # A page that went anywhere starts a load, and the dock logs
            # every one of its page's ("startup mark step=page_started").
            $loads = @((Read-LogSince $from) -split "`n" | Where-Object { $_ -match 'step="?page_started' }).Count
            Check ($loads -eq 0) "the dock's page did not start loading anything after the drop$(if ($loads) { " ($loads load(s) in the log)" })"
        }
        Write-HoldLog $from
        Save-Screen 'dropped'
    }

    Write-Host '== A file rested on the icon of an app with two windows opens the previews, and a rest on one picks it'
    Set-NotepadWindows 2
    $button = Wait-AppButton '^Notepad, 2 windows'
    $from = Get-LogLength
    if ($null -eq $button) {
        Skip-Case 'a rest on the icon of an app with two windows' 'the dock never showed Notepad with 2 windows'
    } elseif (-not (Start-Drag)) {
        Skip-Case 'a rest on the icon of an app with two windows' "the drag did not begin: $((Get-Said) -join ', ')"
        Send-Button $false
    } else {
        $icon = Get-Centre $button
        Move-To $icon.X $icon.Y
        $opened = $false
        try { Wait-Until -TimeoutMs 1500 -What 'the previews' -Condition { Test-PreviewsShown } | Out-Null; $opened = $true } catch { }
        Check $opened 'the previews open within 1.5 s of the file resting on the icon'
        if (-not $opened) { Write-DropChain $icon.X $icon.Y "on Notepad's icon" }
        Check (-not (Test-TaskbarVisible)) "Windows' taskbar stayed hidden while the file was over the dock"
        if ($opened) {
            Start-Sleep -Milliseconds 400
            # A preview by its name where UI Automation has it, else the
            # first of two side by side: the card's left quarter.
            $tiles = @(Get-Buttons (Get-PreviewHwnd) | Where-Object { $_.Current.Name -match 'Window \d\.txt' })
            $wanted = $null
            if ($tiles.Count -gt 0) {
                $tile = $tiles[0]
                $on = Get-Centre $tile
                $wanted = Get-NotepadWindows | Where-Object { $tile.Current.Name -match [regex]::Escape(($_.MainWindowTitle -replace ' - Notepad$', '')) } | Select-Object -First 1
                Note "the preview rested on: '$($tile.Current.Name)'"
            } else {
                $card = Get-WindowRect (Get-PreviewHwnd)
                $on = [pscustomobject]@{ X = [int]($card.Left + ($card.Right - $card.Left) / 4); Y = [int](($card.Top + $card.Bottom) / 2) }
                Note "no preview is named to UI Automation ($((Get-Buttons (Get-PreviewHwnd) | ForEach-Object { $_.Current.Name }) -join ' | ')); resting on the card's left quarter at $($on.X),$($on.Y)"
            }
            $ours = @(Get-NotepadWindows | ForEach-Object { $_.MainWindowHandle })
            if ($ours -contains (Get-Front)) {
                Skip-Case 'a rest on a preview' 'a Notepad window was in front before the file reached the previews'
            } else {
                Move-To $on.X $on.Y
                $clock = [Diagnostics.Stopwatch]::StartNew()
                $took = -1
                while ($clock.ElapsedMilliseconds -le 1500) {
                    $front = Get-Front
                    if ($(if ($wanted) { $front -eq $wanted.MainWindowHandle } else { $ours -contains $front })) { $took = [int]$clock.ElapsedMilliseconds; break }
                    Start-Sleep -Milliseconds 20
                }
                Check ($took -ge 0) "the window of the preview the file rested on is in front within 1.5 s$(if ($took -ge 0) { " (after $took ms)" })"
                $closed = $false
                try { Wait-Until -TimeoutMs 2000 -What 'the previews closed' -Condition { -not (Test-PreviewsShown) } | Out-Null; $closed = $true } catch { }
                Check $closed 'the previews close once a window was picked'
            }
        }
        Check (Complete-Drag) 'the drag was still alive: the drop arrived on the other window'
        Write-HoldLog $from
        Save-Screen 'two-windows'
    }

    # The drop the owner will try: a file onto the File shelf's tile in the
    # dock parks it there. The dock starts again with the tile pinned and an
    # empty shelf, and its settings and the shelf go back as they were.
    Write-Host "== A file dropped on the File shelf's tile in the dock is parked there"
    $parked = "a file dropped on the File shelf's tile"
    Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
    $edgeWas = Get-DockEdge
    Stop-Dock $dock $run.Process
    $run = $null
    $shelfFile = Join-Path $script:DataDir 'shelf.json'
    $shelfKept = "$shelfFile.kept-by-drag-hold"
    if (Test-Path $shelfFile) { Move-Item $shelfFile $shelfKept -Force }
    $settingsWas = Add-ShelfTile
    try {
        $env:KALEO_LOG = 'debug'
        $run = Start-Dock $dock
        Remove-Item Env:\KALEO_LOG -ErrorAction SilentlyContinue
        Start-Sleep -Seconds 2
        $tile = Wait-AppButton '^File shelf' 15000
        if ($null -eq $tile) {
            Skip-Case $parked 'the dock never showed the File shelf tile that was pinned to it'
        } else {
            Note "the tile before the drop: '$($tile.Current.Name)'"
            $on = Get-Centre $tile
            $from = Get-LogLength
            if (-not (Start-Drag)) {
                Skip-Case $parked "the drag did not begin: $((Get-Said) -join ', ')"
                Send-Button $false
            } else {
                Move-To $on.X $on.Y
                Start-Sleep -Milliseconds 300
                Write-DropChain $on.X $on.Y "on the File shelf's tile"
                Check ((Get-Answer) -eq 'Copy') "over the File shelf's tile the drag is answered Copy (it is '$(Get-Answer)')"
                Send-Button $false
                if (-not (Wait-Said '^ended')) {
                    Skip-Case $parked "the drag did not end when the button was let go: $((Get-Said) -join ', ')"
                } else {
                    Note "the drag said: $((Get-Said | Where-Object { $_ -match '^ended' }) -join ', ')"
                    $now = Wait-AppButton '^File shelf, 1 file' 5000
                    Check ($null -ne $now) "the tile says 'File shelf, 1 file' within 5 s of the drop$(if ($null -eq $now) { ": it says '$((Get-Buttons (Get-DockHwnd) | Where-Object { $_.Current.Name -match '^File shelf' } | Select-Object -First 1).Current.Name)'" })"
                    Check (Test-Path $shelfFile) 'the shelf kept the file (shelf.json is there)'
                    $loads = @((Read-LogSince $from) -split "`n" | Where-Object { $_ -match 'step="?page_started' }).Count
                    Check ($loads -eq 0) "the dock's page did not start loading anything after the drop$(if ($loads) { " ($loads load(s) in the log)" })"
                }
                Write-HoldLog $from
                Save-Screen 'shelf-tile'
            }
        }
    } finally {
        if ($run) { try { Stop-Dock $dock $run.Process } catch { Fail "quit after the shelf's case: $($_.Exception.Message)" } }
        $run = $null
        Set-Content -Path (Join-Path $script:DataDir 'settings.json') -Value $settingsWas -Encoding utf8NoBOM -NoNewline
        Remove-Item $shelfFile -ErrorAction SilentlyContinue
        if (Test-Path $shelfKept) { Move-Item $shelfKept $shelfFile -Force }
    }

    # KD-298: what gives the dock's web view new windows must not cost the
    # dock its ear for a file. With the test build, which has the cues.
    if ($BenchDir) {
        Write-Host '== The dock still hears a file after its page process is recycled, after a long hide, and with a new browser process'
        $bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
        if ($windows -and -not $windows.HasExited) { Stop-Process -Id $windows.Id -Force -ErrorAction SilentlyContinue }
        $windows = $null
        Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
        if (Test-Path $shelfFile) { Move-Item $shelfFile $shelfKept -Force }
        $settingsWas = Add-ShelfTile
        try {
            $env:KALEO_LOG = 'debug'
            $begun = Get-LogLength
            $run = Start-Dock $bench 'renderer-limit,recycle-now'
            Remove-Item Env:\KALEO_LOG -ErrorAction SilentlyContinue
            Start-Sleep -Seconds 2
            Set-NotepadWindows 1
            # First as it starts, so a later red case is the change's and
            # not the test build's.
            Test-StillHears 'the test build has started' 1 $begun

            $begun = Get-LogLength
            $dockCases = 'a rest on an icon', "a drop on the File shelf's tile"
            if (Invoke-Recycle 'KaleoBenchRecycle' 'KaleoBenchUnlock' 'the page process was recycled' $dockCases) {
                Test-StillHears 'the page process was recycled' 2 $begun
            }

            $begun = Get-LogLength
            if (Invoke-Recycle 'KaleoBenchHiddenIdle' 'KaleoBenchShow' 'a long hide' $dockCases) {
                Test-StillHears 'a long hide' 3 $begun
            }

            # A new browser process: when WebView2's browser process ends
            # the app quits through its usual exit, which puts the taskbar
            # back, and the dock that starts next builds its web view anew.
            $fresh = 'a new browser process'
            $dockPid = $run.Process.Id
            # The browser process is the web view process without a
            # --type; pages, the GPU process and the rest are its children.
            # It is the dock's own child, or, where WebView2 kept the one
            # an earlier dock started for the same data folder, it names a
            # dock as its host. Run 51752052594 found none by the parent
            # alone and judged nothing here, without saying what was there.
            $views = @(Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" -ErrorAction SilentlyContinue)
            $tops = @($views | Where-Object { "$($_.CommandLine)" -notmatch '--type=' })
            $browser = @($tops | Where-Object { $_.ParentProcessId -eq $dockPid })
            $how = "the dock's own child"
            if ($browser.Count -ne 1) {
                $browser = @($tops | Where-Object { "$($_.CommandLine)" -match '--webview-exe-name=kaleo-dock' })
                $how = 'names a dock as its host'
            }
            if ($browser.Count -ne 1) {
                # What is there, for whoever reads this: never the command
                # line itself, which has the data folder's path in it.
                Note "the dock is process $dockPid; web view processes:"
                foreach ($view in $views) {
                    $line = "$($view.CommandLine)"
                    $type = if ($line -match '--type=([a-z-]+)') { $Matches[1] } elseif ($line) { 'none' } else { 'unreadable' }
                    $forDock = if ($line -match '--webview-exe-name=([^\s"]+)') { $Matches[1] } else { 'no host named' }
                    Write-Host "    web view | process=$($view.ProcessId) parent=$($view.ParentProcessId) type=$type host=$forDock"
                }
                Skip-Case "a rest on an icon after $fresh" "the dock has $($browser.Count) browser processes of its own, not one"
                Skip-Case "a drop on the File shelf's tile after $fresh" 'no browser process to end'
            } else {
                Note "the dock's browser process is $($browser[0].ProcessId) ($how)"
                $null = $run.Process.Handle
                $begun = Get-LogLength
                Stop-Process -Id $browser[0].ProcessId -Force
                $left = $false
                try { Wait-Until -TimeoutMs 20000 -What 'the dock quitting after its browser process ended' -Condition { $run.Process.HasExited } | Out-Null; $left = $true } catch { }
                Check $left 'the dock quits when its browser process ends'
                if ($left) {
                    $run = $null
                    Start-Sleep -Seconds 2
                    Check (Test-TaskbarVisible) "Windows' taskbar is back after the dock quit for its browser process"
                    foreach ($line in @((Read-LogSince $begun) -split "`n" | Where-Object { $_ -match 'browser process ended' })) { Write-Host "    log | $($line.Trim())" }
                    # Nothing is meant to start the dock again after a
                    # quit; if something did, that dock is the one to try.
                    $again = Get-Process -Name 'kaleo-dock-bench' -ErrorAction SilentlyContinue | Select-Object -First 1
                    if ($again) {
                        Note "a dock was started again by itself after the quit (process $($again.Id)); the cases go on with it"
                        $null = $again.Handle
                        $run = [pscustomobject]@{ Process = $again }
                        try { Wait-Until -TimeoutMs 30000 -What 'that dock on screen' -Condition { (Get-DockHwnd) -ne [IntPtr]::Zero } | Out-Null } catch { }
                    } else {
                        $env:KALEO_LOG = 'debug'
                        $begun = Get-LogLength
                        $run = Start-Dock $bench 'renderer-limit,recycle-now'
                        Remove-Item Env:\KALEO_LOG -ErrorAction SilentlyContinue
                    }
                    Start-Sleep -Seconds 2
                    Test-StillHears $fresh 4 $begun
                } else {
                    Skip-Case "a rest on an icon after $fresh" 'the dock did not quit, so no new browser process came'
                    Skip-Case "a drop on the File shelf's tile after $fresh" 'the dock did not quit'
                }
            }
        } finally {
            Remove-Item Env:\KALEO_LOG -ErrorAction SilentlyContinue
            if ($run -and -not $run.Process.HasExited) { try { Stop-Dock $bench $run.Process } catch { Fail "quit of the test build: $($_.Exception.Message)" } }
            $run = $null
            Set-Content -Path (Join-Path $script:DataDir 'settings.json') -Value $settingsWas -Encoding utf8NoBOM -NoNewline
            Remove-Item $shelfFile -ErrorAction SilentlyContinue
            if (Test-Path $shelfKept) { Move-Item $shelfKept $shelfFile -Force }
            Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
        }
        # The hidden-dock cases drag a program's own list again.
        $windows = Start-DragWindows
    }

    # KD-298, the widgets' window: it had the dock's fault, so a file let go
    # on Pinned files or on the File shelf on the desktop went nowhere.
    Write-Host '== A file dropped on the File shelf and on Pinned files on the desktop is kept'
    $desk = if ($BenchDir) { Join-Path $BenchDir 'kaleo-dock-bench.exe' } else { $dock }
    if ($windows -and -not $windows.HasExited) { Stop-Process -Id $windows.Id -Force -ErrorAction SilentlyContinue }
    $windows = $null
    Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
    $pinsFile = Join-Path $script:DataDir 'pins.json'
    $pinsKept = "$pinsFile.kept-by-drag-hold"
    if (Test-Path $shelfFile) { Move-Item $shelfFile $shelfKept -Force }
    if (Test-Path $pinsFile) { Move-Item $pinsFile $pinsKept -Force }
    $settingsWas = Add-DeskWidgets
    try {
        $env:KALEO_LOG = 'debug'
        $begun = Get-LogLength
        $run = if ($BenchDir) { Start-Dock $desk 'renderer-limit,recycle-now' } else { Start-Dock $desk }
        Remove-Item Env:\KALEO_LOG -ErrorAction SilentlyContinue
        Start-Sleep -Seconds 3
        try { Wait-Until -TimeoutMs 20000 -What "the widgets' window" -Condition { (Get-WidgetsHwnd) -ne [IntPtr]::Zero } | Out-Null } catch { Note "the widgets' window did not come within 20 s" }
        $took = @((Read-LogSince $begun) -split "`n" | Where-Object { $_ -match 'drop target:' -and $_ -notmatch 'a drag came over' })
        foreach ($line in $took) { Write-Host "    log | $($line.Trim())" }
        Test-DeskDrops 'the dock has started' 1
        if ($BenchDir) {
            $deskCases = 'a drop on the File shelf on the desktop', 'a drop on Pinned files on the desktop'
            $begun = Get-LogLength
            if (Invoke-Recycle 'KaleoBenchRecycle' 'KaleoBenchUnlock' 'the page process was recycled' $deskCases) {
                $took = @((Read-LogSince $begun) -split "`n" | Where-Object { $_ -match 'drop target:' -and $_ -notmatch 'a drag came over' })
                foreach ($line in $took) { Write-Host "    log | $($line.Trim())" }
                Test-DeskDrops 'the page process was recycled' 2
            }
        }
        Save-Screen 'desk-drops'
    } finally {
        Remove-Item Env:\KALEO_LOG -ErrorAction SilentlyContinue
        if ($run -and -not $run.Process.HasExited) { try { Stop-Dock $desk $run.Process } catch { Fail "quit after the desktop's cases: $($_.Exception.Message)" } }
        $run = $null
        Set-Content -Path (Join-Path $script:DataDir 'settings.json') -Value $settingsWas -Encoding utf8NoBOM -NoNewline
        Remove-Item $shelfFile, $pinsFile -ErrorAction SilentlyContinue
        if (Test-Path $shelfKept) { Move-Item $shelfKept $shelfFile -Force }
        if (Test-Path $pinsKept) { Move-Item $pinsKept $pinsFile -Force }
    }
    # The hidden-dock cases drag a program's own list again.
    $windows = Start-DragWindows

    # KD-285, with "Hide the dock automatically" on: the dock starts again
    # for it, then goes round the four edges.
    $hideWas = Set-DockHide 'always'
    $env:KALEO_LOG = 'debug'
    $run = Start-Dock $dock
    Remove-Item Env:\KALEO_LOG -ErrorAction SilentlyContinue
    # Past start-up, whose first hide waits.
    Start-Sleep -Seconds 3
    foreach ($edge in 'bottom', 'top', 'left', 'right') { Test-HiddenDock $edge }

    # KD-305: the same dock with the File shelf pinned to it. The dock
    # starts again for it.
    if ($windows -and -not $windows.HasExited) { Stop-Process -Id $windows.Id -Force -ErrorAction SilentlyContinue }
    $windows = $null
    try { Stop-Dock $dock $run.Process } catch { Fail "quit before the hidden dock's tile: $($_.Exception.Message)" }
    $run = $null
    if (Test-Path $shelfFile) { Move-Item $shelfFile $shelfKept -Force }
    $settingsWas = Add-ShelfTile
    try {
        $env:KALEO_LOG = 'debug'
        $run = Start-Dock $dock
        Remove-Item Env:\KALEO_LOG -ErrorAction SilentlyContinue
        Start-Sleep -Seconds 3
        Test-HiddenTile 'bottom' 1
        Test-HiddenTile 'left' 2
    } finally {
        Remove-Item Env:\KALEO_LOG -ErrorAction SilentlyContinue
        if ($run -and -not $run.Process.HasExited) { try { Stop-Dock $dock $run.Process } catch { Fail "quit after the hidden dock's tile: $($_.Exception.Message)" } }
        $run = $null
        Set-Content -Path (Join-Path $script:DataDir 'settings.json') -Value $settingsWas -Encoding utf8NoBOM -NoNewline
        Remove-Item $shelfFile -ErrorAction SilentlyContinue
        if (Test-Path $shelfKept) { Move-Item $shelfKept $shelfFile -Force }
    }
} catch {
    Fail $_.Exception.Message
} finally {
    Send-Button $false
    if ($windows -and -not $windows.HasExited) { Stop-Process -Id $windows.Id -Force -ErrorAction SilentlyContinue }
    Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
    if ($run) { try { Stop-Dock $dock $run.Process } catch { Fail "quit: $($_.Exception.Message)" } }
    # The dock's own settings as they were.
    if ($hideWas) { try { [void](Set-DockHide $hideWas) } catch { Note "the dock's hide setting was not put back: $_" } }
    if ($edgeWas) { try { Set-DockEdge $edgeWas } catch { Note "the dock's edge was not put back: $_" } }
    Check (Test-TaskbarVisible) 'the taskbar is back after quitting'
}

Write-Host "Drag hold: $script:passed check(s) passed, $script:failed failed, $($script:unjudged.Count) judged nothing$(if ($script:unjudged.Count) { ": $($script:unjudged -join '; ')" })"
if ($script:failed -gt 0) { throw "$script:failed drag hold check(s) failed" }
if ($script:unjudged.Count -gt 0) { throw "$($script:unjudged.Count) drag hold case(s) could not be judged: not a pass" }
