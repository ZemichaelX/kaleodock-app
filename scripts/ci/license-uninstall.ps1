# Uninstalling frees this PC's spot on its license, and the trial reminds
# of its end (KD-005), on a real Windows desktop against a stand-in for the
# site's license API on this machine (license-api.mjs). The real site is
# never asked. The measurement build takes the stand-in's address and public
# key from its environment; it is put in the installed app's place, so the
# real uninstaller runs it.
#   1. --release-license by itself: with no key nothing is asked; with one,
#      a single request with the key and the device ID and nothing else; no
#      answer, a refusal and no connection never fail it or hold it up.
#   2. Uninstall frees the spot and brings the taskbar back; a reinstall
#      takes the spot back by itself; an update asks nothing.
#   3. The reminder shows on day 5, once, and its button opens the license
#      window.
# The key, the token and the device ID must not be in the log.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$BenchDir,
    [Parameter(Mandatory)] [string]$OutDir
)
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
Add-Type -AssemblyName System.Drawing, System.Security
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

$script:failures = 0
function Assert([bool]$Condition, [string]$What) {
    if ($Condition) { Write-Host "  ok   $What" } else { Write-Host "  FAIL $What"; $script:failures++ }
}

$key = 'KD-2345-6789-ABCD-EFGH'
$oldToken = 'ci-old-token'
$dayMs = 86400000
$stateFile = Join-Path $script:DataDir 'license.json'
$copyFile = Join-Path $script:DataDir 'license.copy.json'
$bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
$folder = Join-Path $env:RUNNER_TEMP "license-api-$([guid]::NewGuid().ToString('N'))"
New-Item -ItemType Directory -Path $folder | Out-Null
$requests = Join-Path $folder 'requests.jsonl'

function Set-Mode([string]$Mode) {
    Set-Content -Path (Join-Path $folder 'mode.txt') -Value $Mode -NoNewline
    Remove-Item $requests -ErrorAction SilentlyContinue
}
function Get-Requests { if (Test-Path $requests) { @(Get-Content $requests | ConvertFrom-Json) } else { @() } }

