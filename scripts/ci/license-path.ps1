# The license path against a stand-in for the site (KD-017): a saved key
# whose 30-day token ran out, with the trial long over, is checked with
# the site and never taken for "the trial ended". Runs the bench build,
# told to trust the stand-in's test key and to ask it, not kaleodock.com.
#
# Cases, each from a fresh license.json written as the app would have it
# after 31 days offline:
#   1. the site answers: the dock starts by itself, with no window;
#      the new token is kept, so a second start with the site gone starts
#      the dock straight away
#   2. offline: the dock stays off and the taskbar stays on screen; the
#      key is asked for again, and the dock starts by itself once the site
#      answers
#   3. the site says this PC isn't on the key: it is activated again
#   4. the site says revoked: only then is the key gone
param(
    [Parameter(Mandatory)] [string]$BenchDir,
    [Parameter(Mandatory)] [string]$Server,
    [Parameter(Mandatory)] [string]$OutDir
)
. (Join-Path $PSScriptRoot 'Kaleo.ps1')
New-Item -ItemType Directory -Force $OutDir | Out-Null
$exe = Join-Path $BenchDir 'kaleo-dock-bench.exe'
$port = 48123
$answers = Join-Path $OutDir 'answer.txt'
$serverLog = Join-Path $OutDir 'server.log'
$license = Join-Path $script:DataDir 'license.json'
$guid = (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Cryptography').MachineGuid

$env:KALEO_BENCH_LICENSE_PUBLIC_KEY = (& $Server public-key).Trim()
$env:KALEO_BENCH_LICENSE_API = "http://127.0.0.1:$port/api/license/"

# The screen check from the safety job, when this branch has it.
$seenSource = Join-Path $PSScriptRoot 'TaskbarSeen.cs'
$seenExe = Join-Path $OutDir 'taskbar-seen.exe'
if (Test-Path $seenSource) {
    & (Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe') /nologo /target:exe "/out:$seenExe" $seenSource | Out-Host
}
function Assert-TaskbarSeen([string]$When) {
    if (-not (Test-Path $seenExe)) { Write-Host "taskbar-seen not built here; skipped ($When)"; return }
    $said = ''
    $clock = [Diagnostics.Stopwatch]::StartNew()
    do {
        $said = & $seenExe
        if ($LASTEXITCODE -eq 0) { Write-Host "taskbar $When : $said"; return }
        Start-Sleep -Milliseconds 250
    } while ($clock.ElapsedMilliseconds -lt 10000)
    throw "the taskbar is not on screen $When : $said"
}

$script:serverProc = $null
function Start-Site([string]$Answer) {
    Set-Content -Path $answers -Value $Answer -NoNewline
    if ($script:serverProc -and -not $script:serverProc.HasExited) { return }
    $script:serverProc = Start-Process -FilePath $Server -ArgumentList 'serve', $port, $answers `
        -RedirectStandardOutput $serverLog -RedirectStandardError (Join-Path $OutDir 'server.err') -PassThru -NoNewWindow
    Wait-Until -TimeoutMs 10000 -What 'the stand-in listening' -Condition {
        (Test-Path $serverLog) -and ((Get-Content $serverLog -Raw) -match 'listening')
    } | Out-Null
}
function Stop-Site {
    if ($script:serverProc -and -not $script:serverProc.HasExited) { Stop-Process -Id $script:serverProc.Id -Force }
    $script:serverProc = $null
}
function Get-SiteLog { if (Test-Path $serverLog) { Get-Content $serverLog -Raw } else { '' } }

function Get-Docks { @(Get-Process -Name 'kaleo-dock-bench' -ErrorAction SilentlyContinue) }
function Stop-All {
    if ((Get-Docks).Count -gt 0) {
        Start-Process -FilePath $exe -ArgumentList '--quit' -Wait -NoNewWindow
        try { Wait-Until -TimeoutMs 15000 -What 'every copy quit' -Condition { (Get-Docks).Count -eq 0 } | Out-Null }
        catch { Get-Docks | Stop-Process -Force }
    }
}
function Write-Stale {
    Stop-All
    Remove-Item $license -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Force $script:DataDir | Out-Null
    & $Server stale $guid $license
    if ($LASTEXITCODE -ne 0) { throw 'the stale license.json was not written' }
}
function Start-Bench {
    $script:offset = Get-LogLength
    Start-Process -FilePath $exe | Out-Null
}
function Get-Since { Read-LogSince $script:offset }
function Assert-NeverEnded {
    $log = Get-Since
    if ($log -match 'trial is over') { throw "the saved key was taken for the trial's end" }
}

$results = New-Object System.Collections.ArrayList
function Invoke-Case([string]$Name, [scriptblock]$Body) {
    Write-Host "== $Name"
    try {
        & $Body
        [void]$results.Add([pscustomobject]@{ Case = $Name; Result = 'PASS'; Detail = '' })
    } catch {
        [void]$results.Add([pscustomobject]@{ Case = $Name; Result = 'FAIL'; Detail = "$_" })
        Write-Host "::error::FAIL $Name : $_"
        Write-Host '-- app log since the case began --'
        Write-Host (Get-Since)
    } finally {
        Stop-All
        Stop-Site
        Write-Host '-- site requests --'
        Write-Host (Get-SiteLog)
        Remove-Item $serverLog -ErrorAction SilentlyContinue
        Assert-TaskbarSeen 'after the case'
    }
}

Invoke-Case '1. The site answers: the dock starts by itself, and the new token is kept' {
    Write-Stale
    Start-Site 'token'
    Start-Bench
    Wait-Until -TimeoutMs 45000 -What 'the dock started after the key checked out' -Condition { (Get-Since) -match 'dock_visible_ms=' } | Out-Null
    $log = Get-Since
    if ($log -notmatch "token can't be used") { throw 'the expired token was not noticed' }
    if ($log -notmatch 'site confirmed the key') { throw 'the dock started without the key being confirmed' }
    if ((Get-SiteLog) -notmatch 'validate token') { throw 'the site was not asked' }
    Assert-NeverEnded
    Stop-All
    Stop-Site
    Start-Bench
    Wait-Until -TimeoutMs 30000 -What 'the dock started on the kept token, the site gone' -Condition { (Get-Since) -match 'dock_visible_ms=' } | Out-Null
    if ((Get-Since) -match "token can't be used") { throw 'the new token was not kept' }
}

Invoke-Case '2. Offline: the dock stays off, the taskbar stays, and the dock starts once the site answers' {
    Write-Stale
    Start-Bench
    Wait-Until -TimeoutMs 30000 -What 'the expired token noticed' -Condition { (Get-Since) -match "token can't be used" } | Out-Null
    Start-Sleep -Seconds 8
    if ((Get-Since) -match 'dock_visible_ms=') { throw 'the dock started with no license confirmed' }
    Assert-TaskbarSeen 'while the key waits for the site'
    Assert-NeverEnded
    if (-not (Test-Path $license)) { throw 'the key was dropped while offline' }
    Start-Site 'token'
    Wait-Until -TimeoutMs 60000 -What 'the dock started once the site answered' -Condition { (Get-Since) -match 'dock_visible_ms=' } | Out-Null
    Assert-NeverEnded
}

Invoke-Case '3. This PC is not on the key any more: it is activated again' {
    Write-Stale
    Start-Site 'reactivate'
    Start-Bench
    Wait-Until -TimeoutMs 45000 -What 'the dock started after activating again' -Condition { (Get-Since) -match 'dock_visible_ms=' } | Out-Null
    $site = Get-SiteLog
    if ($site -notmatch 'validate not_activated' -or $site -notmatch 'activate token') { throw "the key was not activated again: $site" }
    Assert-NeverEnded
}

Invoke-Case '4. Revoked: only then is the key gone, and the dock stays off' {
    Write-Stale
    Start-Site 'revoked'
    Start-Bench
    Wait-Until -TimeoutMs 30000 -What 'the key turned off' -Condition { (Get-Since) -match 'turned the key off' } | Out-Null
    Start-Sleep -Seconds 3
    if ((Get-Since) -match 'dock_visible_ms=') { throw 'the dock started on a revoked key' }
    Assert-TaskbarSeen 'after the key was revoked'
}

Remove-Item Env:\KALEO_BENCH_LICENSE_PUBLIC_KEY, Env:\KALEO_BENCH_LICENSE_API -ErrorAction SilentlyContinue
$table = ($results | ForEach-Object { "| $($_.Case) | $($_.Result) | $($_.Detail) |" }) -join "`n"
"### License path (stand-in site)`n`n| Case | Result | Detail |`n|---|---|---|`n$table`n" | Out-File -Append $env:GITHUB_STEP_SUMMARY
$results | Format-Table -AutoSize | Out-Host
if (@($results | Where-Object Result -ne 'PASS').Count -gt 0) { exit 1 }
