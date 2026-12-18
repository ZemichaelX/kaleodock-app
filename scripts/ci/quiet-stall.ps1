# Which action makes Windows' quiet-hours server keep new processes waiting
# for about 90 s? In the quiet job, every start of the dock after the crash
# case waits that long for its first answer, for about twelve minutes,
# though the dock no longer calls the object itself and this script's own
# (older) process is answered at once.
#
# Each step below is followed by a call from a brand-new process (the
# watchdog's `--quiet-read` helper), at once and again 10 and 30 s later.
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
    foreach ($wait in 0, 10, 30) {
        if ($wait) { Start-Sleep -Seconds $(if ($wait -eq 10) { 10 } else { 20 }) }
        $call = Measure-Fresh
        $timer = [Diagnostics.Stopwatch]::StartNew(); $null = [KaleoCi.Quiet]::Get(); $hostMs = $timer.ElapsedMilliseconds
        $line = "after ${After}, +${wait} s: a new process $($call.Ms) ms, this script $hostMs ms ($($call.Answer))"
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

[KaleoCi.Quiet]::Set($Alarms); Start-Sleep -Seconds 1; [KaleoCi.Quiet]::Set($Off)
Probe 'this script switching alarms-only and back'

$run = Start-Dock $dock
Start-Sleep -Seconds 3
Stop-Dock $dock $run.Process
Start-Sleep -Seconds 6
Probe 'the dock started and quit'

$run = Start-Dock $dock
Start-Sleep -Seconds 3
Stop-Process -Id $run.Process.Id -Force
Start-Sleep -Seconds 6
Probe 'the dock started and killed'

$run = Start-Process -FilePath "$env:WINDIR\System32\notepad.exe" -PassThru
Start-Sleep -Seconds 3
Stop-Process -Id $run.Id -Force
Start-Sleep -Seconds 6
Probe 'Notepad started and killed'
Write-Host '::endgroup::'

[KaleoCi.Quiet]::Set($Off)
$text = ($report | ForEach-Object { "- $_" }) -join "`n"
"### Where the quiet-hours stall comes from`n`n$text`n" | Out-File -Append -FilePath $env:GITHUB_STEP_SUMMARY