function Write-State([hashtable]$State) {
    New-Item -ItemType Directory -Force -Path $script:DataDir | Out-Null
    # Plain is read once and written back protected.
    Set-Content -Path $stateFile -Value ($State | ConvertTo-Json -Compress) -NoNewline
}
function Read-State {
    $bytes = [IO.File]::ReadAllBytes($stateFile)
    $plain = [Security.Cryptography.ProtectedData]::Unprotect($bytes, $null, 'CurrentUser')
    return [Text.Encoding]::UTF8.GetString($plain) | ConvertFrom-Json
}
function Get-Started([double]$DaysAgo) { [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() - [long]($DaysAgo * $dayMs) }

function Assert-NothingPrivate([string]$Text, [string]$When) {
    $device = @(Get-Requests | ForEach-Object { $_.body.deviceId } | Where-Object { $_ }) | Select-Object -First 1
    foreach ($secret in @($key, $oldToken, $device) | Where-Object { $_ }) {
        if ($Text.Contains($secret)) { Assert $false "$When`: the log has the key, a token or the device ID"; return }
    }
    Assert $true "$When`: no key, token or device ID in the log"
}
function Assert-Requests([string[]]$Actions, [string]$When) {
    $asked = @(Get-Requests)
    $was = ($asked | ForEach-Object { $_.action }) -join ', '
    Assert ($was -eq ($Actions -join ', ')) "$When`: the site was asked to $($Actions -join ', then ') (was: $was)"
    foreach ($one in $asked) {
        $names = ($one.body.PSObject.Properties.Name | Sort-Object) -join ','
        Assert ($names -eq 'deviceId,key' -and $one.body.key -eq $key -and $one.body.deviceId -match '^[0-9a-f]{32}$') "$When`: $($one.action) holds the key and the device ID, nothing else"
    }
}

# The installed app is the measurement build from here on, until the next
# install puts the shipped one back.
function Install-Bench {
    Start-Process -FilePath $Installer -ArgumentList '/S' -Wait
    $script:dock = Find-InstalledDock
    Copy-Item $bench $script:dock -Force
}
function Invoke-Release {
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $run = Start-Process -FilePath $script:dock -ArgumentList '--release-license' -PassThru
    $null = $run.Handle
    if (-not $run.WaitForExit(30000)) { $run.Kill(); throw '--release-license never ended' }
    return [pscustomobject]@{ Code = $run.ExitCode; Ms = $sw.ElapsedMilliseconds }
}
function Invoke-Uninstall {
    $sw = [Diagnostics.Stopwatch]::StartNew()
    Start-Process -FilePath (Join-Path (Split-Path $script:dock) 'uninstall.exe') -ArgumentList '/S' -Wait
    Wait-Until -TimeoutMs 60000 -What 'the app to be gone' -Condition { -not (Test-Path $script:dock) } | Out-Null
    $ms = $sw.ElapsedMilliseconds
    Wait-Until -What 'the taskbar to be back' -Condition { (Test-TaskbarVisible) -and -not (Get-TaskbarAutoHide) } | Out-Null
    return $ms
}

$node = Start-Process node -ArgumentList "`"$PSScriptRoot\license-api.mjs`" `"$folder`"" -PassThru -NoNewWindow
$script:dock = $null
$run = $null
try {
    $ready = Join-Path $folder 'ready.json'
    Wait-Until -What 'the stand-in API' -Condition { (Test-Path $ready) -and (Get-Content $ready -Raw) } | Out-Null
    $api = Get-Content $ready -Raw | ConvertFrom-Json
    $address = "http://127.0.0.1:$($api.port)/"
    $env:KALEO_BENCH_LICENSE_API = $address
    $env:KALEO_BENCH_LICENSE_PUBLIC_KEY = $api.publicKey
    Install-Bench

    Write-Host '== --release-license with no key'
    Set-Mode 'ok'
    Write-State @{ trialStartedMs = (Get-Started 1) }
    $before = Get-Content $stateFile -Raw
    $done = Invoke-Release
    Assert ($done.Code -eq 0 -and $done.Ms -lt 3000) "it ends at once ($($done.Ms) ms, code $($done.Code))"
    Assert (@(Get-Requests).Count -eq 0) 'nothing was asked'
    Assert ((Get-Content $stateFile -Raw) -eq $before) 'the trial is as it was'
    Remove-Item $stateFile, $copyFile -ErrorAction SilentlyContinue
    $done = Invoke-Release
    Assert ($done.Code -eq 0 -and -not (Test-Path $stateFile)) 'with nothing saved, no trial is started'

    foreach ($case in @(
            @{ Mode = 'ok'; Freed = $true; Within = 4000 },
            @{ Mode = 'unavailable'; Freed = $false; Within = 4000 },
            @{ Mode = 'silent'; Freed = $false; Within = 7000 },
            @{ Mode = 'offline'; Freed = $false; Within = 7000 })) {
        $mode = $case.Mode
        Write-Host "== --release-license with a key, the site: $mode"
        Set-Mode $mode
        # Port 9 (discard): nothing listens there.
        $env:KALEO_BENCH_LICENSE_API = if ($mode -eq 'offline') { 'http://127.0.0.1:9/' } else { $address }
        $since = Get-LogLength
        Write-State @{ trialStartedMs = (Get-Started 8); key = $key; token = $oldToken; checkedMs = (Get-Started 0) }
        $done = Invoke-Release
        Assert ($done.Code -eq 0 -and $done.Ms -lt $case.Within) "$mode`: it ends with 0 in $($done.Ms) ms (under $($case.Within))"
        if ($mode -eq 'offline') { Assert (@(Get-Requests).Count -eq 0) 'offline: no request arrived' } else { Assert-Requests 'deactivate' $mode }
        $state = Read-State
        Assert ($state.key -eq $key -and $state.uninstalled -eq $true) "$mode`: the key stays for a reinstall, marked"
        Assert ([bool]($null -eq $state.token) -eq $case.Freed) "$mode`: the token is $(if ($case.Freed) { 'gone' } else { 'kept' })"
        Assert-NothingPrivate (Read-LogSince $since) $mode
    }
    $env:KALEO_BENCH_LICENSE_API = $address

    Write-Host '== a reinstall takes the spot back, with the trial over'
    Set-Mode 'ok'
    Write-State @{ trialStartedMs = (Get-Started 8); key = $key; uninstalled = $true }
    $since = Get-LogLength
    $run = Start-Dock $script:dock
    # The site is asked first: support may have taken this PC off the key.
    Assert-Requests 'validate', 'activate' 'reinstalled'
    $state = Read-State
    Assert ([bool]$state.token -and $state.uninstalled -eq $false) 'the dock starts, licensed again, with no key typed'
    Assert-NothingPrivate (Read-LogSince $since) 'reinstalled'

    Write-Host '== an update asks nothing'
    Stop-Dock $script:dock $run.Process
    $run = $null
    Set-Mode 'ok'
    # The old copy's uninstaller, if the installer runs it, runs this build.
    Install-Bench
    Assert (@(Get-Requests).Count -eq 0) 'installing over the top asked the site nothing'
    Assert (-not [string]::IsNullOrEmpty((Read-State).token)) 'the license is as it was'

    Write-Host '== uninstall while the dock runs'
    $run = Start-Dock $script:dock
    Set-Mode 'ok'
    $ms = Invoke-Uninstall
    $run = $null
    Assert-Requests 'deactivate' 'uninstall'
    $state = Read-State
    Assert ($state.key -eq $key -and -not $state.token -and $state.uninstalled -eq $true) "the spot is free and the key is kept ($ms ms)"

    Write-Host '== uninstall while the site never answers'
    Install-Bench
    $run = Start-Dock $script:dock
    Set-Mode 'silent'
    $slow = Invoke-Uninstall
    $run = $null
    Assert-Requests 'deactivate' 'silent uninstall'
    Assert ($slow -lt $ms + 8000) "it took $slow ms, against $ms ms with an answer"

    Write-Host '== reinstalled, and other PCs have every spot'
    Install-Bench
    Set-Mode 'full'
    Write-State @{ trialStartedMs = (Get-Started 8); key = $key; uninstalled = $true }
    $started = Start-Process -FilePath $script:dock -PassThru
    try {
        Wait-Until -TimeoutMs 30000 -What 'the license window' -Condition {
            $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock license')
            $hwnd -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($hwnd)
        } | Out-Null
        Assert (Test-TaskbarVisible) 'the taskbar stays and the license window says the key is on other PCs'
        Assert ((Read-State).key -eq $key) 'the key stays, for when a spot is free'
    } finally { Stop-Dock $script:dock $started }

    Write-Host '== the trial reminder on day 5'
    Set-Mode 'ok'
    Write-State @{ trialStartedMs = (Get-Started 4.5) }
    $since = Get-LogLength
    $run = Start-Dock $script:dock
    Wait-Until -TimeoutMs 90000 -What "the trial's reminder" -Condition { (Read-LogSince $since) -match "the trial's reminder shows day=5 days_left=2" } | Out-Null
    $script:button = $null
    Wait-Until -TimeoutMs 5000 -What 'its Enter license key button' -Condition {
        $toast = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock toast')
        if ($toast -eq [IntPtr]::Zero) { return $false }
        $named = New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::NameProperty, 'Enter license key')
        $script:button = [Windows.Automation.AutomationElement]::FromHandle($toast).FindFirst([Windows.Automation.TreeScope]::Descendants, $named)
        return $null -ne $script:button
    } | Out-Null
    # Risen and at rest.
    Start-Sleep -Milliseconds 700
    $at = $script:button.Current.BoundingRectangle
    $shot = Get-ScreenBitmap 0 0 (Get-DisplayResolution).Width (Get-DisplayResolution).Height
    $shot.Save((Join-Path $OutDir 'trial-day-5.png'))
    $shot.Dispose()
    Send-Click ([int]($at.X + $at.Width / 2)) ([int]($at.Y + $at.Height / 2))
    try {
        Wait-Until -TimeoutMs 10000 -What 'the license window' -Condition {
            $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock license')
            $hwnd -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($hwnd)
        } | Out-Null
        Assert $true 'Enter license key opens the license window'
    } catch { Assert $false 'Enter license key opens the license window' }
    Assert ((Read-State).remindedDay -eq 5) 'the day is remembered, so it shows once'
    Assert (@(Get-Requests).Count -eq 0) 'the trial asked the site nothing'
    Stop-Dock $script:dock $run.Process
    $run = $null
    $since = Get-LogLength
    $run = Start-Dock $script:dock
    Start-Sleep -Seconds 70
    Assert ((Read-LogSince $since) -notmatch "the trial's reminder") 'a second start on day 5 shows nothing'
} finally {
    if ($run -and -not $run.Process.HasExited) { Stop-Dock $script:dock $run.Process }
    if (-not $node.HasExited) { $node.Kill() }
    Remove-Item Env:\KALEO_BENCH_LICENSE_API, Env:\KALEO_BENCH_LICENSE_PUBLIC_KEY -ErrorAction SilentlyContinue
}
if ($script:failures) { throw "$($script:failures) check(s) failed" }
