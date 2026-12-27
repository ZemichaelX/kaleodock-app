# Memory step by step, as the owner used the dock (KD-406): after each step
# every process is read, then the dock is left alone and read again. It
# answers three questions, for each process:
#   - which one holds the memory;
#   - whether it falls again once the dock is left alone;
#   - whether it grows with each round of the same steps.
#
# A round: the dock's menu, Start search with a word typed, an app's
# previews, and four Scene changes by their keys (Chill, Code, Game, and
# back to the desktop). The last part changes the Scenes by key alone, the
# pointer never on the dock: the web views go to their Low memory target
# 10 s after the pointer leaves the dock (src-tauri/src/memory.rs), so
# without a pointer nothing sends them there again. So each time the dock
# was left alone, the pointer then goes over it once and away: what falls
# only there was waiting for a pointer, and what stays is held for another
# reason.
#
# Red when Task Manager's Memory reaches the budget in any reading
# (docs/decisions.md, "Memory budget"), and when the web views don't go to
# Low by themselves after the Scene changes by key alone (LowWithin). That
# one is read from the dock's log, since a machine without a graphics card
# stays under the budget either way. NOT JUDGED, which is red too, when a
# step didn't happen: a reading after it would say nothing. What falls and
# what grows is printed, not judged. Nothing here trims.
#
# This machine has no graphics card, so its graphics process holds far less
# than on a real PC. scripts/memory.ps1 -Steps does the same steps there.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [int]$Rounds = 3,
    # Seconds the dock is left alone before its reading.
    [int]$AloneFor = 60,
    # Seconds after the pointer has left the dock: more than the 10 s after
    # which the web views go to Low.
    [int]$SweptFor = 20,
    # Seconds in which the web views have to go to Low after the last Scene
    # change by key: the 10 s of src-tauri/src/memory.rs and a few more.
    [int]$LowWithin = 15,
    [double]$BudgetMB = 150,
    [int]$Width = 1920,
    [int]$Height = 1080
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\Kaleo.ps1"
# Idle and memory are measured with the Island as everybody has it, on
# Automatic, not as the other checks hold it (Kaleo.ps1, KD-419).
Remove-Item Env:\KALEO_ISLAND -ErrorAction SilentlyContinue
. "$PSScriptRoot\Win32.ps1"
. "$PSScriptRoot\Memory.ps1"
. "$PSScriptRoot\Glass.ps1"
Use-Glass
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type -Path (Join-Path $PSScriptRoot 'Walls.cs')
Add-Type -Namespace KaleoCi -Name StepKeys -MemberDefinition @'
[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, System.UIntPtr extra);
'@

$SettingsFile = Join-Path $script:DataDir 'settings.json'
$samples = [System.Collections.Generic.List[object]]::new()
$missed = [System.Collections.Generic.List[string]]::new()
$wrong = [System.Collections.Generic.List[string]]::new()

