# KD-494: the dock is ended with the Edit panel open, started again, and
# "Edit dock" is pressed in the first menu of the new process. In run
# 51997978748 that press was lost: the menu closed without a choice. This
# plays it $Runs times and says each time where UI Automation put the row,
# where the pointer was, what was under it, which row the page had there
# and which window took the keyboard.
#
# Every other run presses as edit-dock.ps1 did, 300 ms after the pointer is
# put where UI Automation gave the row first; the others wait until the
# page itself has "Edit dock" under the pointer. What is asked of Windows
# before the press fits in those 300 ms, so nothing is waited away.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$OutDir,
    [int]$Runs = 10
)
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
Add-Type -AssemblyName System.Drawing
Add-Type -Path (Join-Path $PSScriptRoot 'Frames.cs'), (Join-Path $PSScriptRoot 'Film.cs')
Add-Type -Path (Join-Path $PSScriptRoot 'KeyWatch.cs')
Add-Type -Namespace KaleoCi -Name EditKeys -MemberDefinition @'
[DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, System.UIntPtr extra);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfoW(uint action, uint param, string value, uint flags);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern System.IntPtr SendMessageTimeoutW(System.IntPtr hwnd, uint msg, System.UIntPtr wparam, string lparam, uint flags, uint timeout, out System.UIntPtr result);
'@

# The names edit-dock.ps1's functions go by.
$Title = 'Kaleo Dock Edit dock'
$DockTitle = 'Kaleo Dock'
$LeftDown = 0x0002; $LeftUp = 0x0004
$Esc = [byte[]]@(0x1B)
$Uia = [Windows.Automation.AutomationElement]
$Tree = [Windows.Automation.TreeScope]
$Kinds = [Windows.Automation.ControlType]
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$settingsFile = Join-Path $script:DataDir 'settings.json'
$widgetsFile = Join-Path $script:DataDir 'widgets.json'
$keepers = [ordered]@{ quickNote = 'Quick note'; todos = 'To-dos'; timer = 'Timer'; alarm = 'Alarm' }
$script:failures = [Collections.Generic.List[string]]::new()
$script:notJudged = [Collections.Generic.List[string]]::new()

# Its own functions, word for word, so that this is the same test and not
# one like it.
$wanted = 'Assert', 'Write-NotJudged', 'Send-Button', 'Send-Keys', 'Get-Window', 'Test-PanelOpen', 'Get-Parts', 'Get-Centre', 'Wait-Part',
    'Get-TileNames', 'Get-Tile', 'Show-Shelf', 'Click-At', 'Click-Panel', 'Read-Settings', 'Get-Pinned', 'Get-Docked', 'Get-Saved', 'Set-Look',
    'Get-TakenOut', 'Wait-Docked', 'Add-Keepers', 'Remove-Keepers', 'Get-Ids', 'Write-Shots'
$tokens = $null; $errors = $null
$source = [Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot 'edit-dock.ps1'), [ref]$tokens, [ref]$errors)
$found = @($source.FindAll({ param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -in $wanted }, $true))
$missing = @($wanted | Where-Object { $_ -notin $found.Name })
if ($missing) { throw "edit-dock.ps1 has no $($missing -join ', ')" }
. ([scriptblock]::Create(($found | ForEach-Object { $_.Extent.Text }) -join "`n"))

function Format-Rect($R) { "$([int]$R.Left),$([int]$R.Top)-$([int]$R.Right),$([int]$R.Bottom)" }
function Get-EditRow { Get-MenuRows | Where-Object { $_.Current.Name -eq 'Edit dock' } | Select-Object -First 1 }
function Get-PageRow { Get-MenuRows | Where-Object { $_.Current.HasKeyboardFocus } | Select-Object -First 1 | ForEach-Object { $_.Current.Name } }
function Save-Bitmap($Bitmap, [string]$Name) {
    $Bitmap.Save((Join-Path $OutDir "$Name.png"), [Drawing.Imaging.ImageFormat]::Png)
    $Bitmap.Dispose()
}
function Get-Screen {
    $screen = Get-MonitorRect (Get-Window $DockTitle)
    return Get-ScreenBitmap $screen.Left $screen.Top ($screen.Right - $screen.Left) ($screen.Bottom - $screen.Top)
}

