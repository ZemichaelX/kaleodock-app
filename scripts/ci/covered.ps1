# Widgets nobody can see rest, on every PR (the smoke job): a maximised
# window over the desktop stops their page, and it goes on the moment the
# window makes room, is minimised or closes. Only real Windows can show
# this: the events, the window over the desktop and WebView2's own idea of
# hidden are all its.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [int]$SampleSeconds = 15
)
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
. "$PSScriptRoot\Memory.ps1"
Add-Type -Path (Join-Path $PSScriptRoot 'Wakes.cs')
Add-Type -Path (Join-Path $PSScriptRoot 'Quiet.cs')
Add-Type -Namespace KaleoCi -Name Keys -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, System.UIntPtr extra);
[System.Runtime.InteropServices.DllImport("user32.dll")] public static extern bool SetForegroundWindow(System.IntPtr hwnd);
'@

$SW_MAXIMIZE = 3; $SW_MINIMIZE = 6; $SW_RESTORE = 9

# The CPU cycles the pages' processes and the app spend in $SampleSeconds.
function Measure-Cycles([int]$RootId, [string]$When, [int]$Seconds = $SampleSeconds) {
    $tree = Get-DockProcessTree $RootId
    $pids = [int[]]@($tree | ForEach-Object { [int]$_.ProcessId })
    $before = [KaleoCi.Wakes]::Take($pids)
    Start-Sleep -Seconds $Seconds
    $threads = [KaleoCi.Wakes]::Since($before, $pids)
    $renderers = @($tree | Where-Object { (Get-Role $_) -eq 'webview2 renderer' } | ForEach-Object { [int]$_.ProcessId })
    $row = [pscustomobject]@{
        When = $When
        Seconds = $Seconds
        RendererMegaCycles = [math]::Round((($threads | Where-Object Pid -in $renderers | Measure-Object MegaCycles -Sum).Sum ?? 0), 1)
        AllMegaCycles = [math]::Round((($threads | Measure-Object MegaCycles -Sum).Sum ?? 0), 1)
    }
    Write-Host "KALEO_COVERED $($row | ConvertTo-Json -Compress)"
    return $row
}

function Format-Rect($Rect) { return "$($Rect.Left),$($Rect.Top),$($Rect.Right),$($Rect.Bottom)" }

function Get-WorkArea {
    $rect = New-Object KaleoCi.Native+RECT
    [void][KaleoCi.Native]::SystemParametersInfoW(0x30, 0, [ref]$rect, 0) # SPI_GETWORKAREA
    return Format-Rect $rect
}

# A window's place as Windows draws it (DWMWA_EXTENDED_FRAME_BOUNDS).
function Get-Frame([IntPtr]$Hwnd) {
    $rect = New-Object KaleoCi.Native+RECT
    [void][KaleoCi.Native]::DwmGetWindowAttribute($Hwnd, 9, [ref]$rect, 16)
    return Format-Rect $rect
}

