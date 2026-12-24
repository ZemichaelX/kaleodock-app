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
# Cases: a quick pass over the icon brings nothing forward; a rest on the
# icon of an app with one window brings that window forward within 1.5 s,
# Windows' taskbar stays hidden, and a drop elsewhere still arrives; a rest
# on the icon of an app with two windows opens the previews, and a rest on
# one of them brings that window forward. A case that could not be judged
# says NOT JUDGED and is never counted as passed; the last line says how
# many passed, failed and judged nothing.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$OutDir
)
. $PSScriptRoot/Kaleo.ps1
. $PSScriptRoot/Win32.ps1
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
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
function Start-DragWindows {
    Remove-Item $script:said -ErrorAction SilentlyContinue
    $process = Start-Process (Get-Process -Id $PID).Path -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-Sta', '-File', "`"$(Join-Path $PSScriptRoot 'DragSource.ps1')`"", '-Carried', "`"$carried`"", '-Out', "`"$script:said`""
    if (-not (Wait-Said '^ready$' 30000)) { throw "the drag's windows did not come up" }
    return $process
}
# Where DragSource.ps1 puts its two windows.
$SourceAt = [pscustomobject]@{ X = 120; Y = 100 }
$TargetAt = [pscustomobject]@{ X = 320; Y = 100 }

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
    $lines = @($log -split "`n" | Where-Object { $_ -match 'drag hold:|did not bring the window to the front' })
    foreach ($line in $lines) { Write-Host "    log | $($line.Trim())" }
    $refused = @($lines | Where-Object { $_ -match 'did not bring the window to the front' }).Count
    Note "the dock's log has $refused 'Windows did not bring the window to the front' line(s) in this case"
    # A file's name or path must never be in the log.
    Check (-not ($log -match 'carried\.txt')) "the dock's log does not name the file that was dragged"
}

$dock = $null
$run = $null
$windows = $null
try {
    Start-Process -FilePath $Installer -ArgumentList '/S' -Wait
    $dock = Find-InstalledDock
    Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
    $env:KALEO_LOG = 'debug'
    $run = Start-Dock $dock
    Remove-Item Env:\KALEO_LOG -ErrorAction SilentlyContinue
    Start-Sleep -Seconds 2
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
        $alive = @(Get-Said | Where-Object { $_ -match '^ended' }).Count -eq 0
        Check $alive 'the drag did not end when the window came forward'
        Check (Complete-Drag) 'the drag was still alive: the drop arrived on the other window'
        Write-HoldLog $from
        Save-Screen 'one-window'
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
} catch {
    Fail $_.Exception.Message
} finally {
    Send-Button $false
    if ($windows -and -not $windows.HasExited) { Stop-Process -Id $windows.Id -Force -ErrorAction SilentlyContinue }
    Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
    if ($run) { try { Stop-Dock $dock $run.Process } catch { Fail "quit: $($_.Exception.Message)" } }
    Check (Test-TaskbarVisible) 'the taskbar is back after quitting'
}

Write-Host "Drag hold: $script:passed check(s) passed, $script:failed failed, $($script:unjudged.Count) judged nothing$(if ($script:unjudged.Count) { ": $($script:unjudged -join '; ')" })"
if ($script:failed -gt 0) { throw "$script:failed drag hold check(s) failed" }
if ($script:unjudged.Count -gt 0) { throw "$($script:unjudged.Count) drag hold case(s) could not be judged: not a pass" }
