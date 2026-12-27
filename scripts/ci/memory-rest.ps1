# Does memory rise again while nobody touches the PC, in which process, and
# does it stop (KD-406)? Going to WebView2's Low memory target empties the
# web views once, 10 s after the last use; what their pages do by themselves
# afterwards brings some of it back, and nothing sends them there again.
#
# Three times, each from a fresh start, the dock is used for a moment and
# then left alone for $Minutes minutes:
#   1. no widgets out;
#   2. 21 widgets out, four of them in the dock too (widgets21.ps1);
#   3. the same, and a Focus timer started, left running in the Island for a
#      minute, and paused, as on the owner's PC.
# It is read by scripts/memory.ps1 -Rest in Windows PowerShell 5.1, the very
# file the owner runs, so this proves that one as well.
#
# Red: a reading at the budget or over it (docs/decisions.md). NOT JUDGED,
# red too: a case whose readings aren't all there, that somebody touched,
# whose widgets weren't all drawn, or whose timer didn't run. Whether it
# still rises at the end is the question, so it is printed in the first
# lines and has no limit until it has been seen once.
#
# With -LikeOwner two cases instead, as the owner's PC had it (KD-603): two
# widgets out and a Focus timer that goes on running, over an empty desk and
# over the names of a hundred files, for two builds side by side. What Kaleo
# lays over names behind a widget's words is the second one's share. It says after the last reading, too, what the pointer on the dock and
# away again gives back: that much was only not trimmed, not held.
#
# The surfaces are glass, as on the owner's PC: without a graphics card Kaleo
# makes them solid, and then nothing it lays behind words is there to be read.
# KALEO_BLUR=off keeps the glass and leaves Windows' blur alone out.
#
# About 35 minutes a case. No graphics card here.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$OutDir,
    [int]$Minutes = 30,
    [double]$BudgetMB = 150,
    [int]$Width = 1920,
    [int]$Height = 1080,
    [switch]$LikeOwner
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\Kaleo.ps1"
# Memory is measured with the Island as everybody has it, on Automatic, not
# as the other checks hold it (Kaleo.ps1, KD-419).
Remove-Item Env:\KALEO_ISLAND -ErrorAction SilentlyContinue
. "$PSScriptRoot\Win32.ps1"
. "$PSScriptRoot\widgets21.ps1"
. "$PSScriptRoot\Memory.ps1"

$settingsFile = Join-Path $script:DataDir 'settings.json'
$ownersFile = Join-Path (Split-Path $PSScriptRoot) 'memory.ps1'
$cases = @(
    [pscustomobject]@{ Name = 'no widgets'; Widgets = $false; Timer = $false }
    [pscustomobject]@{ Name = '21 widgets'; Widgets = $true; Timer = $false }
    [pscustomobject]@{ Name = '21 widgets, a Focus timer paused'; Widgets = $true; Timer = $true }
)
if ($LikeOwner) {
    $cases = @(
        [pscustomobject]@{ Name = 'two widgets, a Focus timer running'; Widgets = $true; Timer = $true; Names = $false }
        [pscustomobject]@{ Name = 'the same over names of icons'; Widgets = $true; Timer = $true; Names = $true }
    )
}
# How many widgets are to be loaded, and drawn.
$count = if ($LikeOwner) { 2 } else { 21 }
function Get-CaseWidgets {
    $all = Get-Widgets21
    if (-not $LikeOwner) { return $all }
    # The Focus timer and the date, both M; the Focus tile in the dock starts it.
    [pscustomobject]@{ items = @($all.items | Where-Object { $_.id -in 2, 19 }); dock = @(19) }
}
$wrong = [System.Collections.Generic.List[string]]::new()
$notJudged = [System.Collections.Generic.List[string]]::new()
$answers = [System.Collections.Generic.List[string]]::new()
$tables = [System.Collections.Generic.List[string]]::new()

# The pointer along the dock, then a menu opened and closed.
function Use-Dock {
    $win = Get-DockWindowRect
    $y = $win.Bottom - [int](($win.Bottom - $win.Top) / 4)
    for ($x = $win.Left + 40; $x -lt $win.Right - 20; $x += 48) {
        Move-Pointer $x $y
        Start-Sleep -Milliseconds 700
    }
    $empty = Get-DockEmptyPoint
    Send-Click $empty.X $empty.Y $true
    Wait-Until -TimeoutMs 5000 -What 'the menu' -Condition { Test-MenuShown } | Out-Null
    Send-Click $empty.X $empty.Y $true
    Start-Sleep -Seconds 1
}