# Only to get the panel open for what comes before the end of the dock:
# this press is not judged.
function Open-ToPrepare {
    foreach ($try in 1..3) {
        $at = Get-DockEmptyPoint
        [void](Open-ContextMenu $at.X $at.Y)
        $r = Wait-MenuRow 'Edit dock'
        $x = [int]($r.X + $r.Width / 2); $y = [int]($r.Y + $r.Height / 2)
        Move-Pointer $x $y
        Start-Sleep -Milliseconds 500
        Send-Click $x $y
        try {
            Wait-Until -TimeoutMs 5000 -What 'the panel, to prepare' -Condition { Test-PanelOpen } | Out-Null
            Wait-Until -TimeoutMs 8000 -What 'the tiles' -Condition { @(Get-TileNames).Count -gt 0 } | Out-Null
            return
        } catch { Write-Host "  note: try $try to open the panel beforehand: $_"; Send-Keys $Esc; Start-Sleep -Seconds 1 }
    }
    throw 'the panel could not be opened beforehand'
}

# One press on Edit dock in a menu opened for it. Says all it saw; returns
# whether the panel came and what the press says about the app.
function Invoke-Press([string]$Name, [bool]$WaitsForPage) {
    $at = Get-DockEmptyPoint
    $popup = @('Kaleo Dock menu', 'Kaleo Dock popup', $Title) | ForEach-Object { Get-Window $_ } | Where-Object { $_ -ne [IntPtr]::Zero } | Select-Object -First 1
    if ($null -eq $popup) { $popup = [IntPtr]::Zero }
    $before = Get-WindowRect $popup
    $log = Get-LogLength
    $watch = [KaleoCi.KeyWatch]::new($popup)
    $picture = $null
    try {
        $watch.Mark("right-click at $($at.X),$($at.Y)")
        $rows = @(Open-ContextMenu $at.X $at.Y)
        # As Open-Edit does it, in its order.
        $first = @($rows | Where-Object { $_ -ne 'Restart to update' -and $_ -notmatch '^Restart to update' })[0]
        Assert ($first -eq 'Edit dock') "${Name}: the menu's first row is Edit dock ($($rows -join ' | '))"
        $row = $script:menuRows | Where-Object { $_.Current.Name -eq 'Edit dock' } | Select-Object -First 1
        $box = $row.Current.BoundingRectangle
        $on = [pscustomobject]@{ X = [int]($box.X + $box.Width / 2); Y = [int]($box.Y + $box.Height / 2) }
        $boxAt = $script:menuShown.ElapsedMilliseconds
        $menuThen = Get-WindowRect $script:menuWindow
        if ($WaitsForPage) {
            $rest = Wait-MenuRow 'Edit dock'
            $on = [pscustomobject]@{ X = [int]($rest.X + $rest.Width / 2); Y = [int]($rest.Y + $rest.Height / 2) }
        }
        Move-Pointer $on.X $on.Y
        $clock = [Diagnostics.Stopwatch]::StartNew()
        if ($WaitsForPage) {
            while ((Get-PageRow) -ne 'Edit dock' -and $clock.ElapsedMilliseconds -lt 1500) { Start-Sleep -Milliseconds 30 }
            $clock.Restart()
        }
        Start-Sleep -Milliseconds 100
        $now = Get-EditRow
        $boxNow = if ($now) { $now.Current.BoundingRectangle }
        $boxNowAt = $script:menuShown.ElapsedMilliseconds
        $pageRow = Get-PageRow
        $picture = Get-Screen
        $asked = $clock.ElapsedMilliseconds
        while ($clock.ElapsedMilliseconds -lt 300) { [Threading.Thread]::Sleep(1) }
        $menuNow = Get-WindowRect $script:menuWindow
        $pointer = [KaleoCi.KeyWatch]::Pointer()
        $under = [KaleoCi.KeyWatch]::Under()
        $watch.Mark("press, $($clock.ElapsedMilliseconds) ms after the pointer was there")
        $pressed = [Diagnostics.Stopwatch]::StartNew()
        $pressAt = Get-LogLength
        Send-Button $LeftDown
        Send-Button $LeftUp
        # One look can say "there" for a moment while the window is being got
        # ready (run 52010264370, KD-494). So it counts once it stays there
        # for 50 ms, about three frames; every time it came and went before
        # is written down with its place, as the first look is.
        $came = $false
        $took = 0
        $since = -1
        $looks = [Collections.Generic.List[string]]::new()
        while (-not $came -and $pressed.ElapsedMilliseconds -lt 5000) {
            $place = [KaleoCi.Film]::Of($Title)
            $ms = $pressed.ElapsedMilliseconds
            if ($place.Seen -and $since -lt 0) { $since = $ms; $looks.Add("there at $ms ms, $place") }
            elseif (-not $place.Seen -and $since -ge 0) { $looks.Add("gone at $ms ms"); $since = -1 }
            if ($since -ge 0 -and $ms - $since -ge 50) { $came = $true; $took = $since }
            [Threading.Thread]::Sleep(1)
        }
        if (-not $came) { Save-Bitmap (Get-Screen) "$Name-5-s-after" }
        Start-Sleep -Milliseconds 300
    } finally { $seen = $watch.Stop() }
    if ($picture) { Save-Bitmap $picture "$Name-before-the-press" }

    $inMenu = [KaleoCi.KeyWatch]::Root($under) -eq $script:menuWindow
    $onRow = $null -ne $boxNow -and -not $boxNow.IsEmpty -and $pointer.X -ge $boxNow.Left -and $pointer.X -lt $boxNow.Right -and $pointer.Y -ge $boxNow.Top -and $pointer.Y -lt $boxNow.Bottom
    $said = Read-LogSince $log
    $after = Read-LogSince $pressAt
    $choice = [regex]::Match($after, 'menus: closed choice=(\d+)')
    $firstMenu = $said -match 'menus: opened seq=1 '
    Write-Host "  first menu of its process: $firstMenu"
    Write-Host "  row by UI Automation: $(Format-Rect $box), $boxAt ms after the menu was there; at the press $(if ($null -ne $boxNow) { Format-Rect $boxNow } else { 'none' }) ($boxNowAt ms)"
    Write-Host "  menu window: $(Format-Rect $before) before it was opened, $(Format-Rect $menuThen) once there, $(Format-Rect $menuNow) at the press"
    Write-Host "  pointer: $($pointer.X),$($pointer.Y); under it $([KaleoCi.KeyWatch]::Name($under)); in the menu: $inMenu; inside the row: $onRow"
    Write-Host "  the page has under the pointer: $(if ($pageRow) { "'$pageRow'" } else { 'no row' }) (asked within $asked ms)"
    Write-Host "  the panel, look by look: $(if ($looks.Count) { $looks -join '; ' } else { 'never there' })"
    if ($looks.Count -gt 1) { Write-Host '  FINDING the panel was there, gone and there again: see "clip" below' }
    foreach ($line in $seen) { Write-Host "    seen | $line" }
    foreach ($line in @($said -split "`r?`n" | Where-Object { $_ -match 'menus: |panels: |popups|dock pointer|edit dock|keyboard' })) { Write-Host "    log  | $("$line".Trim())" }
    $verdict = if ($came) { 'came' }
        elseif ($choice.Success -and [int]$choice.Groups[1].Value -ne 20) { "CHECK: the press chose row $($choice.Groups[1].Value)" }
        elseif ($choice.Success) { "APP: 'Edit dock' was chosen and no panel came" }
        elseif ($inMenu -and $pageRow -eq 'Edit dock') { "APP: the pointer was on the row and the choice got lost" }
        elseif ($inMenu -and $onRow) { "OPEN: inside the row by UI Automation at the press, but the page had $(if ($pageRow) { "'$pageRow'" } else { 'no row' }) there" }
        else { 'CHECK: the pointer was not on the row' }
    Write-Host "  PRESS ${Name}: $verdict$(if ($came) { " after $took ms" })"
    return [pscustomobject]@{ Name = $Name; Came = $came; Verdict = $verdict; Moved = ($null -ne $boxNow -and $box -ne $boxNow) }
}

