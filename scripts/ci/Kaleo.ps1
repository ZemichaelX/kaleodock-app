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

# The text of $Path from byte $Offset on (the log is shared with the app).
function Read-FileFrom([string]$Path, [long]$Offset) {
    if (-not (Test-Path $Path)) { return '' }
    $stream = [IO.File]::Open($Path, 'Open', 'Read', 'ReadWrite')
    try {
        [void]$stream.Seek([Math]::Min($Offset, $stream.Length), 'Begin')
        return (New-Object IO.StreamReader($stream)).ReadToEnd()
    } finally { $stream.Dispose() }
}

# Log text written since byte $Offset. The app starts a new kaleo.log at
# 1 MB and the old one becomes kaleo.1.log: when the log is now shorter
# than $Offset, the text since is the old file's rest and all of the new.
function Read-LogSince([long]$Offset) {
    if (-not (Test-Path $script:LogFile)) { return '' }
    if ((Get-Item $script:LogFile).Length -ge $Offset) { return Read-FileFrom $script:LogFile $Offset }
    $rotated = Join-Path (Split-Path $script:LogFile) 'kaleo.1.log'
    return (Read-FileFrom $rotated $Offset) + (Read-FileFrom $script:LogFile 0)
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
    # A process object only keeps its exit code if its handle was opened
    # while the process ran; without this, ExitCode reads as nothing.
    $null = $Process.Handle
    Start-Process -FilePath $Exe -ArgumentList '--quit' -Wait -NoNewWindow
    Wait-Until -TimeoutMs 15000 -What 'dock exit' -Condition { $Process.HasExited } | Out-Null
    # A Quit ends with 0. Anything else is an exception during the exit
    # (once 0xe0464645 from dcomp.dll), which the watchdog takes for a crash.
    $code = $Process.ExitCode
    if ($null -eq $code) { throw "Quit: the dock's exit code could not be read" }
    if ($code -ne 0) { throw ('Quit ended the dock with 0x{0:x8}, not 0' -f $code) }
}

function Get-WatchdogProcesses { @(Get-Process -Name 'kaleo-watchdog' -ErrorAction SilentlyContinue) }

# The long-lived watcher only: `kaleo-watchdog --spawn` is a launcher that
# lives a few milliseconds and must not be mistaken for it.
function Get-Watchers {
    @(Get-CimInstance Win32_Process -Filter "Name = 'kaleo-watchdog.exe'" |
        Where-Object CommandLine -match '--watch ')
}

# The installer warms the WebView2 profile (kaleo-dock --warm-up); one that
# runs elevated has it done as the user. Where that can't be, it leaves one
# line in install.log beside the program and the first start warms up
# instead (src-tauri/nsis/hooks.nsh). Whether the install just made left
# that line.
function Test-WarmUpSkipped([string]$Dock) {
    $log = Join-Path (Split-Path $Dock) 'install.log'
    return (Test-Path $log) -and ("$(Get-Content $log -Raw)" -match 'warm-up skipped: the installer is elevated')
}

# The installer's warm-up, run by hand and waited for, where the installer
# could not run it (an older build's installer never does when elevated, as
# every program is on a runner with Windows' account control off). So a
# first start measured after it is the one an ordinary install gives.
# Returns who warmed the profile.
function Invoke-WarmUpIfSkipped([string]$Dock) {
    if (-not (Test-WarmUpSkipped $Dock)) { return 'the installer' }
    Start-Process -FilePath $Dock -ArgumentList '--warm-up' -Wait
    return "the same warm-up run by hand, because the installer, elevated on this runner, did not run it"
}

function Find-InstalledDock {
    # The silent installer can hand its work to a copy of itself and end
    # first, so the files may land a moment after Start-Process -Wait
    # returns (run 51596017160): look for up to 30 s.
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ($true) {
        $found = Find-InstalledDockNow
        if ($found -or $clock.ElapsedMilliseconds -ge 30000) { break }
        Start-Sleep -Milliseconds 500
    }
    if ($found) {
        if ($clock.ElapsedMilliseconds -ge 1000) { Write-Host "the installed dock was there after $($clock.ElapsedMilliseconds) ms" }
        return $found
    }
    $installers = @(Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -match '^(setup|Kaleo Dock.*setup|Un_|Au_)' } | ForEach-Object { "$($_.ProcessName) $($_.Id)" })
    throw "Installed kaleo-dock.exe not found after 30 s (installer processes still running: $(if ($installers) { $installers -join ', ' } else { 'none' }))"
}

function Find-InstalledDockNow {
    $candidates = @(
        (Join-Path $env:LOCALAPPDATA 'Kaleo Dock\kaleo-dock.exe'),
        (Join-Path $env:LOCALAPPDATA 'Programs\Kaleo Dock\kaleo-dock.exe')
    )
    foreach ($path in $candidates) { if (Test-Path $path) { return $path } }
    $found = Get-ChildItem -Path $env:LOCALAPPDATA -Filter 'kaleo-dock.exe' -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($found) { return $found.FullName }
    return $null
}

# The clean-up after a script's cases: every dock still running is asked to
# quit. A process can end between being listed and being read, and then has
# no path; its path is read once, and an error here is written down, never
# thrown, so it can't take the place of the script's verdict.
function Stop-LeftDocks([string[]]$Names = @('kaleo-dock', 'kaleo-dock-bench')) {
    foreach ($left in @(Get-Process -Name $Names -ErrorAction SilentlyContinue)) {
        try {
            $path = $left.Path
            if ($path) { Start-Process -FilePath $path -ArgumentList '--quit' -Wait -ErrorAction Stop }
        } catch { Write-Host "clean-up: a dock ending on its own ($($_.Exception.Message))" }
    }
}
