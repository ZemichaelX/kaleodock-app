# Which action makes Windows' quiet-hours server keep new processes waiting
# for about 90 s? In the quiet job, every start of the dock after the crash
# case waits that long for its first answer, for about twelve minutes,
# though the dock no longer calls the object itself and this script's own
# (older) process is answered at once.
#
# Each step below is followed by a call from a brand-new process (the
# watchdog's `--quiet-read` helper), at once and again 10, 30 and 60 s
# later, with the CPU time Windows' notification service (WpnUserService,
# the object's server) used meanwhile.
#
# Run 1 found: killing the dock or Notepad changes nothing; any profile
# switch slows the next new process for a moment (0.8 s, 3.4 s), never
# for minutes.
#
# Run 2 found it: only "the dock seeing a switch, then quitting" stalled
# (109 s). The watchdog's put-back hit its 5 s limit and the watchdog
# ended with the call unfinished.
#
# Run 3: helpers that are never cut off did not help.
#
# Run 4: a switch while the dock's web views shut down (5 still up) is fine,
# so WebView2 is not it either. Run 5: putting it back before the exit
# begins did not help.
#
# Run 6: the dock's watcher read the instant Windows saved a switch. That
# read waited 4.5 s, and the one started by the put-back on quit was still
# waiting after the dock had gone. Run 7: letting each change settle for a
# second before reading did not help; a read a second after the dock's own
# switch still waited 119 s.
#
# Run 7's logs point at something else. Each stall came right after a
# process changed the setting and let go of the object at once: this CI's
# own switches, the helpers' switches and, before them, the dock's put-back
# just before it exited. Windows then failed to start the object for new
# processes (CO_E_SERVER_EXEC_FAILURE after about two minutes, or the next
# change); a process that had made one before still got answers. Where
# other processes held the object during the change (reads racing a
# switch), nothing stalled. The helpers and this CI's switches now hold the
# object 5 s after a change; the two steps after the race test check the
# cause directly, with a new process that switches and exits.
param([Parameter(Mandatory)] [string]$Installer)
. "$PSScriptRoot\Kaleo.ps1"
Add-Type -Path (Join-Path $PSScriptRoot 'Quiet.cs')

$Off = 'Microsoft.QuietHoursProfile.Unrestricted'
$Priority = 'Microsoft.QuietHoursProfile.PriorityOnly'
$Alarms = 'Microsoft.QuietHoursProfile.AlarmsOnly'
$SlowMs = 5000

Start-Process -FilePath $Installer -ArgumentList '/S' -Wait
$dock = Find-InstalledDock
$helper = Join-Path (Split-Path $dock) 'kaleo-watchdog.exe'

# Who serves the object: the AppID's settings and the process behind it.
$appId = Get-Item 'Registry::HKEY_CLASSES_ROOT\AppID\{AB7BDC53-0BB5-44F5-9E25-C444313D4686}' -ErrorAction SilentlyContinue
if ($appId) { Write-Host "AppID: $(($appId.GetValueNames() | ForEach-Object { "$(if ($_) { $_ } else { '(default)' })=$($appId.GetValue($_))" }) -join '; ')" }
else { Write-Host 'AppID: none under HKCR' }

function Get-WpnCpu {
    $svc = Get-CimInstance Win32_Service -Filter "Name LIKE 'WpnUserService%' AND State = 'Running'" | Select-Object -First 1
    if (-not $svc) { return $null }
    $proc = Get-Process -Id $svc.ProcessId -ErrorAction SilentlyContinue
    if (-not $proc) { return $null }
    return $proc.TotalProcessorTime.TotalMilliseconds
}

function Invoke-Helper([string]$Arguments) {
    $info = [Diagnostics.ProcessStartInfo]::new($helper, $Arguments)
    $info.RedirectStandardOutput = $true
    $info.UseShellExecute = $false
    $proc = [Diagnostics.Process]::Start($info)
    $out = $proc.StandardOutput.ReadToEnd()
    $proc.WaitForExit()
    return $out.Trim()
}

function Measure-Fresh {
    $info = [Diagnostics.ProcessStartInfo]::new($helper, '--quiet-read')
    $info.RedirectStandardOutput = $true
    $info.UseShellExecute = $false
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $proc = [Diagnostics.Process]::Start($info)
    $out = $proc.StandardOutput.ReadToEnd()
    $proc.WaitForExit()
    return [pscustomobject]@{ Ms = $timer.ElapsedMilliseconds; Answer = $out.Trim() }
}

