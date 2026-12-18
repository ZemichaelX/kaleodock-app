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
# Run 3: helpers that are never cut off did not help. What both stalls
# share is a change made while the dock's web views (WebView2) shut down:
# the dock put it back at the very end of its exit, the watchdog right
# after a kill. Windows' notification service tells listeners about every
# change. The dock now puts it back at the exit request, before the web
# views close, and the watchdog waits for them; the last step here makes a
# change during a quit on purpose, to confirm the cause.
# A slow answer marks the step; the script then times how long the stall
# lasts before going on. Reports only: it never fails the job.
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

$report = [Collections.Generic.List[string]]::new()
function Probe([string]$After) {
    $slow = $false
    $waited = 0
    foreach ($wait in 0, 10, 30, 60) {
        if ($wait) { Start-Sleep -Seconds ($wait - $waited); $waited = $wait }
        $cpu = Get-WpnCpu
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
    while ($since.Elapsed.TotalMinutes -lt 16) {
        Start-Sleep -Seconds 20
        $call = Measure-Fresh
        if ($call.Ms -le 1000) {
            $line = "after ${After}: new processes answered at once again $([int]$since.Elapsed.TotalSeconds) s later"
            Write-Host "  $line"; $report.Add($line)
            return
        }
    }
    $report.Add("after ${After}: still slow 16 min later")
}

Write-Host "::group::Where the quiet-hours stall comes from"
Probe 'nothing (baseline)'

[KaleoCi.Quiet]::Set($Priority); Start-Sleep -Seconds 1; [KaleoCi.Quiet]::Set($Off)
Probe 'this script switching priority-only and back'

$null = Invoke-Helper '--quiet-set on'
Start-Sleep -Seconds 1
$null = Invoke-Helper '--quiet-restore'
Probe "the helper switching on, then putting back"

# As in the Quit case: the script polls Windows' setting while it waits.
$null = Invoke-Helper '--quiet-set on'
for ($i = 0; $i -lt 40; $i++) { $null = [KaleoCi.Quiet]::Get(); Start-Sleep -Milliseconds 50 }
$null = Invoke-Helper '--quiet-restore'
for ($i = 0; $i -lt 40; $i++) { $null = [KaleoCi.Quiet]::Get(); Start-Sleep -Milliseconds 50 }
Probe 'the helper switching and putting back while this script polls'

# On quit, the dock's own put-back and the watchdog's can overlap.
$null = Invoke-Helper '--quiet-set on'
$both = 1, 2 | ForEach-Object { Start-Process -FilePath $helper -ArgumentList '--quiet-restore' -PassThru }
$both | Wait-Process -Timeout 150 -ErrorAction SilentlyContinue
Probe 'two put-backs at once'

# The Quit case without the clicks: the dock runs and sees the switch
# (its watcher reads it), then quits and puts it back.
$run = Start-Dock $dock
Start-Sleep -Seconds 3
$null = Invoke-Helper '--quiet-set on'
Start-Sleep -Seconds 3
Stop-Dock $dock $run.Process
Start-Sleep -Seconds 6
Probe 'the dock seeing a switch, then quitting and putting it back'

# The cause on purpose: a switch while the dock's web views shut down.
$run = Start-Dock $dock
Start-Sleep -Seconds 3
Start-Process -FilePath $dock -ArgumentList '--quit'
Wait-Until -TimeoutMs 15000 -What 'dock exit' -Condition { $run.Process.HasExited } | Out-Null
Write-Host "  web view processes still up at the switch: $((Get-DockWebViews).Count)"
$null = Invoke-Helper '--quiet-set on'
Wait-WebViewsGone
$null = Invoke-Helper '--quiet-set off'
Probe 'a switch made while the dock''s web views shut down'

Write-Host '::endgroup::'


[KaleoCi.Quiet]::Set($Off)
$text = ($report | ForEach-Object { "- $_" }) -join "`n"
"### Where the quiet-hours stall comes from`n`n$text`n" | Out-File -Append -FilePath $env:GITHUB_STEP_SUMMARY