function Get-FocusTile([string]$Says) {
    $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock')
    [Windows.Automation.AutomationElement]::FromHandle($hwnd).FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition) |
        Where-Object { $_.Current.Name -match "^Focus \d+:\d\d left\. $Says$" } | Select-Object -First 1
}
function Push-FocusTile([string]$Says, [string]$Then) {
    $script:tile = $null
    Wait-Until -TimeoutMs 8000 -What "the Focus tile to say $Says" -Condition { $script:tile = Get-FocusTile $Says; $null -ne $script:tile } | Out-Null
    $r = $script:tile.Current.BoundingRectangle
    $x = [int]($r.X + $r.Width / 2); $y = [int]($r.Y + $r.Height / 2)
    Move-Pointer $x $y
    Start-Sleep -Milliseconds 200
    Send-Click $x $y
    Wait-Until -TimeoutMs 8000 -What "the Focus tile to say $Then" -Condition { $null -ne (Get-FocusTile $Then) } | Out-Null
}
# A Focus timer as the owner had it: started, in the Island, paused.
function Use-FocusTimer {
    Push-FocusTile 'Start' 'Pause'
    Move-Pointer 0 0
    Wait-Until -TimeoutMs 8000 -What 'the timer in the Island' -Condition {
        $island = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock Island')
        $island -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($island)
    } | Out-Null
    if ($LikeOwner) { return }
    Start-Sleep -Seconds 60
    Push-FocusTile 'Pause' 'Start'
}

Add-Type -Namespace KaleoCi -Name DeskTold -MemberDefinition '[DllImport("shell32.dll")] public static extern void SHChangeNotify(int what, uint flags, IntPtr one, IntPtr two);'
$deskFiles = Join-Path ([Environment]::GetFolderPath('Desktop')) 'Kaleo rest *.txt'
# A hundred files on the desk, or none of them. The runner's own few icons
# stand in the first column, where neither widget is.
function Set-DeskFiles([bool]$There) {
    if ($There) { foreach ($n in 1..100) { Set-Content -Path ($deskFiles -replace '\*', "$n") -Value 'For the memory check.' } }
    else { Remove-Item $deskFiles -ErrorAction SilentlyContinue }
    [KaleoCi.DeskTold]::SHChangeNotify(0x08000000, 0, [IntPtr]::Zero, [IntPtr]::Zero)
}
# How many widgets have a name behind their words, as the dock last said;
# nothing from a build that doesn't look for names yet.
function Get-WidgetsOverNames([long]$Since) {
    $said = [regex]::Matches((Read-LogSince $Since), 'desktop icons: asked where they are.*\bwidgets=(\d+)') | Select-Object -Last 1
    if ($said) { [int]$said.Groups[1].Value }
}
# With the dock running, so Explorer tells it and it says what it found. A
# build that looks for names has the words in its program: it has to say them.
function Confirm-Names([long]$Since, [bool]$Names) {
    $looks = [Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes($dock)).Contains('desktop icons: asked where they are')
    $from = if ($Names) { Get-LogLength } else { $Since }
    if ($Names) { Set-DeskFiles $true }
    if (-not $looks) {
        Start-Sleep -Seconds 10
        Write-Host 'KALEO_REST_NAMES this build does not look for names'
        return
    }
    Wait-Until -TimeoutMs 30000 -What "$(if ($Names) { 'a name' } else { 'no name' }) behind a widget's words" -Condition {
        $over = Get-WidgetsOverNames $from
        $null -ne $over -and $Names -eq ($over -ge 1)
    } | Out-Null
    Write-Host "KALEO_REST_NAMES widgets with a name behind their words: $(Get-WidgetsOverNames $from)"
}

# Every process now, the largest first, as one line.
function Get-RestRow([int]$RootId) {
    $rows = @(Get-MemoryRows $RootId | Sort-Object PrivateWsMB -Descending)
    $sum = [math]::Round(($rows | Measure-Object PrivateWsMB -Sum).Sum, 1)
    if (-not $rows.Count -or $sum -le 0) { throw 'no process of the dock could be read' }
    "$sum MB, $(($rows | ForEach-Object { "$($_.Role) $($_.PrivateWsMB)" }) -join ', ')"
}

# The Focus timer of the case before goes on by the clock, also while no dock
# runs: it is taken away where the page keeps it, with the dock stopped.
function Clear-Timers {
    $kept = Join-Path $script:DataDir 'WebView2\EBWebView\Default\Local Storage'
    Wait-Until -TimeoutMs 15000 -What 'the page to let go of its saved timers' -Condition {
        Remove-Item $kept -Recurse -Force -ErrorAction SilentlyContinue
        -not (Test-Path $kept)
    } | Out-Null
}