try { $dock = Find-InstalledDock } catch { $dock = $null }
if (-not $dock) {
    $null = Install-Dock $Installer
    $dock = Find-InstalledDock
}
Invoke-WarmUpIfSkipped $dock
[void](Set-DisplayResolution 1920 1200)
Set-DisplayScale 125
Set-Look 'dark'
Set-AnimationEffects $true
$env:KALEO_LOG = 'debug'
$run = $null
$results = [Collections.Generic.List[object]]::new()
$second = [Collections.Generic.List[object]]::new()
try {
    # What the filmed job had in the dock by then, and in the widgets.
    $run = Start-Dock $dock
    Wait-Until -TimeoutMs 20000 -What 'panels ready' -Condition { (Read-LogSince 0) -match 'panels ready' } | Out-Null
    Start-Sleep -Seconds 8
    Open-ToPrepare
    $outside = @(Get-TileNames | Where-Object { $_ -match ', not in the dock$' } | ForEach-Object { $_ -replace ', not in the dock$' })
    $known = 'Character Map', 'Paint', 'Calculator', 'Notepad', 'Task Manager', 'Event Viewer', 'Registry Editor', 'Services', 'Resource Monitor', 'Disk Cleanup', 'Command Prompt', 'Control Panel'
    foreach ($name in @($known | Where-Object { $_ -in $outside })[0..2]) { Click-At (Get-Tile $name 'not in the dock'); Start-Sleep -Milliseconds 300 }
    Show-Shelf 'Widgets'
    foreach ($name in 'CPU', 'Week number') { Click-At (Get-Tile $name 'not in the dock'); Start-Sleep -Milliseconds 300 }
    Add-Keepers
    Wait-Docked $true 'the four are in the dock'
    Click-Panel 'Done'
    Start-Sleep -Seconds 2
    $timerId, $alarmId = ((Get-Ids) -split ',')[2, 3]
    Stop-Dock $dock $run.Process
    $at = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
    $content = [ordered]@{
        'kd.notes.0' = ConvertTo-Json @(@{ id = 1; text = 'Call Sam'; items = @(); edited = $at }) -Compress -Depth 5
        'kd.todos.0' = ConvertTo-Json @(@{ id = 1; text = 'Water the plants'; due = $null; doneAt = $null }) -Compress -Depth 5
        "kd.timer.$timerId" = ConvertTo-Json @(@{ id = 1; name = 'Pasta'; length = 7200000; since = $at; left = 7200000 }) -Compress -Depth 5
        "kd.alarms.$alarmId" = ConvertTo-Json @{ list = @(@{ id = 1; at = 420; days = @(0, 1, 2, 3, 4, 5, 6); name = 'Up early'; on = $true; once = $null }); stopped = 0; snoozed = $null } -Compress -Depth 5
    }
    $file = if (Test-Path $widgetsFile) { Get-Content $widgetsFile -Raw | ConvertFrom-Json -AsHashtable } else { @{} }
    foreach ($one in $content.GetEnumerator()) { $file[$one.Key] = @{ at = $at; value = $one.Value } }
    Set-Content -Path $widgetsFile -Value ($file | ConvertTo-Json -Depth 6 -Compress) -Encoding utf8NoBOM
    Write-Host "the dock: $(Get-Saved)"
    $run = Start-Dock $dock
    Start-Sleep -Seconds 8

    foreach ($n in 1..$Runs) {
        $waits = $n % 2 -eq 0
        $name = '{0:d2}-{1}' -f $n, $(if ($waits) { 'waits-for-the-page' } else { 'as-the-filmed-job' })
        Write-Host "== $name"
        try {
            # The four in and out, and the dock ended with the panel open.
            if (-not (Test-PanelOpen)) { Open-ToPrepare }
            if (@($keepers.Keys | Where-Object { $_ -in @(Get-Docked) }).Count -eq 0) { Add-Keepers; Wait-Docked $true 'the four are in the dock' }
            Remove-Keepers
            Wait-Docked $false 'out before the dock is ended'
            if (-not (Test-PanelOpen)) { throw 'the panel was not open when the dock was to be ended' }
            Stop-Process -Id $run.Process.Id -Force
            Start-Sleep -Seconds 3
            Stop-LeftDocks
            $run = Start-Dock $dock
            Start-Sleep -Seconds 8
            $result = Invoke-Press $name $waits
            $results.Add($result)
            if (-not $result.Came) {
                Send-Keys $Esc
                Start-Sleep -Seconds 1
                $second.Add((Invoke-Press "$name-second" $waits))
            }
        } catch {
            Write-NotJudged "${name}: $_"
            Write-Host $_.ScriptStackTrace
            Stop-LeftDocks
            $run = Start-Dock $dock
            Start-Sleep -Seconds 8
        }
    }
} finally {
    Remove-Item Env:\KALEO_LOG -ErrorAction SilentlyContinue
    Stop-LeftDocks
    Write-Shots
}

Write-Host '== What it says'
foreach ($one in $results) { Write-Host "  $($one.Name): $($one.Verdict)$(if ($one.Moved) { '; UI Automation had the row elsewhere at first' })" }
foreach ($one in $second) { Write-Host "  pressed once more, $($one.Name): $($one.Verdict)" }
Write-Host "EDIT DOCK AFTER THE DOCK WAS ENDED: $(@($results | Where-Object Came).Count) of $($results.Count) first presses brought the panel ($Runs wanted); app $(@($results | Where-Object Verdict -like 'APP*').Count), check $(@($results | Where-Object Verdict -like 'CHECK*').Count), open $(@($results | Where-Object Verdict -like 'OPEN*').Count); second presses that brought it: $(@($second | Where-Object Came).Count) of $($second.Count)"
foreach ($line in $script:failures) { Write-Host "FAILED: $line" }
if (@($results | Where-Object Came).Count -ne $Runs -or $script:failures.Count -or $script:notJudged.Count) {
    throw "not every first press brought the panel; $($script:failures.Count) other check(s) failed; $($script:notJudged.Count) NOT JUDGED: $($script:notJudged -join '; ')"
}
