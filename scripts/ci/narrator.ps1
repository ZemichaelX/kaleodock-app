# What a real screen reader costs in a day (KD-321). By hand only.
#
# Reading the dock through UI Automation makes WebView2's browser process
# commit more memory, which stays until the dock ends (memory-soak.ps1,
# probe-uia: about 48 KB for each read of the whole dock). How often a
# screen reader reads is not known. So this runs Windows' own, Narrator,
# and compares four stretches of one run:
#
#                     nobody touches the dock    Tab walks along the dock
#   without Narrator  10 minutes                 10 minutes
#   with Narrator     20 minutes                 20 minutes
#
# CPU and Memory are pinned to the dock and a load that comes and goes keeps
# their figures moving: does Narrator read what changes outside the focus?
# The first row is taken off the second, as a step along the dock costs
# something without a reader too.
#
# A day is 8 hours with the figures moving and $StepsADay steps along the
# dock. Over $LimitMB MB in it is a finding (the orchestrator, 25 Dec 2026)
# and the job is red. Judged is what the browser process has committed: the
# reads grow that one, and the other processes move by themselves. They
# stand in the table.
#
# NOT JUDGED, never green in disguise: Narrator doesn't run here, it did no
# work while the focus moved, the figures stood still, the keys didn't reach
# the dock, or the number is too close to the limit to say. The job is red then,
# and the last line counts them.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [int]$ControlMinutes = 10,
    [int]$ReaderMinutes = 20,
    [int]$EveryMinutes = 2,
    [double]$LimitMB = 50,
    [int]$StepsADay = 1000,
    [string]$OutDir = (Join-Path $env:RUNNER_TEMP 'narrator')
)
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
. "$PSScriptRoot\Memory.ps1"
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
namespace KaleoCi {
    public static class Reader {
        [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
        [DllImport("UIAutomationCore.dll")] public static extern bool UiaClientsAreListening();
    }
}
'@
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

# --- What the numbers say. No Windows in here, so it can be tried anywhere.

# Least-squares slope of $Values over $Minutes and its standard error.
function Get-Fit([double[]]$Minutes, [double[]]$Values) {
    $n = $Minutes.Count
    if ($n -lt 4) { return $null }
    $mx = ($Minutes | Measure-Object -Average).Average
    $my = ($Values | Measure-Object -Average).Average
    $sxx = 0.0; $sxy = 0.0
    for ($i = 0; $i -lt $n; $i++) {
        $sxx += ($Minutes[$i] - $mx) * ($Minutes[$i] - $mx)
        $sxy += ($Minutes[$i] - $mx) * ($Values[$i] - $my)
    }
    if ($sxx -eq 0) { return $null }
    $slope = $sxy / $sxx
    $rest = 0.0
    for ($i = 0; $i -lt $n; $i++) {
        $off = $Values[$i] - $my - $slope * ($Minutes[$i] - $mx)
        $rest += $off * $off
    }
    return [pscustomobject]@{ Slope = $slope; Error = [math]::Sqrt($rest / ($n - 2) / $sxx) }
}

# One case: $MB in a day, give or take $Give (twice the standard error).
# $Why holds the reasons why it can't be judged.
function Get-Verdict([string]$Name, [double]$MB, [double]$Give, [double]$Limit, [string[]]$Why) {
    $result = if ($Why.Count) { 'NOT JUDGED' }
    elseif ($MB - $Give -gt $Limit) { 'FAIL' }
    elseif ($MB + $Give -le $Limit) { 'PASS' }
    else { $Why = @("too close to $Limit MB to say"); 'NOT JUDGED' }
    return [pscustomobject]@{ Name = $Name; MB = [math]::Round($MB, 1) + 0; Give = [math]::Round($Give, 1); Result = $result; Why = $Why -join '; ' }
}

# The three cases from the four stretches ($Fits: Still, Walk, ReaderStill,
# ReaderWalk; MB a minute) and the steps a minute of the two walks.
function Get-Cases($Fits, [double]$Steps, [double]$ReaderSteps, [string[]]$NoReader, [string[]]$NoChange, [string[]]$NoWalk, [double]$Limit, [int]$StepsADay) {
    $all = [string[]]@($NoReader)
    foreach ($name in 'Still', 'Walk', 'ReaderStill', 'ReaderWalk') {
        if (-not $NoReader.Count -and $null -eq $Fits[$name]) { $all += "too few readings ($name)" }
    }
    if ($all.Count) {
        $why = [string[]]($all + $NoChange + $NoWalk)
        return @('8 hours of moving figures', "$StepsADay steps along the dock", 'Both, one day' | ForEach-Object { Get-Verdict $_ 0 0 $Limit $why })
    }
    $hours = 8 * 60
    $figures = ($Fits.ReaderStill.Slope - $Fits.Still.Slope) * $hours
    $figuresGive = 2 * $hours * [math]::Sqrt([math]::Pow($Fits.ReaderStill.Error, 2) + [math]::Pow($Fits.Still.Error, 2))
    # A step: what the walk adds to standing still, with Narrator less without.
    $with = 0.0; $without = 0.0; $stepError = 0.0
    if ($Steps -gt 0 -and $ReaderSteps -gt 0) {
        $with = ($Fits.ReaderWalk.Slope - $Fits.ReaderStill.Slope) / $ReaderSteps
        $without = ($Fits.Walk.Slope - $Fits.Still.Slope) / $Steps
        $stepError = [math]::Sqrt(
            ([math]::Pow($Fits.ReaderWalk.Error, 2) + [math]::Pow($Fits.ReaderStill.Error, 2)) / ($ReaderSteps * $ReaderSteps) +
            ([math]::Pow($Fits.Walk.Error, 2) + [math]::Pow($Fits.Still.Error, 2)) / ($Steps * $Steps))
    }
    $walk = ($with - $without) * $StepsADay
    $walkGive = 2 * $stepError * $StepsADay
    return @(
        Get-Verdict '8 hours of moving figures' $figures $figuresGive $Limit $NoChange
        Get-Verdict "$StepsADay steps along the dock" $walk $walkGive $Limit $NoWalk
        Get-Verdict 'Both, one day' ($figures + $walk) ([math]::Sqrt($figuresGive * $figuresGive + $walkGive * $walkGive)) $Limit ([string[]]@($NoChange) + @($NoWalk))
    )
}

# --- The run.

$Uia = [Windows.Automation.AutomationElement]
function Get-DockHwnd { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock') }

# Every control in the dock. A read costs about 48 KB itself, so it is only
# done between the stretches.
function Read-Dock {
    $any = New-Object Windows.Automation.PropertyCondition($Uia::IsControlElementProperty, $true)
    return @($Uia::FromHandle((Get-DockHwnd)).FindAll([Windows.Automation.TreeScope]::Descendants, $any))
}

# Presses keys together, then lets go in reverse, as fingers do. The Windows
# key is an extended one (KEYEVENTF_EXTENDEDKEY, 1); KEYEVENTF_KEYUP is 2.
function Send-Keys([byte[]]$Keys) {
    foreach ($key in $Keys) { [KaleoCi.Reader]::keybd_event($key, 0, [uint32]($key -eq 0x5B ? 1 : 0), [UIntPtr]::Zero); Start-Sleep -Milliseconds 30 }
    $up = [byte[]]$Keys.Clone()
    [array]::Reverse($up)
    foreach ($key in $up) { [KaleoCi.Reader]::keybd_event($key, 0, [uint32]($key -eq 0x5B ? 3 : 2), [UIntPtr]::Zero); Start-Sleep -Milliseconds 30 }
}

# Presses $Keys until the focus moves no more: Tab stays at either end of the
# dock (src/dock/keysStay.ts). Returns the moves.
function Step-ToEnd([byte[]]$Keys) {
    $was = $Uia::FocusedElement.GetRuntimeId() -join '.'
    for ($moves = 0; $moves -lt 60; $moves++) {
        Send-Keys $Keys
        Start-Sleep -Milliseconds 300
        $now = $Uia::FocusedElement.GetRuntimeId() -join '.'
        if ($now -eq $was) { return $moves }
        $was = $now
    }
    throw "Tab didn't come to an end of the dock in 60 steps"
}

function Test-DockInFront { [KaleoCi.Native]::GetForegroundWindow() -eq (Get-DockHwnd) }

# One stretch: 2 minutes to settle, then a reading every $EveryMinutes. With
# -Walk a step every 2 s, to the last stop of Tab and back, all the while.
$script:samples = [System.Collections.Generic.List[object]]::new()
function Invoke-Stretch([string]$Name, [int]$Minutes, [switch]$Walk) {
    Write-Host "== $Name, $Minutes minutes"
    Move-Pointer 0 0
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $steps = 0; $lost = 0; $at = 0; $way = 1
    if ($Walk) {
        # From the first stop.
        if (-not (Test-DockInFront)) { Send-Keys $script:shortcut; Start-Sleep -Milliseconds 300 }
        for ($i = 1; $i -lt $script:stops; $i++) { Send-Keys ([byte[]](0x10, 0x09)) }
    }
    $cpu = Get-ReaderCpu
    for ($minute = 2; $minute -le $Minutes + 2; $minute += $EveryMinutes) {
        while ($clock.Elapsed.TotalSeconds -lt $minute * 60) {
            if (-not $Walk) { Start-Sleep -Milliseconds 500; continue }
            $next = $clock.ElapsedMilliseconds + 2000
            if (-not (Test-DockInFront)) { $lost++; Send-Keys $script:shortcut; Start-Sleep -Milliseconds 300 }
            if (Test-DockInFront) {
                Send-Keys ($way -gt 0 ? [byte[]](0x09) : [byte[]](0x10, 0x09))
                $steps++; $at += $way
                if ($at -ge $script:stops - 1) { $way = -1 } elseif ($at -le 0) { $way = 1 }
            }
            $wait = $next - $clock.ElapsedMilliseconds
            if ($wait -gt 0) { Start-Sleep -Milliseconds $wait }
        }
        if ($script:run.Process.HasExited) { throw "the dock ended during the run (exit code $($script:run.Process.ExitCode))" }
        $script:samples.Add([pscustomobject]@{ Stretch = $Name; Minute = $clock.Elapsed.TotalMinutes; Sample = (Get-MemorySample "$Name, $minute min" $script:run.Process.Id $clock.Elapsed.TotalSeconds) })
    }
    $took = $clock.Elapsed.TotalMinutes
    $after = Get-ReaderCpu
    $used = if ($null -ne $cpu -and $null -ne $after) { ($after - $cpu) * 1000 / $took } else { $null }
    $mine = @($script:samples | Where-Object Stretch -eq $Name)
    $fit = Get-Fit ([double[]]@($mine | ForEach-Object { $_.Minute })) ([double[]]@($mine | ForEach-Object { Get-BrowserMB $_.Sample }))
    $done = [pscustomobject]@{ Name = $Name; Fit = $fit; Steps = $steps; Lost = $lost; StepsAMinute = $steps / $took; ReaderCpu = $used }
    Write-Host ("  browser process {0:+0.000;-0.000} MB a minute (give or take {1:0.000}); steps {2}, focus lost {3}; Narrator's CPU {4} ms a minute" -f $fit.Slope, (2 * $fit.Error), $steps, $lost, $(if ($null -eq $used) { 'no' } else { [math]::Round($used, 1) }))
    return $done
}
function Get-BrowserMB($Sample) { (@($Sample.Breakdown | Where-Object Role -eq 'webview2 browser') | Measure-Object CommitMB -Sum).Sum }

# Seconds of CPU Narrator has used, or nothing while it doesn't run.
function Get-ReaderCpu {
    $all = @(Get-Process -Name Narrator -ErrorAction SilentlyContinue)
    if (-not $all.Count) { return $null }
    return ($all | Measure-Object -Property CPU -Sum).Sum
}

# How often a minute the CPU tile's name changes, over 30 s. Outside the
# stretches, as each look is a read.
function Get-ChangesAMinute {
    $tile = Read-Dock | Where-Object { $_.Current.Name -match '^CPU( \d+%)?$' } | Select-Object -First 1
    if ($null -eq $tile) { return 0 }
    $was = $tile.Current.Name; $changes = 0
    for ($i = 0; $i -lt 30; $i++) {
        Start-Sleep -Seconds 1
        $now = $tile.Current.Name
        if ($now -ne $was) { $changes++; $was = $now }
    }
    return $changes * 2
}

Write-Host "Installing $Installer"
$null = Install-Dock $Installer
$dock = Find-InstalledDock
Get-Process kaleo-dock -ErrorAction SilentlyContinue | ForEach-Object { Start-Process -FilePath $dock -ArgumentList '--quit' -Wait }

# A first start writes settings.json; then CPU and Memory are pinned in it.
$first = Start-Dock $dock
$file = Join-Path $script:DataDir 'settings.json'
Wait-Until -What 'settings.json' -Condition { Test-Path $file } | Out-Null
Stop-Dock $dock $first.Process
$settings = Get-Content $file -Raw | ConvertFrom-Json
$settings | Add-Member -Force -NotePropertyName widgets -NotePropertyValue ([pscustomobject]@{
        items = @(
            [pscustomobject]@{ id = 1; kind = 'cpu'; size = 'S'; x = 24; y = 24 }
            [pscustomobject]@{ id = 2; kind = 'memory'; size = 'S'; x = 204; y = 24 }
        )
        dock = @(1, 2)
    })
Set-Content -Path $file -Value ($settings | ConvertTo-Json -Depth 20) -Encoding utf8NoBOM

$opened = @(1..2 | ForEach-Object { Start-Process notepad -PassThru })
Start-Sleep -Seconds 2
# The load: a core busy and free again, for 0.5 to 3 s each.
$load = Start-Job {
    while ($true) {
        $until = [DateTime]::UtcNow.AddMilliseconds((Get-Random -Minimum 500 -Maximum 3000))
        while ([DateTime]::UtcNow -lt $until) { $null = [math]::Sqrt(2) }
        Start-Sleep -Milliseconds (Get-Random -Minimum 500 -Maximum 3000)
    }
}
$homeKey = 'HKCU:\Software\Microsoft\Narrator\NarratorHome'
$logStart = Get-LogLength
$script:run = Start-Dock $dock
$stretches = [ordered]@{}
$noReader = [string[]]@(); $noChange = [string[]]@(); $noWalk = [string[]]@()
$narrator = $false
try {
    Wait-Until -TimeoutMs 20000 -What 'CPU and Memory pinned in the dock' -Condition {
        $script:read = Read-Dock
        $names = @($script:read | ForEach-Object { $_.Current.Name })
        [bool]($names -match '^CPU \d+%$') -and [bool]($names -match '^Memory \d+% in use$')
    } | Out-Null
    Write-Host "The dock: $($script:read.Count) controls in one whole read"
    $taken = "$(Read-LogSince $logStart)" -split "`n" | Where-Object { $_ -match 'shortcut: focuses the dock' } | Select-Object -Last 1
    if (-not $taken) { throw 'the dock has no shortcut to walk from' }
    $script:shortcut = if ($taken -match 'Ctrl\+Win\+Alt\+D') { [byte[]](0x11, 0x5B, 0x12, 0x44) } else { [byte[]](0x5B, 0x12, 0x44) }
    Send-Keys $script:shortcut
    Wait-Until -TimeoutMs 5000 -What 'the dock in front by its shortcut' -Condition { Test-DockInFront } | Out-Null
    $null = Step-ToEnd ([byte[]](0x10, 0x09))
    $script:stops = 1 + (Step-ToEnd ([byte[]](0x09)))
    Write-Host "Tab stops at $($script:stops) places along the dock"
    if ($script:stops -lt 2) { throw "Tab doesn't move along the dock" }

    $stretches.Still = Invoke-Stretch 'Without Narrator, left alone' $ControlMinutes
    Write-Host "The CPU tile changes $(Get-ChangesAMinute) times a minute"
    $stretches.Walk = Invoke-Stretch 'Without Narrator, walked by Tab' $ControlMinutes -Walk

    Write-Host "UI Automation clients listening before Narrator: $([KaleoCi.Reader]::UiaClientsAreListening())"
    $exe = Join-Path $env:SystemRoot 'System32\Narrator.exe'
    if (-not (Test-Path $exe)) { $noReader += 'this machine has no Narrator' }
    else {
        # Without its welcome window, which would take the focus.
        New-Item -Force -Path $homeKey | Out-Null
        Set-ItemProperty -Path $homeKey -Name AutoStart -Value 0 -Type DWord
        try { Start-Process -FilePath $exe } catch { $noReader += "Narrator doesn't start: $($_.Exception.Message)" }
        Start-Sleep -Seconds 20
        $narrator = $null -ne (Get-ReaderCpu)
        if (-not $narrator -and -not $noReader.Count) { $noReader += 'Narrator had ended 20 s after its start' }
    }
    Write-Host "UI Automation clients listening with Narrator: $([KaleoCi.Reader]::UiaClientsAreListening())"
    if ($narrator) {
        $stretches.ReaderStill = Invoke-Stretch 'With Narrator, left alone' $ReaderMinutes
        $changes = Get-ChangesAMinute
        Write-Host "The CPU tile changes $changes times a minute"
        if ($changes -lt 10) { $noChange += "the CPU tile changed only $changes times a minute" }
        $stretches.ReaderWalk = Invoke-Stretch 'With Narrator, walked by Tab' $ReaderMinutes -Walk
        if ($null -eq (Get-ReaderCpu)) { $noReader += 'Narrator ended during the run' }
        else {
            # Did it follow the focus at all? If it didn't, a flat line says
            # nothing. A name read out takes it far more than 1 ms.
            $more = $stretches.ReaderWalk.ReaderCpu - $stretches.ReaderStill.ReaderCpu
            $each = $more / [math]::Max(1, $stretches.ReaderWalk.StepsAMinute)
            Write-Host ("Narrator's CPU for a step along the dock: {0:0.0} ms" -f $each)
            if ($each -lt 1) { $noReader += 'Narrator did no work while the focus moved along the dock' }
        }
        foreach ($walked in $stretches.Walk, $stretches.ReaderWalk) {
            if ($walked.StepsAMinute -lt 20) { $noWalk += "$($walked.Name): only $([math]::Round($walked.StepsAMinute, 1)) steps a minute" }
            if ($walked.Lost -gt $walked.Steps * 0.1) { $noWalk += "$($walked.Name): the dock lost the focus $($walked.Lost) times" }
        }
    }
} finally {
    Get-Process -Name Narrator -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    Remove-Item -Path $homeKey -Recurse -Force -ErrorAction SilentlyContinue
    $load | Remove-Job -Force
    if (-not $script:run.Process.HasExited) { Stop-Dock $dock $script:run.Process }
    $opened | Stop-Process -Force -ErrorAction SilentlyContinue
}

$fits = @{}
foreach ($name in $stretches.Keys) { $fits[$name] = $stretches[$name].Fit }
$cases = @(Get-Cases $fits ($stretches.Walk ? $stretches.Walk.StepsAMinute : 0) ($stretches.ReaderWalk ? $stretches.ReaderWalk.StepsAMinute : 0) $noReader $noChange $noWalk $LimitMB $StepsADay)

$roles = @($script:samples | ForEach-Object { $_.Sample.Breakdown } | ForEach-Object { $_.Role } | Sort-Object -Unique)
$growth = foreach ($name in $stretches.Keys) {
    $mine = @($script:samples | Where-Object Stretch -eq $stretches[$name].Name)
    $minutes = [double[]]@($mine | ForEach-Object { $_.Minute })
    $each = foreach ($role in $roles) {
        $fit = Get-Fit $minutes ([double[]]@($mine | ForEach-Object { (@($_.Sample.Breakdown | Where-Object Role -eq $role) | Measure-Object CommitMB -Sum).Sum }))
        '{0:+0.000;-0.000;0}' -f $fit.Slope
    }
    "| $($stretches[$name].Name) | $([math]::Round($stretches[$name].StepsAMinute, 1)) | $($each -join ' | ') |"
}
$rows = foreach ($one in $cases) { "| $($one.Name) | $(if ($one.Result -eq 'NOT JUDGED' -and $one.Why -notmatch '^too close') { 'not known' } else { "$($one.MB) give or take $($one.Give)" }) | $($one.Result)$(if ($one.Why) { ": $($one.Why)" }) |" }
$summary = @"
### What Narrator costs in a day (limit $LimitMB MB)

| With Narrator less without | MB, browser process, committed | |
|---|---|---|
$($rows -join "`n")

Committed memory, MB a minute:

| Stretch | Steps a minute | $($roles -join ' | ') |
|---|---|$(($roles | ForEach-Object { '---' }) -join '|')|
$($growth -join "`n")
"@
Write-Host $summary
$summary | Set-Content (Join-Path $OutDir 'narrator.md')
if ($env:GITHUB_STEP_SUMMARY) { $summary >> $env:GITHUB_STEP_SUMMARY }

$failed = @($cases | Where-Object Result -eq 'FAIL')
$open = @($cases | Where-Object Result -eq 'NOT JUDGED')
if ($open.Count) { Write-Host "::warning::Narrator: $($open.Count) of $($cases.Count) cases NOT JUDGED ($($open.Why | Select-Object -Unique))" }
$last = "Narrator: $(@($cases | Where-Object Result -eq 'PASS').Count) passed, $($failed.Count) failed, $($open.Count) judged nothing$(if ($open.Count) { ": $(($open | ForEach-Object Name) -join ', ')" })"
Write-Host $last
# A case that judged nothing is no pass, so it is red as well.
if ($failed.Count -or $open.Count) { throw $last }
