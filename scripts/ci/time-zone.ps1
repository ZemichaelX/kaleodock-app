# The dock's clock is right within two seconds when the PC's time zone
# changes under it: a flight, or Windows setting it by itself. The dock
# stands where the taskbar's clock was, and a browser page keeps the zone its
# formatters were made in, so only the real thing shows it. Runs on every PR
# (the smoke job) and in the full tier.
#
# tzutil sets the zone, as the user's own tools do; the clock tile is read by
# its name, as a screen reader does. Whatever happens, the zone is put back.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [int]$WithinMs = 2000
)
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"

$script:failures = 0
function Assert([bool]$Condition, [string]$What) {
    if ($Condition) { Write-Host "  ok   $What" } else { Write-Host "  FAIL $What"; $script:failures++ }
}

function Get-DockHwnd { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock') }

# "21:27, Sat 5 Dec", "9:27 PM, Sat, Dec 5": the time in a clock tile's name,
# in minutes since midnight, or nothing.
function Get-ClockMinutes([string]$Name) {
    if ($Name -notmatch '^(\d{1,2})[:.](\d\d)(?:[:.]\d\d)?(?:\s([AP])M)?,') { return }
    $hour = [int]$Matches[1]
    if ($Matches[3]) { $hour = $hour % 12 + $(if ($Matches[3] -eq 'P') { 12 } else { 0 }) }
    return $hour * 60 + [int]$Matches[2]
}

function Find-ClockTile {
    $button = New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
    $root = [Windows.Automation.AutomationElement]::FromHandle((Get-DockHwnd))
    foreach ($tile in $root.FindAll([Windows.Automation.TreeScope]::Descendants, $button)) {
        if ($null -ne (Get-ClockMinutes $tile.Current.Name)) { return $tile }
    }
}

# Whether the tile shows the time it is in $Zone, a minute's turn aside.
function Test-ClockIn($Tile, [string]$Zone) {
    $shown = Get-ClockMinutes $Tile.Current.Name
    if ($null -eq $shown) { return $false }
    $there = [TimeZoneInfo]::ConvertTimeBySystemTimeZoneId([DateTimeOffset]::UtcNow, $Zone)
    $apart = [Math]::Abs($shown - ($there.Hour * 60 + $there.Minute))
    return $apart -le 1 -or $apart -ge 1439
}

try { $dock = Find-InstalledDock } catch { $dock = $null }
if (-not $dock) {
    Start-Process -FilePath $Installer -ArgumentList '/S' -Wait
    $dock = Find-InstalledDock
}

# With "_dstoff" after it where the clocks aren't to change; tzutil takes it
# back as it gave it.
$was = "$(tzutil /g)".Trim()
if (-not $was) { throw 'tzutil does not say which time zone this is' }
Write-Host "== The PC is in $was"
$since = $start = Get-LogLength
$run = Start-Dock $dock
try {
    $script:tile = $null
    Wait-Until -What 'the clock tile' -Condition { $script:tile = Find-ClockTile; $null -ne $script:tile } | Out-Null
    # None of the first three shows another's time at any time of the year. The
    # first comes while the browser still starts, as when Windows finds the zone
    # by itself just after sign-in. The last comes to a dock at rest.
    foreach ($zone in 'Tokyo Standard Time', 'Hawaiian Standard Time', 'India Standard Time', 'at rest', 'Pacific Standard Time') {
        if ($zone -eq 'at rest') { Start-Sleep -Seconds 12; continue }
        $since = Get-LogLength
        tzutil /s $zone
        if ($LASTEXITCODE) { throw "tzutil could not set $zone" }
        $clock = [Diagnostics.Stopwatch]::StartNew()
        try { Wait-Until -TimeoutMs 15000 -What $zone -Condition { Test-ClockIn $script:tile $zone } | Out-Null } catch { }
        $ms = $clock.ElapsedMilliseconds
        $right = Test-ClockIn $script:tile $zone
        Assert ($right -and $ms -le $WithinMs) "$zone`: the dock's clock says '$($script:tile.Current.Name)' $(if ($right) { "after $ms ms" } else { 'and is wrong' }) (at most $WithinMs ms)"
        try { Wait-Until -TimeoutMs 2000 -What 'its log line' -Condition { (Read-LogSince $since) -match 'time zone was set' } | Out-Null } catch { }
        Assert ((Read-LogSince $since) -match 'time zone was set zone=true') "$zone`: the core heard of it"
        # Said, not failed: the browser tells its pages, but for a change that comes while it starts.
        foreach ($line in ((Read-LogSince $since) -split "`n") -match 'in another zone') { Write-Host "  $($line.Trim())" }
    }
    # The pages share one process, and the page that gives it a zone first is
    # the only one that can change it: the dock's, never a popup's.
    $refused = @((Read-LogSince $start) -split "`n" -match 'stays in another zone|could not be told')
    Assert ($refused.Count -eq 0) "every page took the zone it was given ($($refused.Count) refused)"
    foreach ($line in $refused) { Write-Host "  $($line.Trim())" }
} catch {
    Assert $false $_.Exception.Message
} finally {
    tzutil /s $was
    if ($script:failures) { (Read-LogSince $since) -split "`n" | Select-Object -Last 40 | ForEach-Object { Write-Host "    log | $($_.Trim())" } }
    Stop-Dock $dock $run.Process
}
Assert ("$(tzutil /g)".Trim() -eq $was) "the time zone is $was again"
Assert (Test-TaskbarVisible) 'the taskbar is back after Quit'
if ($script:failures) { throw "$($script:failures) check(s) failed" }
