# Shared helpers for the Kaleo Dock CI scripts on Windows. Dot-source this.
$ErrorActionPreference = 'Stop'
$script:DataDir = Join-Path $env:LOCALAPPDATA 'KaleoDock'
$script:LogFile = Join-Path $script:DataDir 'logs\kaleo.log'
# The Island stays over windows in every check but its own (KD-419): they
# judge its pointer, its look and its place where it stays, as it did when
# they were written. island-aside.ps1 takes this away and judges the rest;
# the scripts that measure idle and memory take it away too.
$env:KALEO_ISLAND = 'always'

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

# In one look: between two, the app may have renamed it.
function Get-LogLength {
    $log = [IO.FileInfo]$script:LogFile
    if ($log.Exists) { return $log.Length } else { return 0 }
}

# The text of $Path from byte $Offset on; nothing without the file. The log
# is shared with the app, which starts a new one at 1 MB by renaming the
# old. So the open shares deleting too: Windows refuses one that doesn't
# while a rename is under way (run 51727127596: "being used by another
# process", which ended the whole job), and a script that didn't share it
# would keep the app from renaming.
function Read-FileFrom([string]$Path, [long]$Offset) {
    try { $stream = [IO.File]::Open($Path, 'Open', 'Read', 'ReadWrite, Delete') }
    catch [IO.FileNotFoundException], [IO.DirectoryNotFoundException] { return '' }
    try {
        [void]$stream.Seek([Math]::Min($Offset, $stream.Length), 'Begin')
        return (New-Object IO.StreamReader($stream)).ReadToEnd()
    } finally { $stream.Dispose() }
}

# Log text written since byte $Offset. The app starts a new kaleo.log at
# 1 MB and the old one becomes kaleo.1.log: when the log is now shorter
# than $Offset, or not there yet, the text since is the old file's rest and
# all of the new.
function Read-LogSince([long]$Offset) {
    if ((Get-LogLength) -ge $Offset) { return Read-FileFrom $script:LogFile $Offset }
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
    $candidates = @(
        (Join-Path $env:LOCALAPPDATA 'Kaleo Dock\kaleo-dock.exe'),
        (Join-Path $env:LOCALAPPDATA 'Programs\Kaleo Dock\kaleo-dock.exe')
    )
    foreach ($path in $candidates) { if (Test-Path $path) { return $path } }
    $found = Get-ChildItem -Path $env:LOCALAPPDATA -Filter 'kaleo-dock.exe' -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($found) { return $found.FullName }
    throw 'Installed kaleo-dock.exe not found'
}

# Every silent install of every script. The installer's exit code and time
# are said each time, and it has to have ended with 0 and left the program.
# If not, what the machine knows of it is printed and the script fails: no
# second try, which would hide what a buyer's update may meet (two installs
# of 24 Dec 2026 left no program, and nothing said why). Returns the
# program's path.
function Install-Dock([string]$Installer, [string[]]$Arguments = @('/S')) {
    $began = Get-Date
    $clock = [Diagnostics.Stopwatch]::StartNew()
    # -Wait waits for what the installer started, too.
    $setup = Start-Process -FilePath $Installer -ArgumentList $Arguments -PassThru -Wait
    return Confirm-Install $setup $Installer $began $clock.ElapsedMilliseconds
}

# The same for an installer a script started itself and that has ended.
# $Process.Handle has to have been read while it ran: without that, the exit
# code reads as nothing.
function Confirm-Install($Process, [string]$Installer, [datetime]$Began, [long]$TookMs) {
    $code = $Process.ExitCode
    $says = if ($null -eq $code) { 'an exit code that could not be read' } else { 'exit code {0} (0x{0:x8})' -f $code }
    $dock = try { Find-InstalledDock } catch { $null }
    Write-Host ('KALEO_SETUP {0} ended after {1:N1} s with {2}; the program is {3}' -f (Split-Path -Leaf $Installer), ($TookMs / 1000), $says, $(if ($dock) { "there ($dock)" } else { 'NOT there' }))
    if ($dock -and $code -eq 0) { return $dock }
    Show-FailedInstall $Installer $Began
    if ($dock) { throw "The installer ended with $says" }
    throw "Installed kaleo-dock.exe not found: the installer ended after $([math]::Round($TookMs / 1000, 1)) s with $says"
}