function Get-WidgetsArea {
    return Get-Frame ([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock widgets'))
}

# Whether the widgets have the whole work area, and it is $Area.
function Wait-Area([string]$What, [string]$Area) {
    try {
        Wait-Until -What "${What}: the widgets on $Area" -Condition { (Get-WorkArea) -eq $Area -and (Get-WidgetsArea) -eq $Area } | Out-Null
    } catch { Write-Host "  work area $(Get-WorkArea), widgets $(Get-WidgetsArea)"; throw }
}

function Wait-AreaOther([string]$What, [string]$Before) {
    try {
        Wait-Until -What "${What}: the widgets on a new work area" -Condition { (Get-WorkArea) -ne $Before -and (Get-WidgetsArea) -eq (Get-WorkArea) } | Out-Null
    } catch { Write-Host "  work area $(Get-WorkArea), widgets $(Get-WidgetsArea)"; throw }
    Write-Host "  $What | work area $(Get-WorkArea), was $Before"
}

# How often the dock told the widgets of another work area since $Since.
function Get-AreaChanges([long]$Since, [string]$What) {
    $lines = @((Read-LogSince $Since) -split "`n" | Where-Object { $_ -match 'dock: the work area changed' })
    Write-Host "  $What | told of a new work area $($lines.Count) times"
    $lines | ForEach-Object { Write-Host "    $($_.Trim())" }
    return $lines.Count
}

function Set-DockHide([string]$Hide) {
    $now = Get-Content $settingsFile -Raw | ConvertFrom-Json
    $now.dock | Add-Member -NotePropertyName hide -NotePropertyValue $Hide -Force
    Set-Content -Path $settingsFile -Value ($now | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM
}

# The widget at the bottom of the work area is still where it was put.
function Assert-Lowest([string]$When) {
    $item = (Get-Content $settingsFile -Raw | ConvertFrom-Json).widgets.items | Where-Object id -eq 4
    if ($item.y -ne $lowest) { throw "the lowest widget moved $When`: y $($item.y), was $lowest" }
}

# Does $Do, then waits for the app to say the page rests or goes on.
# Returns how long that took.
function Wait-Page([string]$What, [bool]$Resting, [scriptblock]$Do) {
    $offset = Get-LogLength
    $clock = [Diagnostics.Stopwatch]::StartNew()
    & $Do
    $line = "widgets: page why=.* resting=$($Resting.ToString().ToLower())"
    try {
        Wait-Until -TimeoutMs 10000 -What "${What}: '$line' in the log" -Condition { (Read-LogSince $offset) -match $line } | Out-Null
    } catch {
        Write-Host "  work area $(Get-WorkArea), widgets $(Get-WidgetsArea), in front $(Get-Frame ([KaleoCi.Native]::GetForegroundWindow()))"
        throw
    }
    Write-Host "  $What | $($clock.ElapsedMilliseconds) ms"
    return $clock.ElapsedMilliseconds
}

# Opens over-all.ps1's window and returns its process.
function Open-OverAll([string]$Look) {
    $script = Join-Path $PSScriptRoot 'over-all.ps1'
    $process = Start-Process pwsh -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-Sta', '-File', "`"$script`"", '-Look', $Look
    $script:overAll = $process
    Wait-Until -TimeoutMs 30000 -What "the $Look window over all" -Condition {
        if ($process.HasExited) { throw "the $Look window over all ended by itself" }
        $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI over all')
        $hwnd -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($hwnd)
    } | Out-Null
}

function Send-Keys([byte[]]$Keys) {
    # The Windows key is an extended one (1); 2 is up.
    $kind = { param($key) if ($key -eq 0x5B) { 1 } else { 0 } }
    foreach ($key in $Keys) { [KaleoCi.Keys]::keybd_event($key, 0, (& $kind $key), [UIntPtr]::Zero) }
    # A copy: Reverse turns the caller's own array round, and its next press with it.
    $up = [byte[]]$Keys.Clone()
    [array]::Reverse($up)
    foreach ($key in $up) { [KaleoCi.Keys]::keybd_event($key, 0, ((& $kind $key) -bor 2), [UIntPtr]::Zero) }
}

# Presses $Keys, then waits until $Hwnd has the keyboard, and in it what is
# called $Name.
function Wait-KeysAt([string]$What, [byte[]]$Keys, [IntPtr]$Hwnd, [string]$Name = '') {
    $offset = Get-LogLength
    $focused = { try { [Windows.Automation.AutomationElement]::FocusedElement.Current.Name } catch { '' } }
    Send-Keys $Keys
    try {
        Wait-Until -TimeoutMs 5000 -What $What -Condition {
            [KaleoCi.Native]::GetForegroundWindow() -eq $Hwnd -and (-not $Name -or (& $focused) -match $Name)
        } | Out-Null
    } catch {
        Write-Host "  in front $(Get-Frame ([KaleoCi.Native]::GetForegroundWindow())), focus on '$(& $focused)'"
        (Read-LogSince $offset) -split "`n" | Select-Object -Last 12 | ForEach-Object { Write-Host "    $($_.Trim())" }
        throw
    }
    Write-Host "  $What | '$(& $focused)'"
}

# F6: from the dock to each widget that can be seen, as they are read, and
# round to the dock; Shift+F6 back; Esc to the app that had the keyboard.
# $Window is over the Memory and CPU widgets and stays over them.
function Assert-F6([IntPtr]$Window) {
    $winT = [byte[]](0x5B, 0x54); $f6 = [byte[]](0x75); $back = [byte[]](0x10, 0x75); $esc = [byte[]](0x1B)
    $theDock = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock')
    $widgets = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock widgets')
    Wait-Until -What 'the dock taking the taskbar shortcuts' -Condition { (Read-LogSince 0) -match 'Win\+T and Win\+B act on the dock' } | Out-Null
    [void][KaleoCi.Native]::MoveWindow($Window, 360, 4, 420, 420, $true)
    [KaleoCi.Native]::mouse_event(0x0001, 0, 0, 0, [UIntPtr]::Zero)
    [void][KaleoCi.Keys]::SetForegroundWindow($Window)
    Wait-Until -What 'the app in front' -Condition { [KaleoCi.Native]::GetForegroundWindow() -eq $Window } | Out-Null

    $before = Get-LogLength
    Wait-KeysAt 'Win+T: the dock has the keyboard' $winT $theDock
    Wait-KeysAt 'F6: the first widget' $f6 $widgets '^Analog clock widget'
    # The point is in the Memory widget and under the app.
    $point = New-Object KaleoCi.Native+POINT
    $point.X = 500; $point.Y = 100
    $over = [KaleoCi.Native]::GetAncestor([KaleoCi.Native]::WindowFromPoint($point), 2)
    if ($over -ne $Window) { throw 'the widgets came over the app with the keyboard' }
    Wait-KeysAt 'F6: past the two under the app' $f6 $widgets '^Date widget'
    Wait-KeysAt 'F6: round to the dock' $f6 $theDock
    Wait-KeysAt 'Shift+F6: the last widget' $back $widgets '^Date widget'
    Wait-KeysAt 'Shift+F6: the one before' $back $widgets '^Analog clock widget'
    # Said, not failed: the way is the keyboard hook's, and right all the same.
    $wrong = [regex]::Matches((Read-LogSince $before), 'the page had Shift wrong at F6').Count
    Write-Host "  the page had Shift wrong at F6: $wrong time(s) in 5"
    Wait-KeysAt 'Esc: the app has the keyboard again' $esc $Window
}

function Get-FocusName {
    try { return [string][Windows.Automation.AutomationElement]::FocusedElement.Current.Name } catch { return '' }
}

# Tab again and again: it never leaves $Hwnd, and once it stands still it
# is at the last control, not on nothing. Returns what has the focus then.
function Step-ToEnd([string]$What, [IntPtr]$Hwnd) {
    $was = ''; $still = 0
    for ($i = 0; $i -lt 80 -and $still -lt 3; $i++) {
        Send-Keys ([byte[]](0x09))
        Start-Sleep -Milliseconds 120
        if ([KaleoCi.Native]::GetForegroundWindow() -ne $Hwnd) { throw "$What`: Tab took the keyboard to another window, after '$was'" }
        $name = Get-FocusName
        $still = if ($name -eq $was) { $still + 1 } else { 0 }
        $was = $name
    }
    if ($still -lt 3) { throw "$What`: Tab came to no end in $i presses, last on '$was'" }
    Write-Host "  $What | Tab ends at '$was'"
    return $was
}

# Tab at either end of the dock, the Island and its panel, where WebView2
# may have a way of its own: it stays, and the keys are still heard. Do Not
# Disturb, on as if the user had switched it, puts the Island on screen.
function Assert-Tab([IntPtr]$Window) {
    $winT = [byte[]](0x5B, 0x54); $f6 = [byte[]](0x75); $back = [byte[]](0x10, 0x75); $esc = [byte[]](0x1B); $enter = [byte[]](0x0D)
    $theDock = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock')
    $widgets = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock widgets')
    Wait-KeysAt 'Win+T: the dock has the keyboard' $winT $theDock
    $end = Step-ToEnd 'the dock' $theDock
    if ($end -ne 'Show desktop') { throw "Tab in the dock ends at '$end', not at Show desktop" }
    Wait-KeysAt 'Esc on Show desktop: the app has the keyboard' $esc $Window

    $quietWas = [KaleoCi.Quiet]::Get()
    try {
        $offset = Get-LogLength
        [KaleoCi.Quiet]::Set('Microsoft.QuietHoursProfile.PriorityOnly')
        Wait-Until -TimeoutMs 120000 -What 'the Island on screen with Do Not Disturb' -Condition { (Read-LogSince $offset) -match 'island: shown' } | Out-Null
        $island = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock Island')
        # Its own opening is over.
        Start-Sleep -Seconds 2
        Wait-KeysAt 'Win+T: the dock again' $winT $theDock
        $offset = Get-LogLength
        Wait-KeysAt 'F6: the Island' $f6 $island '^Do Not Disturb'
        if ((Read-LogSince $offset) -match 'island: panel opened') { throw 'the log says the panel opened when only the keyboard came' }
        $end = Step-ToEnd 'the Island' $island
        if ($end -notmatch '^Do Not Disturb') { throw "Tab on the Island went to '$end'" }
        Wait-KeysAt 'F6 after Tab: on to the first widget' $f6 $widgets '^Analog clock widget'
        Wait-KeysAt 'Shift+F6: the Island again' $back $island '^Do Not Disturb'

        $offset = Get-LogLength
        Send-Keys $enter
        Wait-Until -TimeoutMs 5000 -What 'Enter: the Island''s panel' -Condition { (Read-LogSince $offset) -match 'island: panel opened' } | Out-Null
        Start-Sleep -Seconds 1
        $end = Step-ToEnd "the Island's panel" $island
        if (-not $end) { throw "Tab in the Island's panel ends on nothing" }
        $offset = Get-LogLength
        Wait-KeysAt 'Esc: the panel closes and the app has the keyboard' $esc $Window
        Wait-Until -TimeoutMs 5000 -What 'the panel closed' -Condition { (Read-LogSince $offset) -match 'island: panel closed' } | Out-Null
    } finally {
        $offset = Get-LogLength
        [KaleoCi.Quiet]::Set($quietWas)
    }
    # The rest of this script measures without it.
    Wait-Until -TimeoutMs 30000 -What 'the Island gone again' -Condition { (Read-LogSince $offset) -match 'island: hidden' } | Out-Null
}

function Close-OverAll {
    if ($script:overAll -and -not $script:overAll.HasExited) {
        $script:overAll | Stop-Process -Force
        $script:overAll.WaitForExit(5000) | Out-Null
    }
    $script:overAll = $null
}

$null = Install-Dock $Installer
$dock = Find-InstalledDock
$settingsFile = Join-Path $script:DataDir 'settings.json'
if (-not (Test-Path $settingsFile)) { throw 'no settings.json: run this after a step that starts the dock' }
$settingsWere = Get-Content $settingsFile -Raw
$app = $null
$run = $null
$script:overAll = $null
$through = @()
$wrong = @()
try {
    $settings = $settingsWere | ConvertFrom-Json
    # The lowest place there is beside a medium dock (70 px at 100%): an
    # area read while the taskbar still has its room would move a widget
    # from there, for good.
    $lowest = [KaleoCi.Native]::GetSystemMetrics(1) - 70 - 164
    $layout = [pscustomobject]@{ items = @(
        [pscustomobject]@{ id = 1; kind = 'analogClock'; size = 'L'; x = 24; y = 24 }
        [pscustomobject]@{ id = 2; kind = 'memory'; size = 'M'; x = 384; y = 24 }
        [pscustomobject]@{ id = 3; kind = 'cpu'; size = 'M'; x = 384; y = 204 }
        [pscustomobject]@{ id = 4; kind = 'date'; size = 'S'; x = 24; y = $lowest }
    ) }
    $settings | Add-Member -NotePropertyName widgets -NotePropertyValue $layout -Force
    Set-Content -Path $settingsFile -Value ($settings | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM
    [void][KaleoCi.Native]::SetCursorPos(0, 0)
    $run = Start-Dock $dock
    Wait-Until -What 'the widgets window' -Condition {
        $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock widgets')
        $hwnd -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($hwnd)
    } | Out-Null

    # The widgets have the room beside the dock, no more: a window that
    # ends at the dock covers them all, and none lies under the dock.
    # Only once the dock has its band: for the first moment both can still
    # stand on the taskbar's room (48 px on Windows 11, 40 on Windows 10),
    # and "the dock hides itself" would take the band's coming for the
    # room it gives back.
    $areaAtStart = "0,0,$([KaleoCi.Native]::GetSystemMetrics(0)),$([KaleoCi.Native]::GetSystemMetrics(1) - 70)"
    Wait-Area 'the dock has its band' $areaAtStart
    Write-Host "  the dock has its band | work area and widgets $areaAtStart"
    Assert-Lowest 'after the start'

    # Open but not maximised: the desktop still shows.
    $offset = Get-LogLength
    $app = Start-Process notepad -PassThru
    Wait-Until -What 'the app window' -Condition { $app.Refresh(); $app.MainWindowHandle -ne [IntPtr]::Zero } | Out-Null
    $window = $app.MainWindowHandle
    # Past the 10 s after which every page goes to Low memory.
    Start-Sleep -Seconds 15
    $inView = Measure-Cycles $run.Process.Id 'in view, an app open beside them'
    if ((Read-LogSince $offset) -match 'widgets: page why=.* resting=true') { throw 'the page rests under a window that leaves the desktop in view' }

    Assert-F6 $window
    Assert-Tab $window

    [void](Wait-Page 'maximised' $true { [void][KaleoCi.Native]::ShowWindow($window, $SW_MAXIMIZE) })
    Start-Sleep -Seconds 3
    $covered = Measure-Cycles $run.Process.Id 'under a maximised window'

    $back = @()
    $back += Wait-Page 'restored' $false { [void][KaleoCi.Native]::ShowWindow($window, $SW_RESTORE) }
    [void](Wait-Page 'maximised again' $true { [void][KaleoCi.Native]::ShowWindow($window, $SW_MAXIMIZE) })
    $back += Wait-Page 'minimised' $false { [void][KaleoCi.Native]::ShowWindow($window, $SW_MINIMIZE) }
    [void](Wait-Page 'back from the taskbar, maximised' $true { [void][KaleoCi.Native]::ShowWindow($window, $SW_MAXIMIZE) })
    $back += Wait-Page 'closed' $false { $app | Stop-Process -Force }
    $again = Measure-Cycles $run.Process.Id 'in view again'

    # A plain window as large as the overlays below does count, so what
    # they show is about how they look.
    [void](Wait-Page 'an opaque window over all' $true { Open-OverAll 'opaque' })
    $back += Wait-Page 'the opaque window closed' $false { Close-OverAll }
    foreach ($look in 'clear', 'half', 'dimmed', 'perPixel', 'topmost', 'cloaked') {
        $offset = Get-LogLength
        Open-OverAll $look
        # Resting would come 0.5 s after the windows have settled.
        Start-Sleep -Seconds 3
        $through += Measure-Cycles $run.Process.Id "under a full-screen window: $look" 8
        if ((Read-LogSince $offset) -match 'widgets: page why=.* resting=true') { $wrong += $look }
        Close-OverAll
        Start-Sleep -Seconds 1
    }

    # A dock that hides itself keeps no band: the widgets get its room, and
    # sliding in and out changes nothing.
    $offset = Get-LogLength
    Set-DockHide 'always'
    Wait-AreaOther 'the dock hides itself' $areaAtStart
    Start-Sleep -Seconds 5
    $changes = Get-AreaChanges $offset 'the dock hides itself'
    if ($changes -gt 1) { throw "the work area kept changing under a dock that hides itself: $changes times" }
    $offset = Get-LogLength
    Set-DockHide 'never'
    Wait-Area 'the dock stays again' $areaAtStart
    Start-Sleep -Seconds 3
    $changes = Get-AreaChanges $offset 'the dock stays again'
    if ($changes -gt 1) { throw "the work area kept changing once the dock stays: $changes times" }
    Assert-Lowest 'after the dock hid itself and stayed again'

    # Explorer's new taskbar takes its room, then the dock hides it and
    # claims the band again. The widgets hear of none of the steps between.
    $offset = Get-LogLength
    Get-Process explorer | Stop-Process -Force
    Start-Sleep -Seconds 3
    if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe }
    Wait-Until -TimeoutMs 30000 -What 'the dock claiming its band from the new Explorer' -Condition { (Read-LogSince $offset) -match 'Explorer restarted; claiming the dock band again' } | Out-Null
    Start-Sleep -Seconds 5
    Wait-Area 'Explorer restarted' $areaAtStart
    $changes = Get-AreaChanges $offset 'Explorer restarted'
    if ($changes) { throw "the widgets were given another work area while Explorer restarted: $changes times" }
    Assert-Lowest 'after Explorer restarted'
} finally {
    Close-OverAll
    if ($app -and -not $app.HasExited) { $app | Stop-Process -Force -ErrorAction SilentlyContinue }
    if ($run) { Stop-Dock $dock $run.Process }
    Set-Content -Path $settingsFile -Value $settingsWere -Encoding utf8NoBOM -NoNewline
}

# The limit under the full-screen windows: half of "in view again", read
# just before them in the same conditions (decisions.md, test thresholds).
# Half of the first reading failed healthy runs: it runs high.
$againRate = $again.RendererMegaCycles / $again.Seconds
$floor = $againRate / 2

@"
### Widgets nobody can see (clock, Memory and CPU)

| When | Seconds | Renderer, million cycles a second | All Kaleo processes, million cycles a second |
|---|---|---|---|
$((@($inView, $covered, $again) + $through | ForEach-Object { "| $($_.When) | $($_.Seconds) | $([math]::Round($_.RendererMegaCycles / $_.Seconds, 1)) | $([math]::Round($_.AllMegaCycles / $_.Seconds, 1)) |" }) -join "`n")

Back in view after: $($back -join ', ') ms (restored, minimised, closed, opaque window closed).

Quiet limit under the full-screen windows: $([math]::Round($floor, 1))M cycles a second, half of "in view again" ($([math]::Round($againRate, 1))M), taken just before them. The first "in view" reading ($([math]::Round($inView.RendererMegaCycles / $inView.Seconds, 1))M) runs high, so it no longer sets the limit.

"@ | Tee-Object -Variable summary | Out-File -Append $env:GITHUB_STEP_SUMMARY
Write-Host $summary

if ($covered.RendererMegaCycles -ge $inView.RendererMegaCycles / 2) { throw "the page goes on under a maximised window: $($covered.RendererMegaCycles)M cycles, $($inView.RendererMegaCycles)M in view" }
if ($again.RendererMegaCycles -le $covered.RendererMegaCycles) { throw "the page did not go on once in view: $($again.RendererMegaCycles)M cycles, $($covered.RendererMegaCycles)M covered" }
$slow = @($back | Where-Object { $_ -gt 1000 })
if ($slow.Count) { throw "the widgets took over 1 s to come back: $($back -join ', ') ms" }
# Both are hard fails: the page never says it rested under these windows,
# and it never runs at or below the limit under them.
if ($wrong.Count) { throw "the widgets rest under a window they can be seen through, or that isn't there: $($wrong -join ', ')" }
$still = @($through | Where-Object { $_.RendererMegaCycles / $_.Seconds -le $floor })
if ($still.Count) { throw "the page went quiet in sight: $(($still | ForEach-Object { "$($_.When) at $([math]::Round($_.RendererMegaCycles / $_.Seconds, 1))M" }) -join ', '); limit $([math]::Round($floor, 1))M, half of in view again ($([math]::Round($againRate, 1))M)" }