function Read-SceneOn {
    try { (Get-Content $SettingsFile -Raw | ConvertFrom-Json).scenes.on } catch { '(not read)' }
}
function Read-Step([string]$When) {
    $samples.Add((Get-MemorySample $When $run.Process.Id $clock.Elapsed.TotalSeconds))
}
# A step, and the reading after it. One that didn't happen is written down,
# and the round goes on.
function Invoke-Step([string]$When, [scriptblock]$Do) {
    try { & $Do } catch {
        $missed.Add("${When}: $($_.Exception.Message)")
        Write-Host "::warning::$When didn't happen: $($_.Exception.Message)"
        return
    }
    Read-Step $When
}
function Find-Middle([string]$Pattern) {
    $any = New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::IsControlElementProperty, $true)
    $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock')
    $found = [Windows.Automation.AutomationElement]::FromHandle($hwnd).FindAll([Windows.Automation.TreeScope]::Descendants, $any) |
        Where-Object { $_.Current.Name -match $Pattern } | Select-Object -First 1
    if ($null -eq $found) { throw "no '$Pattern' in the dock" }
    $r = $found.Current.BoundingRectangle
    return [pscustomobject]@{ X = [int]($r.X + $r.Width / 2); Y = [int]($r.Y + $r.Height / 2) }
}
# The dock left alone and read, then the pointer on it once and away, and
# read again. Onto the empty glass, so no preview or label opens.
function Read-Alone([string]$After) {
    Start-Sleep -Seconds $AloneFor
    Read-Step "$After, left alone $AloneFor s"
    Move-Pointer $points.Empty.X $points.Empty.Y
    Start-Sleep -Seconds 1
    Move-Pointer 0 0
    Start-Sleep -Seconds $SweptFor
    Read-Step "$After, $SweptFor s after the pointer was on the dock"
}
function Test-Shown([string]$Title) {
    $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, $Title)
    return $hwnd -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($hwnd)
}
function Send-Scene([int]$Number, $Scene) {
    $key = [byte](0x30 + $Number)
    [KaleoCi.StepKeys]::keybd_event(0x12, 0, 0, [UIntPtr]::Zero)
    [KaleoCi.StepKeys]::keybd_event($key, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 30
    [KaleoCi.StepKeys]::keybd_event($key, 0, 2, [UIntPtr]::Zero)
    [KaleoCi.StepKeys]::keybd_event(0x12, 0, 2, [UIntPtr]::Zero)
    Wait-Until -TimeoutMs 10000 -What "Alt+$Number" -Condition { (Read-SceneOn) -eq $Scene } | Out-Null
    Start-Sleep -Seconds 3
    $file = [KaleoCi.Walls]::File()
    Write-Host "  Alt+${Number}: Scene $(if ($Scene) { $Scene } else { 'off' }), wallpaper $(if ($file) { Split-Path $file -Leaf } else { 'none' })"
}
# Scenes that leave Do Not Disturb alone: its answers can take minutes here.
function Use-Scenes {
    Send-Scene 4 'chill'
    Send-Scene 6 'code'
    Send-Scene 2 'game'
    Send-Scene 0 $null
}
function Use-Round([string]$Round) {
    Invoke-Step "$Round, menu open" {
        Send-Click $points.Empty.X $points.Empty.Y $true
        Wait-Until -TimeoutMs 5000 -What 'the menu' -Condition { Test-MenuShown } | Out-Null
        Start-Sleep -Seconds 1
    }
    [Windows.Forms.SendKeys]::SendWait('{ESC}')
    Start-Sleep -Seconds 1
    Invoke-Step "$Round, search open" {
        Move-Pointer $points.Search.X $points.Search.Y
        Start-Sleep -Milliseconds 200
        Send-Click $points.Search.X $points.Search.Y
        Wait-Until -TimeoutMs 5000 -What 'search' -Condition { Test-Shown 'Kaleo Dock search' } | Out-Null
        Start-Sleep -Milliseconds 500
        [Windows.Forms.SendKeys]::SendWait('note')
        Start-Sleep -Seconds 2
    }
    if (Test-Shown 'Kaleo Dock search') {
        Send-Click $points.Search.X $points.Search.Y
        Start-Sleep -Seconds 1
    }
    Invoke-Step "$Round, previews open" {
        Move-Pointer 0 0
        Start-Sleep -Milliseconds 500
        Move-Pointer $points.Notepad.X $points.Notepad.Y
        Wait-Until -TimeoutMs 5000 -What 'the previews' -Condition { Test-Shown 'Kaleo Dock previews' } | Out-Null
        Start-Sleep -Seconds 1
    }
    Move-Pointer 0 0
    Start-Sleep -Seconds 1
    Invoke-Step "$Round, after four Scene changes" { Use-Scenes }
    Read-Alone $Round
}

$null = Install-Dock $Installer
$dock = Find-InstalledDock
$screenWas = Get-DisplayResolution
$opened = @()
$run = $null
try {
    try { [void](Set-DisplayResolution $Width $Height) } catch { Write-Host "the screen stays as it is: $($_.Exception.Message)" }
    $screen = Get-DisplayResolution
    $opened = @(1..2 | ForEach-Object { Start-Process notepad -PassThru })
    Start-Sleep -Seconds 2
    Move-Pointer 0 0
    $since = Get-LogLength
    $run = Start-GlassDock $dock
    $clock = [Diagnostics.Stopwatch]::StartNew()
    Wait-Until -TimeoutMs 15000 -What 'the Scene keys' -Condition { (Read-LogSince $since) -match 'scenes: Alt\+1' } | Out-Null
    $points = [pscustomobject]@{
        Search = Find-Middle '^Search$'
        Notepad = Find-Middle '^Notepad, \d+ windows'
        Empty = Get-DockEmptyPoint
    }
    Start-Sleep -Seconds ([int][math]::Max(1, 45 - $clock.Elapsed.TotalSeconds))
    Read-Step 'After the start'
    foreach ($round in 1..$Rounds) { Use-Round "Round $round" }
    # The same Scene changes, and no pointer on the dock before or after.
    $byKey = 'By key alone, after four Scene changes'
    try {
        Use-Scenes
        # The last change is about 3 s old, so its 10 s aren't over: a line
        # from here on is this use's own, and no pointer was near the dock.
        $sinceKeys = Get-LogLength
        $keysDone = [Diagnostics.Stopwatch]::StartNew()
        Read-Step $byKey
        # At least one look, also when the reading above took long.
        do {
            Start-Sleep -Milliseconds 500
            $low = (Read-LogSince $sinceKeys) -match 'web views: to Low memory'
        } while (-not $low -and $keysDone.Elapsed.TotalSeconds -lt $LowWithin)
        if ($low) { Write-Host "PASS ${byKey}: the web views went to Low by themselves, $([math]::Round($keysDone.Elapsed.TotalSeconds, 1)) s later" }
        else {
            $wrong.Add("${byKey}: the web views didn't go to Low within $LowWithin s with no pointer on the dock (KD-406)")
            Write-Host "FAIL $($wrong[-1])"
        }
    } catch {
        $missed.Add("${byKey}: $($_.Exception.Message)")
        Write-Host "::warning::$byKey didn't happen: $($_.Exception.Message)"
    }
    Read-Alone 'By key alone'
} finally {
    Move-Pointer 0 0
    if ($null -ne $run -and -not $run.Process.HasExited) { Stop-Dock $dock $run.Process }
    $opened | Stop-Process -Force -ErrorAction SilentlyContinue
    try { [void](Set-DisplayResolution $screenWas.Width $screenWas.Height) } catch { Write-Host "the screen could not be put back: $($_.Exception.Message)" }
}

function Format-Roles($Sample, [string]$Field) {
    return ($Sample.Breakdown | Group-Object Role |
            ForEach-Object { "$($_.Name -replace '^webview2 ', '') $([math]::Round(($_.Group | Measure-Object $Field -Sum).Sum, 1))" }) -join ', '
}
$rows = $samples | ForEach-Object {
    "| $($_.When) | $($_.PrivateWsMB) | $($_.CommitMB) | $(Format-Roles $_ 'PrivateWsMB') | $(Format-Roles $_ 'CommitMB') |"
}
$alone = @($samples | Where-Object { $_.When -match '^Round \d+, left alone' })
$grew = if ($alone.Count -gt 1) {
    $steps = 1..($alone.Count - 1) | ForEach-Object {
        "round $_ to $($_ + 1): $([math]::Round($alone[$_].PrivateWsMB - $alone[$_ - 1].PrivateWsMB, 1)) MB of Memory, $([math]::Round($alone[$_].CommitMB - $alone[$_ - 1].CommitMB, 1)) MB of commit"
    }
    $steps -join '; '
} else { 'not known, fewer than two rounds were read' }
$keyAlone = @($samples | Where-Object { $_.When -match '^By key alone, left alone' }) | Select-Object -First 1
$keySwept = @($samples | Where-Object { $_.When -match '^By key alone, \d+ s after' }) | Select-Object -First 1
$waited = if ($keyAlone -and $keySwept) {
    "$($keyAlone.PrivateWsMB) MB left alone, $($keySwept.PrivateWsMB) MB after the pointer was on the dock: $([math]::Round($keyAlone.PrivateWsMB - $keySwept.PrivateWsMB, 1)) MB waited for a pointer"
} else { 'not known, it was not read' }
@"
### Memory step by step (KD-406)

Screen $($screen.Width) x $($screen.Height). Memory is Task Manager's Memory (budget $BudgetMB MB). Commit is what the processes have reserved, in RAM or not. No graphics card here.

| Reading | Memory MB | Commit MB | Memory by process | Commit by process |
|---|---|---|---|---|
$($rows -join "`n")

Left alone, from one round to the next: $grew.

Scene changes by key alone: $waited.

"@ | Tee-Object -Variable summary | Out-File -Append $env:GITHUB_STEP_SUMMARY
Write-Host $summary

$over = @($samples | Where-Object { $_.PrivateWsMB -ge $BudgetMB } | ForEach-Object { "$($_.When): $($_.PrivateWsMB) MB, the budget is $BudgetMB" })
if ($missed.Count) { Write-Host "NOT JUDGED: $($missed.Count) step(s) didn't happen: $($missed -join '; ')" }
$wrong.AddRange([string[]]$over)
if ($wrong.Count) { throw ($wrong -join '; ') }
if ($missed.Count) { throw "NOT JUDGED: $($missed -join '; ')" }
Write-Host "Every one of $($samples.Count) readings is under $BudgetMB MB, and the web views go to Low after Scene changes by key alone."