# The watchdog processes running now, with their arguments and age: a
# helper still running long after its call shows which call is stuck.
function Get-Helpers {
    $now = Get-Date
    @(Get-CimInstance Win32_Process -Filter "Name = 'kaleo-watchdog.exe'" -ErrorAction SilentlyContinue | ForEach-Object {
        $args_ = ("$($_.CommandLine)" -split 'kaleo-watchdog.exe"?\s*', 2)[-1]
        "[$args_, $([int]($now - $_.CreationDate).TotalMilliseconds) ms, pid $($_.ProcessId), parent $($_.ParentProcessId)]"
    }) -join ' '
}

$report = [Collections.Generic.List[string]]::new()
function Probe([string]$After) {
    $slow = $false
    $waited = 0
    foreach ($wait in 0, 10, 30, 60) {
        if ($wait) { Start-Sleep -Seconds ($wait - $waited); $waited = $wait }
        $cpu = Get-WpnCpu
        $running = Get-Helpers
        if ($running) { Write-Host "  running before the call: $running"; $report.Add("after ${After}, +${wait} s, running: $running") }
        $call = Measure-Fresh
        $timer = [Diagnostics.Stopwatch]::StartNew(); $null = [KaleoCi.Quiet]::Get(); $hostMs = $timer.ElapsedMilliseconds
        $used = if ($null -ne $cpu -and $null -ne (Get-WpnCpu)) { "$([int]((Get-WpnCpu) - $cpu)) ms" } else { 'unknown' }
        $line = "after ${After}, +${wait} s: a new process $($call.Ms) ms (WpnUserService CPU meanwhile $used), this script $hostMs ms ($($call.Answer))"
        Write-Host "  $line"
        $report.Add($line)
        if ($call.Ms -gt $SlowMs) { $slow = $true; break }
    }
    if (-not $slow) { return }
    $since = [Diagnostics.Stopwatch]::StartNew()
    while ($since.Elapsed.TotalMinutes -lt 5) {
        Start-Sleep -Seconds 20
        $call = Measure-Fresh
        if ($call.Ms -le 1000) {
            $line = "after ${After}: new processes answered at once again $([int]$since.Elapsed.TotalSeconds) s later"
            Write-Host "  $line"; $report.Add($line)
            return
        }
    }
    $report.Add("after ${After}: still slow 5 min later")
}

Write-Host "::group::Where the quiet-hours stall comes from"
Probe 'nothing (baseline)'

# The dock's watcher starts a read the moment Windows saves a switch. The
# same race without the dock: reads started 0 to 400 ms into a switch.
function Invoke-Racing([string]$Switch) {
    $setter = Start-Process -FilePath $helper -ArgumentList $Switch -PassThru
    $readers = foreach ($delay in 0, 50, 100, 200, 400) {
        Start-Sleep -Milliseconds $delay
        Start-Process -FilePath $helper -ArgumentList '--quiet-read' -PassThru
    }
    @($setter) + @($readers) | Wait-Process -Timeout 150 -ErrorAction SilentlyContinue
}
Invoke-Racing '--quiet-set on'
Invoke-Racing '--quiet-restore'
Probe 'reads racing a switch, no dock'

function Invoke-FreshSet([string]$Method, [string]$Profile) {
    $cs = Join-Path $PSScriptRoot 'Quiet.cs'
    Start-Process -FilePath pwsh -Wait -NoNewWindow -ArgumentList '-NoProfile', '-Command', "Add-Type -Path '$cs'; [KaleoCi.Quiet]::$Method('$Profile')"
}
Invoke-FreshSet 'Set' $Priority
Probe 'a new process switching, holding the object 5 s, then exiting'
Invoke-FreshSet 'SetAndDrop' $Off
Probe 'a new process switching, letting go at once, then exiting'

# The step that stalls: the dock runs and sees a switch, then quits. Its
# own log for the step and the helpers still running show what waits.
$at = Get-LogLength
$run = Start-Dock $dock
Start-Sleep -Seconds 3
$null = Invoke-Helper '--quiet-set on'
Start-Sleep -Seconds 3
Write-Host "  before quit, running: $(Get-Helpers)"
Stop-Dock $dock $run.Process
Write-Host "  just after quit, running: $(Get-Helpers)"
Start-Sleep -Seconds 6
Probe 'the dock seeing a switch, then quitting and putting it back'
(Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'quiet|stopped|quit' } | ForEach-Object { Write-Host "  dock log | $("$_".Trim())" }
$wlog = Join-Path $env:LOCALAPPDATA 'KaleoDock\logs\watchdog.log'
if (Test-Path $wlog) { Get-Content $wlog -Tail 4 | ForEach-Object { Write-Host "  watchdog log | $_" } }

Write-Host '::endgroup::'

[KaleoCi.Quiet]::Set($Off)
$text = ($report | ForEach-Object { "- $_" }) -join "`n"
"### Where the quiet-hours stall comes from`n`n$text`n" | Out-File -Append -FilePath $env:GITHUB_STEP_SUMMARY
