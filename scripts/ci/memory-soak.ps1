# Memory over an hour: does it level off? Starts the installed dock and
# reads its memory (every process: the app, the watchdog, each WebView2
# process) every 5 minutes for 60 minutes.
#
#   -Mode idle    the dock is left alone, with two Notepad windows open.
#   -Mode active  about every 30 s: the Control Center opens and closes,
#                 Notepad's previews open and close, the dock's menu opens
#                 and closes, and the pointer sweeps the icons.
#
# Each reading is taken after 15 s without input, so the dock is in the
# same idle state each time. Fails if, over the last 20 minutes, the
# memory still rises: a least-squares slope above 0.1 MB a minute (2 MB in
# 20 minutes), in the private working set or in committed memory. Names
# the process that grew most either way.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [ValidateSet('idle', 'active')] [string]$Mode,
    [int]$Minutes = 60,
    [int]$EveryMinutes = 5,
    [int]$JudgeMinutes = 20,
    [double]$MaxSlopeMBPerMinute = 0.1,
    [string]$OutDir = (Join-Path $env:RUNNER_TEMP 'memory-soak')
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
. "$PSScriptRoot\Memory.ps1"
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

$Uia = [Windows.Automation.AutomationElement]
$Tree = [Windows.Automation.TreeScope]