# With -Look the case is only set up, up to its running timer, and nothing
# is read.
function Read-Case($Case, [switch]$Look) {
    if ($LikeOwner) { Clear-Timers }
    $settings = $settingsWere | ConvertFrom-Json
    $layout = if ($Case.Widgets) { Get-CaseWidgets } else { [pscustomobject]@{ items = @(); dock = @() } }
    $settings | Add-Member -NotePropertyName widgets -NotePropertyValue $layout -Force
    Set-Content -Path $settingsFile -Value ($settings | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM
    Move-Pointer 0 0
    $offset = Get-LogLength
    $run = Start-Dock $dock
    try {
        Start-Sleep -Seconds 45
        if ($Case.Widgets) {
            if ((Read-LogSince $offset) -notmatch "widgets: loaded.*\bwidgets=$count\b") { throw "the dock didn't load the $count widgets" }
            $waiting = Get-WaitingWidgets
            if ($waiting) { throw "$waiting of the $count widgets wait for room and aren't drawn" }
        }
        $surfaces = [regex]::Matches((Read-LogSince $offset), 'transparency effects.*(surfaces (?:glass|solid))') | Select-Object -Last 1
        $surfaces = if ($surfaces) { $surfaces.Groups[1].Value } else { 'the log does not say what the surfaces are' }
        Write-Host "KALEO_REST_SURFACES $($Case.Name) | $surfaces"
        if ($surfaces -ne 'surfaces glass') { throw "not glass: $surfaces" }
        # What the runner's own windows cover isn't drawn.
        (New-Object -ComObject Shell.Application).MinimizeAll()
        if ($LikeOwner) { Confirm-Names $offset $Case.Names }
        Use-Dock
        if ($Case.Timer) { Use-FocusTimer }
        Move-Pointer 0 0
        if ($Look) { Write-Host "KALEO_REST_LOOK $($Case.Name) | set up as it says"; return }
        $rested = Get-LogLength
        $out = & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $ownersFile -Rest -NoQuestions -RestFor $Minutes -Exe $dock 2>&1 | ForEach-Object { "$_" }
        $code = $LASTEXITCODE
        $out | ForEach-Object { Write-Host "  $($Case.Name) | $_" }
        if ($code) { throw "memory.ps1 -Rest ended with $code" }
        $first = [array]::FindIndex([string[]]$out, [Predicate[string]] { $args[0] -like 'KALEO-MEMORY-REST v1 |*' })
        $last = [array]::IndexOf([string[]]$out, 'KALEO-MEMORY-REST end')
        if ($first -lt 0 -or $last -lt $first) { throw 'memory.ps1 -Rest printed no whole result' }
        $text = $out[$first..$last]
        Set-Content -Path (Join-Path $OutDir "$($Case.Name -replace '[^\w]+', '-').txt") -Value $text -Encoding utf8
        $rows = @($text | Where-Object { $_ -match '^\d+ min \|' })
        $answers.Add("$($Case.Name): $(($out[$first] -split ' \| ')[2..3] -join '; ')")
        $tables.Add("#### $($Case.Name)`n`n``````text`n$($text -join "`n")`n``````")
        if ($LikeOwner) {
            # Focus runs 25 minutes: a timer that ended was not the case.
            if ($null -eq (Get-FocusTile 'Pause')) { throw 'the Focus timer no longer ran at the end' }
            $was = Get-RestRow $run.Process.Id
            $empty = Get-DockEmptyPoint
            Move-Pointer $empty.X $empty.Y
            Start-Sleep -Seconds 2
            Move-Pointer 0 0
            Start-Sleep -Seconds 20
            Write-Host "KALEO_REST_TRIMMED $($Case.Name) | before: $was | 20 s after the pointer left the dock: $(Get-RestRow $run.Process.Id)"
        }
        # The app's own two lines, from builds that write them.
        Move-Pointer 0 0
        $empty = Get-DockEmptyPoint
        Move-Pointer $empty.X $empty.Y
        Start-Sleep -Seconds 3
        Move-Pointer 0 0
        $own = @((Read-LogSince $rested) -split "`n" | Where-Object { $_ -match 'memory: (\d+ s after Low|used again)' })
        if ($own.Count) { $own | ForEach-Object { Write-Host "KALEO_REST_LOG $($Case.Name) | $($_.Trim())" } }
        else { Write-Host "KALEO_REST_LOG $($Case.Name) | none: this build doesn't write them yet" }

        if ($rows.Count -ne $Minutes + 1) { throw "$($rows.Count) readings, not $($Minutes + 1)" }
        if ($touched = @($rows | Where-Object { $_ -match 'somebody touched the PC' }).Count) { throw "in $touched minutes somebody touched the PC" }
        if ($rows | Where-Object { $_ -match 'log: not read' }) { throw "the dock's log wasn't read" }
        foreach ($row in $rows) {
            if ($row -notmatch '^(\d+) min \| ([\d.]+) of [\d.]+ MB \| (\d+) processes') { throw "a line of the result reads differently: $row" }
            $minute = $Matches[1]
            $mb = [double]::Parse($Matches[2], [cultureinfo]::InvariantCulture)
            if ($mb -le 0) { throw "0 MB after $minute min" }
            if ($mb -ge $BudgetMB) { $wrong.Add("$($Case.Name): $mb MB after $minute min, the budget is $BudgetMB") }
        }
    } finally {
        Stop-Dock $dock $run.Process
        if ($LikeOwner) { Set-DeskFiles $false }
        Start-Sleep -Seconds 2
    }
}

[void](New-Item -ItemType Directory -Force $OutDir)
$null = Install-Dock $Installer
$dock = Find-InstalledDock
# The first start writes the settings the cases change.
$run = Start-Dock $dock
Start-Sleep -Seconds 10
Stop-Dock $dock $run.Process
Start-Sleep -Seconds 2
$settingsWere = Get-Content $settingsFile -Raw
$screenWas = Get-DisplayResolution
$zoneWas = "$(tzutil /g)".Trim()
$personalize = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
$transparencyWas = (Get-ItemProperty -Path $personalize -Name EnableTransparency -ErrorAction SilentlyContinue).EnableTransparency
$env:KALEO_BLUR = 'off'
try {
    Set-ItemProperty -Path $personalize -Name EnableTransparency -Value 1 -Type DWord
    [void](Set-DisplayResolution $Width $Height)
    $screen = Get-DisplayResolution
    # As in measure.ps1: the runner's own zone names no city for Weather.
    tzutil /s 'Eastern Standard Time'
    if ($LASTEXITCODE) { throw 'tzutil could not set Eastern Standard Time' }
    # Both cases set up once, about a minute each, before the long reading: a
    # build or a machine that doesn't show what is to be read ends here.
    if ($LikeOwner) {
        foreach ($case in $cases) {
            Write-Host "== looked at first: $($case.Name)"
            Read-Case $case -Look
        }
    }
    foreach ($case in $cases) {
        Write-Host "== $($case.Name), screen $($screen.Width) x $($screen.Height)"
        try { Read-Case $case } catch {
            $notJudged.Add("$($case.Name): $($_.Exception.Message)")
            Write-Host "NOT JUDGED $($notJudged[-1])"
        }
    }
} finally {
    Remove-Item Env:\KALEO_BLUR -ErrorAction SilentlyContinue
    if ($null -eq $transparencyWas) { Remove-ItemProperty -Path $personalize -Name EnableTransparency -ErrorAction SilentlyContinue }
    else { Set-ItemProperty -Path $personalize -Name EnableTransparency -Value ([int]$transparencyWas) -Type DWord }
    tzutil /s $zoneWas
    Set-Content -Path $settingsFile -Value $settingsWere -Encoding utf8NoBOM -NoNewline
    [void](Set-DisplayResolution $screenWas.Width $screenWas.Height)
}

@"
### Memory at rest, $Minutes minutes (KD-406)

Screen $($screen.Width) x $($screen.Height), no graphics card. Memory is Task Manager's Memory (budget $BudgetMB MB).

$(($answers | ForEach-Object { "- $_" }) -join "`n")

$($tables -join "`n`n")
"@ | Out-File -Append $env:GITHUB_STEP_SUMMARY
$answers | ForEach-Object { Write-Host "KALEO_REST $_" }
if ($wrong.Count) { Write-Host "FAIL $($wrong.Count): $($wrong -join '; ')" }
Write-Host "NOT JUDGED $($notJudged.Count)$(if ($notJudged.Count) { ": $($notJudged -join '; ')" })"
if ($wrong.Count) { throw "Memory at rest: $($wrong -join '; ')" }
if ($notJudged.Count) { throw "NOT JUDGED, $($notJudged.Count): $($notJudged -join '; ')" }
