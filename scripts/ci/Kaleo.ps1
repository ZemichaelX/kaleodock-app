# Shared helpers for the Kaleo Dock CI scripts on Windows. Dot-source this.
$ErrorActionPreference = 'Stop'
$script:DataDir = Join-Path $env:LOCALAPPDATA 'KaleoDock'
$script:LogFile = Join-Path $script:DataDir 'logs\kaleo.log'

function Wait-Until([scriptblock]$Condition, [int]$TimeoutMs = 15000, [string]$What = 'condition') {
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt $TimeoutMs) {
        if (& $Condition) { return $true }
        Start-Sleep -Milliseconds 100
    }
    throw "Timed out after $TimeoutMs ms waiting for: $What"
}

function Get-TaskbarStatus([string]$Watchdog) {
    $out = New-TemporaryFile
    Start-Process -FilePath $Watchdog -ArgumentList '--status' -Wait -NoNewWindow -RedirectStandardOutput $out
    $json = Get-Content $out -Raw
    Remove-Item $out
    return $json | ConvertFrom-Json
}

function Get-LogLength {
    if (Test-Path $script:LogFile) { return (Get-Item $script:LogFile).Length } else { return 0 }
}

# Log text written since byte $Offset (the log is shared with the app).
function Read-LogSince([long]$Offset) {
    if (-not (Test-Path $script:LogFile)) { return '' }
    $stream = [IO.File]::Open($script:LogFile, 'Open', 'Read', 'ReadWrite')
    try {
        [void]$stream.Seek([Math]::Min($Offset, $stream.Length), 'Begin')
        return (New-Object IO.StreamReader($stream)).ReadToEnd()
    } finally { $stream.Dispose() }
}

# Starts the dock and waits for its "dock visible" log line. Returns the
# process, the startup time the app logged, and the wall-clock time.
function Start-Dock([string]$Exe, [string]$Bench = '') {
    $offset = Get-LogLength
    $env:KALEO_BENCH = $Bench
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $proc = Start-Process -FilePath $Exe -PassThru
    $appMs = $null
    Wait-Until -TimeoutMs 30000 -What 'dock visible log line' -Condition {
        if ((Read-LogSince $offset) -match 'dock_visible_ms=(\d+)') { $script:appMsFound = [int]$Matches[1]; return $true }
        return $false
    } | Out-Null
    $wallMs = $sw.ElapsedMilliseconds
    Remove-Item Env:\KALEO_BENCH -ErrorAction SilentlyContinue
    return [pscustomobject]@{ Process = $proc; AppMs = $script:appMsFound; WallMs = $wallMs }
}

function Stop-Dock([string]$Exe, $Process) {
    Start-Process -FilePath $Exe -ArgumentList '--quit' -Wait -NoNewWindow
    Wait-Until -TimeoutMs 15000 -What 'dock exit' -Condition { $Process.HasExited } | Out-Null
    Wait-WebViewsGone
}

# The dock's web view processes (WebView2) outlive it for a moment. Windows'
# notification service tells them about every Do Not Disturb change, and a
# change made while they shut down stalls it for minutes for every new
# caller, so the scripts wait for them before switching Do Not Disturb.
function Get-DockWebViews {
    @(Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe'" -ErrorAction SilentlyContinue |
        Where-Object { $_.CommandLine -match 'kaleo' })
}
function Wait-WebViewsGone([int]$TimeoutMs = 15000) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    while ((Get-DockWebViews).Count -gt 0 -and $timer.ElapsedMilliseconds -lt $TimeoutMs) { Start-Sleep -Milliseconds 100 }
}

function Get-WatchdogProcesses { @(Get-Process -Name 'kaleo-watchdog' -ErrorAction SilentlyContinue) }

# The long-lived watcher only: `kaleo-watchdog --spawn` is a launcher that
# lives a few milliseconds and must not be mistaken for it.
function Get-Watchers {
    @(Get-CimInstance Win32_Process -Filter "Name = 'kaleo-watchdog.exe'" |
        Where-Object CommandLine -match '--watch ')
}

function Find-InstalledDock {
    $candidates = @(
        (Join-Path $env:LOCALAPPDATA 'Kaleo Dock\kaleo-dock.exe'),
        (Join-Path $env:LOCALAPPDATA 'Programs\Kaleo Dock\kaleo-dock.exe')
    )
    foreach ($path in $candidates) { if (Test-Path $path) { return $path } }
    $found = Get-ChildItem -Path $env:LOCALAPPDATA -Filter 'kaleo-dock.exe' -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($found) { return $found.FullName }
    throw 'Installed kaleo-dock.exe not found'
}