function Get-DockHwnd { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock') }
function Get-PreviewHwnd { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock previews') }
function Test-PreviewsShown {
    $p = Get-PreviewHwnd
    return $p -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($p)
}

function Find-Control([string]$Pattern) {
    $hwnd = Get-DockHwnd
    if ($hwnd -eq [IntPtr]::Zero) { return $null }
    $any = New-Object Windows.Automation.PropertyCondition($Uia::IsControlElementProperty, $true)
    return $Uia::FromHandle($hwnd).FindAll($Tree::Descendants, $any) |
        Where-Object { $_.Current.Name -match $Pattern } | Select-Object -First 1
}

function Click-Control([string]$Pattern, [switch]$Right) {
    $element = Find-Control $Pattern
    if ($null -eq $element) { throw "no '$Pattern' in the dock" }
    $r = $element.Current.BoundingRectangle
    $x = [int]($r.X + $r.Width / 2); $y = [int]($r.Y + $r.Height / 2)
    Move-Pointer $x $y
    Start-Sleep -Milliseconds 200
    Send-Click $x $y ([bool]$Right)
    Start-Sleep -Milliseconds 150
}

# One round of use. Each part that doesn't happen is counted, not fatal:
# the soak is about memory, the other jobs about behaviour.
$script:done = 0
$script:missed = [ordered]@{ 'Control Center' = 0; previews = 0; menu = 0 }
function Use-Dock {
    try {
        Click-Control '^(Ethernet|Wi-Fi)'
        Wait-Until -TimeoutMs 5000 -What 'the Control Center' -Condition { Test-PanelShown } | Out-Null
        Start-Sleep -Milliseconds 800
        Click-Control '^(Ethernet|Wi-Fi)'
        Wait-Until -TimeoutMs 3000 -What 'the Control Center closes' -Condition { -not (Test-PanelShown) } | Out-Null
    } catch { $script:missed['Control Center']++ }
    try {
        Click-Control '^Notepad, \d+ windows'
        Wait-Until -TimeoutMs 4000 -What 'the previews' -Condition { Test-PreviewsShown } | Out-Null
        Start-Sleep -Milliseconds 800
        Click-Control '^Notepad, \d+ windows'
        Wait-Until -TimeoutMs 3000 -What 'the previews close' -Condition { -not (Test-PreviewsShown) } | Out-Null
    } catch { $script:missed['previews']++ }
    try {
        $at = Get-DockEmptyPoint
        [void](Open-ContextMenu $at.X $at.Y)
        Start-Sleep -Milliseconds 500
        Send-Click 2 2
        Wait-Until -TimeoutMs 3000 -What 'the menu closes' -Condition { -not (Test-MenuShown) } | Out-Null
    } catch { $script:missed['menu']++ }
    $win = Get-DockWindowRect
    $y = $win.Bottom - [int](($win.Bottom - $win.Top) / 4)
    for ($x = $win.Left + 40; $x -lt $win.Right - 20; $x += 48) {
        Move-Pointer $x $y
        Start-Sleep -Milliseconds 120
    }
    Move-Pointer 0 0
    $script:done++
}

# Least-squares slope of $Values over $Minutes, in units a minute.
function Get-Slope([double[]]$Minutes, [double[]]$Values) {
    $n = $Minutes.Count
    if ($n -lt 2) { return 0 }
    $mx = ($Minutes | Measure-Object -Average).Average
    $my = ($Values | Measure-Object -Average).Average
    $num = 0.0; $den = 0.0
    for ($i = 0; $i -lt $n; $i++) {
        $num += ($Minutes[$i] - $mx) * ($Values[$i] - $my)
        $den += ($Minutes[$i] - $mx) * ($Minutes[$i] - $mx)
    }
    if ($den -eq 0) { return 0 }
    return $num / $den
}

Write-Host "Installing $Installer"
Start-Process -FilePath $Installer -ArgumentList '/S' -Wait
$dock = Find-InstalledDock
Get-Process kaleo-dock -ErrorAction SilentlyContinue | ForEach-Object {
    Start-Process -FilePath $dock -ArgumentList '--quit' -Wait
}
Start-Sleep -Seconds 3

# Previews need an app with several windows; both modes have the same apps.
$notes = Join-Path $env:RUNNER_TEMP 'soak-notes'
New-Item -ItemType Directory -Force -Path $notes | Out-Null
$opened = @(1..2 | ForEach-Object {
        $file = Join-Path $notes "Window $_.txt"
        Set-Content -Path $file -Value '' -NoNewline
        Start-Process notepad -ArgumentList "`"$file`"" -PassThru
    })
Start-Sleep -Seconds 2

$run = Start-Dock $dock
$clock = [Diagnostics.Stopwatch]::StartNew()
$samples = [System.Collections.Generic.List[object]]::new()
try {
    Start-Sleep -Seconds 30
    $samples.Add((Get-MemorySample "$Mode, 0 min" $run.Process.Id $clock.Elapsed.TotalSeconds))
    for ($minute = $EveryMinutes; $minute -le $Minutes; $minute += $EveryMinutes) {
        $readAt = $minute * 60 + 30
        # Use until 15 s before the reading, then leave it alone.
        while ($clock.Elapsed.TotalSeconds -lt $readAt - 35) {
            if ($Mode -eq 'active') { Use-Dock }
            $wait = [math]::Min(20, $readAt - 15 - $clock.Elapsed.TotalSeconds)
            if ($wait -gt 0) { Start-Sleep -Seconds ([int][math]::Ceiling($wait)) }
        }
        $left = $readAt - $clock.Elapsed.TotalSeconds
        if ($left -gt 0) { Start-Sleep -Seconds ([int][math]::Ceiling($left)) }
        if ($run.Process.HasExited) { throw "the dock ended during the soak (exit code $($run.Process.ExitCode))" }
        $samples.Add((Get-MemorySample "$Mode, $minute min" $run.Process.Id $clock.Elapsed.TotalSeconds))
    }
} finally {
    if (-not $run.Process.HasExited) { Stop-Dock $dock $run.Process }
    $opened | Stop-Process -Force -ErrorAction SilentlyContinue
}

# The table, minute by minute, with each role's private working set.
$roles = @($samples | ForEach-Object { $_.Breakdown } | ForEach-Object { $_.Role } | Sort-Object -Unique)
function Get-RoleMB($Sample, [string]$Role, [string]$Field) {
    [math]::Round((@($Sample.Breakdown | Where-Object Role -eq $Role) | Measure-Object $Field -Sum).Sum, 1)
}
$header = "| Minute | Private WS MB | Commit MB | $(($roles | ForEach-Object { "$_ WS" }) -join ' | ') |"
$rule = "|---|---|---|$(($roles | ForEach-Object { '---' }) -join '|')|"
$rows = foreach ($s in $samples) {
    $minute = [math]::Round(($s.AtSeconds - 30) / 60)
    "| $minute | $($s.PrivateWsMB) | $($s.CommitMB) | $(($roles | ForEach-Object { Get-RoleMB $s $_ 'PrivateWsMB' }) -join ' | ') |"
}

# The judgement: the readings in the last $JudgeMinutes minutes.
$last = @($samples | Where-Object { ($_.AtSeconds - 30) / 60 -ge $Minutes - $JudgeMinutes - 0.5 })
$x = [double[]]@($last | ForEach-Object { ($_.AtSeconds - 30) / 60 })
$wsSlope = Get-Slope $x ([double[]]@($last | ForEach-Object { $_.PrivateWsMB }))
$commitSlope = Get-Slope $x ([double[]]@($last | ForEach-Object { $_.CommitMB }))
$growth = foreach ($role in $roles) {
    [pscustomobject]@{
        Role = $role
        WsSlope = Get-Slope $x ([double[]]@($last | ForEach-Object { Get-RoleMB $_ $role 'PrivateWsMB' }))
        CommitSlope = Get-Slope $x ([double[]]@($last | ForEach-Object { Get-RoleMB $_ $role 'CommitMB' }))
    }
}
$most = $growth | Sort-Object { [math]::Max($_.WsSlope, $_.CommitSlope) } -Descending | Select-Object -First 1
$verdict = if ($wsSlope -gt $MaxSlopeMBPerMinute -or $commitSlope -gt $MaxSlopeMBPerMinute) { 'still rising' } else { 'levelled off' }
$use = if ($Mode -eq 'active') {
    "Rounds of use: $script:done. Missed: $(($script:missed.GetEnumerator() | ForEach-Object { "$($_.Key) $($_.Value)" }) -join ', ')."
} else { 'Left alone.' }
$summary = @"
### Memory over $Minutes minutes ($Mode)

$use

$header
$rule
$($rows -join "`n")

Last $JudgeMinutes minutes: private working set $('{0:+0.000;-0.000;0}' -f $wsSlope) MB a minute, committed $('{0:+0.000;-0.000;0}' -f $commitSlope) MB a minute (limit +$MaxSlopeMBPerMinute): **$verdict**. Most growth: $($most.Role) ($('{0:+0.000;-0.000;0}' -f $most.WsSlope) WS, $('{0:+0.000;-0.000;0}' -f $most.CommitSlope) commit MB a minute).
"@
Write-Host $summary
if ($env:GITHUB_STEP_SUMMARY) { $summary | Out-File -Append $env:GITHUB_STEP_SUMMARY }
[pscustomobject]@{
    Mode = $Mode
    Samples = $samples
    WsSlope = $wsSlope
    CommitSlope = $commitSlope
    Growth = $growth
    Rounds = $script:done
    Missed = $script:missed
} | ConvertTo-Json -Depth 5 | Set-Content (Join-Path $OutDir "memory-soak-$Mode.json")

if ($Mode -eq 'active' -and $script:done -gt 0) {
    $missedAll = ($script:missed.Values | Measure-Object -Sum).Sum
    if ($missedAll -gt $script:done * 3 / 10) { throw "the dock missed $missedAll of $($script:done * 3) panel, preview and menu opens; the soak didn't exercise it" }
}
if ($verdict -ne 'levelled off') {
    throw "memory still rises over the last $JudgeMinutes minutes ($('{0:+0.000}' -f $wsSlope) MB/min working set, $('{0:+0.000}' -f $commitSlope) MB/min committed); most growth in $($most.Role)"
}