# What the machine knows of an install that failed. Each part by itself, so
# one that can't be read takes none of the others with it, and none takes
# the place of the script's own verdict.
function Show-FailedInstall([string]$Installer, [datetime]$Began) {
    function Part([string]$Name, [scriptblock]$Look) {
        Write-Host "-- $Name"
        try {
            $lines = @(& $Look | ForEach-Object { "$_" } | Where-Object { $_.Trim() })
            if ($lines.Count) { $lines | ForEach-Object { Write-Host "   $_" } } else { Write-Host '   nothing' }
        } catch { Write-Host "   can't be read: $($_.Exception.Message)" }
    }
    function Events([string]$Log, [int]$Most, [datetime]$Since) {
        try { $found = @(Get-WinEvent -FilterHashtable @{ LogName = $Log; StartTime = $Since } -MaxEvents $Most -ErrorAction Stop) }
        catch { if ($_.FullyQualifiedErrorId -match 'NoMatchingEventsFound') { return } else { throw } }
        foreach ($one in $found) {
            $text = "$($one.Message)" -replace '\s+', ' '
            '{0:HH:mm:ss} {1} {2}: {3}' -f $one.TimeCreated, $one.ProviderName, $one.Id, $text.Substring(0, [Math]::Min(600, $text.Length))
        }
    }
    $folder = Join-Path $env:LOCALAPPDATA 'Kaleo Dock'
    Write-Host "== An install failed; it began at $($Began.ToString('HH:mm:ss')). What is known of it:"
    # Windows writes a crash down a moment after it.
    Start-Sleep -Seconds 4
    Part "the install folder, $folder" {
        if (-not (Test-Path $folder)) { return "it isn't there" }
        Get-ChildItem $folder -Recurse -Force | ForEach-Object { '{0} {1} bytes, {2:HH:mm:ss}' -f $_.Name, $_.Length, $_.LastWriteTime }
    }
    Part 'install.log' { $log = Join-Path $folder 'install.log'; if (Test-Path $log) { Get-Content $log } }
    Part 'the uninstall key' {
        $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Kaleo Dock'
        if (Test-Path $key) { $has = Get-ItemProperty $key; "written: $($has.DisplayName) $($has.DisplayVersion), $($has.InstallLocation)" } else { "not written" }
    }
    Part 'installers and Kaleo programs running' {
        $name = [regex]::Escape((Split-Path -Leaf $Installer))
        Get-CimInstance Win32_Process |
            Where-Object { $_.Name -match "^($name|kaleo-.*|Un(_[A-Z])?\.exe|MicrosoftEdge(Webview2Setup|Update.*)\.exe|msiexec\.exe|WerFault\.exe)$" } |
            ForEach-Object { "$($_.Name) $($_.ProcessId) $($_.CommandLine)" }
    }
    Part 'what installers left in the temp folder' {
        Get-ChildItem $env:TEMP -Directory -Force | Where-Object { $_.Name -like 'ns*.tmp' -and $_.LastWriteTime -ge $Began.AddSeconds(-1) } |
            ForEach-Object { "$($_.Name): $((Get-ChildItem $_.FullName -Force | ForEach-Object Name) -join ', ')" }
    }
    Part 'the installer itself' { $file = Get-Item $Installer; "$($file.Name) $($file.Length) bytes, SHA-256 $((Get-FileHash $Installer -Algorithm SHA256).Hash)" }
    Part 'WebView2 (the installer fetches it when no version is noted)' {
        foreach ($root in 'HKLM:\SOFTWARE\WOW6432Node', 'HKCU:\SOFTWARE') {
            "$root $((Get-ItemProperty "$root\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" -ErrorAction SilentlyContinue).pv)"
        }
    }
    Part 'free disk' { Get-PSDrive -PSProvider FileSystem | Where-Object { $null -ne $_.Free } | ForEach-Object { '{0}: {1:N1} GB' -f $_.Name, ($_.Free / 1GB) } }
    Part 'Windows'' Application log since then' { Events 'Application' 25 $Began.AddSeconds(-1) }
    Part 'Defender, the last 10 minutes' { Events 'Microsoft-Windows-Windows Defender/Operational' 10 $Began.AddMinutes(-10) }
    Part 'AppLocker, the last 10 minutes' { Events 'Microsoft-Windows-AppLocker/EXE and DLL' 10 $Began.AddMinutes(-10) }
    Part 'Code integrity (Smart App Control), the last 10 minutes' { Events 'Microsoft-Windows-CodeIntegrity/Operational' 10 $Began.AddMinutes(-10) }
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
