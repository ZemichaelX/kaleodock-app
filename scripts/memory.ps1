# Kaleo Dock memory, as Task Manager shows it.
#
# Run on the PC that uses Kaleo Dock, in the PowerShell that comes with
# Windows (no setup, no admin):
#
#   powershell -ExecutionPolicy Bypass -File .\memory.ps1
#
# It restarts Kaleo Dock (a normal quit: the taskbar comes back for a
# moment), reads memory 45 seconds after the start and again 10 minutes
# after it, then prints one line to paste back. Use the PC as usual while
# it waits. It only reads memory figures on this PC and sends nothing.
#
# With -Steps it reads memory step by step instead: it says what to click,
# reads every process after it, and again once the dock was left alone for
# a minute, and once more after the pointer has been on the dock and away
# (Kaleo Dock gives memory back 10 s after that), twice over. About 6
# minutes. It ends with one line, too.
#
#   powershell -ExecutionPolicy Bypass -File .\memory.ps1 -Steps
#
# With -Rest it answers another question: does memory rise again while
# nobody touches the PC, in which process, and does it stop? It leaves the
# dock as it runs now, asks you to use it for a minute and to press Enter,
# and then reads every process once a minute for 30 minutes. About 35
# minutes, with nobody at the PC. Until it ends it asks Windows not to
# sleep or turn the screen off, as a film player does. The result is text
# to paste back; it is also written beside this file, as
# kaleo-memory-rest.txt.
#
#   powershell -ExecutionPolicy Bypass -File .\memory.ps1 -Rest
#
# What it prints of Kaleo Dock is roles, counts, numbers and which kinds of
# widget are out (cpu, weather): no window title, app name or song, and
# nothing of what a widget shows. From the dock's log it takes only how
# many lines each of its parts wrote, never what they say.
#
# "Memory" is Task Manager's Memory column (private working set), summed
# over every Kaleo process: the dock, the watchdog and every WebView2
# process the dock started. "Commit" is the memory those processes have
# reserved, for reference.

param(
    [int]$StartAfter = 45,
    [int]$EndAfter = 600,
    # Read step by step, and say what to click.
    [switch]$Steps,
    # Seconds the dock is left alone before its reading, with -Steps.
    [int]$AloneFor = 60,
    # Seconds after the pointer has left the dock, with -Steps.
    [int]$SweptFor = 20,
    # Read once a minute while nobody touches the PC.
    [switch]$Rest,
    # Minutes it is left alone, with -Rest.
    [int]$RestFor = 30,
    # With -Rest: ask nothing and start at once, for a machine with nobody
    # at it.
    [switch]$NoQuestions,
    # The dock to measure. By default the installed one.
    [string]$Exe = ''
)

$ErrorActionPreference = 'Stop'

function Find-Dock {
    $running = Get-Process -Name 'kaleo-dock' -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($running -and $running.Path) { return $running.Path }
    $candidates = @(
        (Join-Path $env:LOCALAPPDATA 'Kaleo Dock\kaleo-dock.exe'),
        (Join-Path $env:LOCALAPPDATA 'Programs\Kaleo Dock\kaleo-dock.exe')
    )
    foreach ($path in $candidates) { if (Test-Path $path) { return $path } }
    throw 'Kaleo Dock is not installed for this user (kaleo-dock.exe not found).'
}

# The dock, its WebView2 processes, and the watchdog (started detached).
# An app opened from the dock is started by it too and isn't Kaleo's, nor
# is a web view of that app's own: so the way down goes only from one
# WebView2 process to the next. Windows gives an ended process's number to a
# later one, so a parent has to be older than its child.
function Get-KaleoProcesses([int]$RootId) {
    $all = @(Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, Name, CommandLine, CreationDate, SessionId)
    $started = @{}
    foreach ($p in $all) { $started[[int]$p.ProcessId] = $p.CreationDate }
    # Another account signed in on this PC has a dock of its own.
    $session = ($all | Where-Object { [int]$_.ProcessId -eq $RootId } | Select-Object -First 1).SessionId
    $ids = New-Object 'System.Collections.Generic.HashSet[int]'
    [void]$ids.Add($RootId)
    do {
        $count = $ids.Count
        foreach ($p in $all) {
            $parent = [int]$p.ParentProcessId
            if ($p.Name -eq 'msedgewebview2.exe' -and $ids.Contains($parent) -and $started[$parent] -le $p.CreationDate) { [void]$ids.Add([int]$p.ProcessId) }
        }
    } while ($ids.Count -ne $count)
    foreach ($p in $all) { if ($p.Name -eq 'kaleo-watchdog.exe' -and $p.SessionId -eq $session) { [void]$ids.Add([int]$p.ProcessId) } }
    return @($all | Where-Object { $ids.Contains([int]$_.ProcessId) })
}

function Get-Role($p) {
    if ($p.Name -ne 'msedgewebview2.exe') { return ($p.Name -replace '\.exe$', '') }
    if ($p.CommandLine -match '--type=([\w-]+)') { return $Matches[1] }
    return 'browser'
}

function Get-Sample([string]$When, [int]$RootId) {
    $private = @{}
    foreach ($row in Get-CimInstance Win32_PerfFormattedData_PerfProc_Process) {
        $private[[int]$row.IDProcess] = [double]$row.WorkingSetPrivate
    }
    $rows = foreach ($p in Get-KaleoProcesses $RootId) {
        $proc = Get-Process -Id $p.ProcessId -ErrorAction SilentlyContinue
        if (-not $proc) { continue }
        [pscustomobject]@{
            Role = Get-Role $p
            MemoryMB = [math]::Round($private[[int]$p.ProcessId] / 1MB, 1)
            CommitMB = [math]::Round($proc.PrivateMemorySize64 / 1MB, 1)
        }
    }
    $rows = @($rows)
    return [pscustomobject]@{
        When = $When
        Rows = $rows
        MemoryMB = [math]::Round(($rows | Measure-Object MemoryMB -Sum).Sum, 1)
        CommitMB = [math]::Round(($rows | Measure-Object CommitMB -Sum).Sum, 1)
    }
}

# Memory by role, largest first: "gpu-process 41.2, renderer 30.1 (x3)".
function Format-Roles($Sample, [string]$Field = 'MemoryMB') {
    $parts = foreach ($group in $Sample.Rows | Group-Object Role) {
        $sum = [math]::Round(($group.Group | Measure-Object $Field -Sum).Sum, 1)
        $label = if ($group.Count -gt 1) { "$($group.Name) $sum (x$($group.Count))" } else { "$($group.Name) $sum" }
        [pscustomobject]@{ Sum = $sum; Label = $label }
    }
    return (($parts | Sort-Object Sum -Descending | ForEach-Object { $_.Label }) -join ', ')
}

function Wait-For([datetime]$At, [string]$For, [string]$Meanwhile = 'Use the PC as usual.') {
    while ((Get-Date) -lt $At) {
        $left = [int]($At - (Get-Date)).TotalSeconds
        Write-Progress -Activity 'Kaleo Dock memory' -Status "$For in $left s. $Meanwhile" -SecondsRemaining $left
        Start-Sleep -Seconds ([math]::Min(5, [math]::Max(1, $left)))
    }
    Write-Progress -Activity 'Kaleo Dock memory' -Completed
}

# Every screen's size in pixels, and how much Windows enlarges things.
function Get-Screens {
    $sizes = @(Get-CimInstance Win32_VideoController | Where-Object { $_.CurrentHorizontalResolution } |
            ForEach-Object { "$($_.CurrentHorizontalResolution)x$($_.CurrentVerticalResolution)" }) -join ' + '
    $dpi = (Get-ItemProperty 'HKCU:\Control Panel\Desktop\WindowMetrics' -Name AppliedDPI -ErrorAction SilentlyContinue).AppliedDPI
    if ($dpi) { return "$sizes at $([math]::Round($dpi / 96 * 100))%" }
    return $sizes
}

# One reading in words, for the line to paste.
function Format-Sample($Sample) {
    return "$($Sample.When) $($Sample.MemoryMB) MB [$(Format-Roles $Sample)] commit $($Sample.CommitMB) MB [$(Format-Roles $Sample 'CommitMB')]"
}

# The parts of the dock that write to its log, by the word their lines
# begin with. Only these words are ever printed; any other line counts as
# "other".
$LogParts = @(
    'alarms', 'apps', 'backdrop', 'battery', 'brightness', 'calendar', 'clipboard history', 'control', 'desktop icons',
    'do not disturb', 'dock', 'drag', 'exit', 'files', 'find', 'games', 'glass', 'graphics', 'island', 'keep awake', 'kept',
    'language', 'license', 'memory', 'menus', 'microphone', 'moments', 'nearby', 'notifications', 'now playing', 'online',
    'page scale', 'panels', 'popups', 'preview', 'privacy', 'quiet', 'radios', 'saved', 'scenes', 'screens', 'search',
    'settings', 'settings window', 'shelf', 'shortcuts', 'sleep', 'sound', 'starting', 'surfaces', 'switcher', 'toast',
    'tone', 'tray', 'tray icons', 'ui', 'ui stall', 'update', 'wallpaper', 'wallpapers', 'warm screen', 'watchdog',
    'web views', 'widgets', 'windows taskbar tile'
)

# The dock's log from $Offset on: how many lines each part wrote, and where
# it ends now. A log that is shorter than before was begun anew.
function Read-LogParts([long]$Offset) {
    $file = Join-Path $env:LOCALAPPDATA 'KaleoDock\logs\kaleo.log'
    $parts = @{}
    try {
        $stream = New-Object IO.FileStream($file, [IO.FileMode]::Open, [IO.FileAccess]::Read, ([IO.FileShare]::ReadWrite -bor [IO.FileShare]::Delete))
        try {
            $end = $stream.Length
            if ($Offset -lt 0) { return @{ End = $end; Parts = $parts } }
            if ($end -lt $Offset) { $Offset = 0 }
            [void]$stream.Seek($Offset, [IO.SeekOrigin]::Begin)
            $lines = (New-Object IO.StreamReader($stream)).ReadToEnd() -split "`n"
        } finally { $stream.Dispose() }
    } catch { return @{ End = $Offset; Parts = $parts; Unread = $true } }
    foreach ($line in $lines) {
        # "2026-12-26T12:40:47.626616Z  INFO web views: to Low memory"
        if ($line -notmatch '^\d{4}-\d\d-\d\dT\S+\s+[A-Z]+\s+(.*)$') { continue }
        $said = $Matches[1]
        $part = 'other'
        if ($said -match '^([a-z][a-z ]*):' -and $LogParts -ccontains $Matches[1]) { $part = $Matches[1] }
        $parts[$part] = 1 + [int]$parts[$part]
    }
    return @{ End = $end; Parts = $parts }
}

# How many seconds nobody has touched the PC, and a word with Windows not to
# sleep meanwhile (it ends with this script). Neither needs an admin.
function Add-Windows {
    if ('KaleoMemory.Windows' -as [type]) { return }
    Add-Type -Namespace KaleoMemory -Name Windows -MemberDefinition @'
[System.Runtime.InteropServices.StructLayout(System.Runtime.InteropServices.LayoutKind.Sequential)]
struct LastInput { public uint Size; public uint Tick; }
[System.Runtime.InteropServices.DllImport("user32.dll")] static extern bool GetLastInputInfo(ref LastInput info);
[System.Runtime.InteropServices.DllImport("kernel32.dll")] static extern uint GetTickCount();
[System.Runtime.InteropServices.DllImport("kernel32.dll")] static extern uint SetThreadExecutionState(uint flags);
public static int IdleSeconds() {
    LastInput info = new LastInput();
    info.Size = 8;
    if (!GetLastInputInfo(ref info)) return -1;
    return (int)(unchecked(GetTickCount() - info.Tick) / 1000);
}
// CONTINUOUS, with SYSTEM_REQUIRED and DISPLAY_REQUIRED while it reads.
public static bool StayAwake(bool on) { return SetThreadExecutionState(on ? 0x80000003u : 0x80000000u) != 0; }
'@
}

# Every process of Kaleo's now: its memory, what it has reserved, and its
# processor time and page faults since it started.
function Get-RestReading([int]$RootId) {
    $roles = @{}
    foreach ($p in Get-KaleoProcesses $RootId) { $roles[[int]$p.ProcessId] = Get-Role $p }
    $only = @($roles.Keys | ForEach-Object { "IDProcess = $_" }) -join ' OR '
    foreach ($row in Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter $only) {
        [pscustomobject]@{
            Id = [int]$row.IDProcess
            Role = $roles[[int]$row.IDProcess]
            MemoryMB = [math]::Round([double]$row.WorkingSetPrivate / 1MB, 1)
            CommitMB = [math]::Round([double]$row.PrivateBytes / 1MB, 1)
            CpuMs = [math]::Round([double]$row.PercentProcessorTime / 10000)
            Faults = [double]$row.PageFaultsPersec
        }
    }
}

function Get-Sum($Rows, [string]$Field) { return [math]::Round([double]($Rows | Measure-Object $Field -Sum).Sum, 1) }

# Which widgets are out, by Kaleo's own word for the kind and the size, on
# the desktop and in the dock: "widgets 3 out: cpu L, cpu M, weather M; 1 in
# the dock: cpu". Never what a widget shows or was given.
function Get-WidgetsOut {
    try {
        $kept = (Get-Content (Join-Path $env:LOCALAPPDATA 'KaleoDock\settings.json') -Raw -Encoding UTF8 | ConvertFrom-Json).widgets
        $kinds = @{}
        $out = foreach ($item in @($kept.items | Where-Object { $_ })) {
            $kind = if ("$($item.kind)" -cmatch '^[a-z][A-Za-z0-9]{1,30}$') { $item.kind } else { 'other' }
            $kinds["$($item.id)"] = $kind
            if ("$($item.size)" -cmatch '^(S|M|L)$') { "$kind $($item.size)" } else { $kind }
        }
        $dock = foreach ($id in @($kept.dock | Where-Object { $_ })) { if ($kinds["$id"]) { $kinds["$id"] } else { 'other' } }
        $waiting = @($kept.waiting | Where-Object { $_ }).Count
        $text = "widgets $(@($out).Count) out"
        if ($out) { $text += ": $(@($out | Sort-Object) -join ', ')" }
        $text += "; $(@($dock).Count) in the dock"
        if ($dock) { $text += ": $(@($dock | Sort-Object) -join ', ')" }
        if ($waiting) { $text += "; $waiting of them waiting for room, not drawn" }
        return $text
    } catch { return 'widgets not known' }
}

function Read-AtRest([int]$RootId, [int]$Minutes) {
    $began = Get-Date
    $log = Read-LogParts -1
    $before = @{}
    $readings = @()
    for ($minute = 0; $minute -le $Minutes; $minute++) {
        if ($minute) { Wait-For $began.AddMinutes($minute) "Reading $minute of $Minutes" 'Leave the PC alone.' }
        if (-not (Get-Process -Id $RootId -ErrorAction SilentlyContinue)) { throw "Kaleo Dock stopped after $minute minutes." }
        $rows = @(Get-RestReading $RootId)
        $log = Read-LogParts $log.End
        $idle = try { [KaleoMemory.Windows]::IdleSeconds() } catch { -1 }
        $late = ((Get-Date) - $began).TotalSeconds - 60 * $minute
        $notes = @()
        # The Enter that starts it all is input too, so minute 0 says nothing.
        if ($minute -and $idle -ge 0 -and $idle -lt 55) { $notes += 'somebody touched the PC' }
        if ($late -gt 20) { $notes += "read $([math]::Round($late)) s late" }
        $by = foreach ($group in $rows | Group-Object Role | Sort-Object { -(Get-Sum $_.Group 'MemoryMB') }) {
            $worked = 0; $faults = 0
            foreach ($row in $group.Group) {
                $was = $before[$row.Id]
                if ($was) { $worked += $row.CpuMs - $was.CpuMs; $faults += $row.Faults - $was.Faults }
            }
            $many = if ($group.Count -gt 1) { " (x$($group.Count))" } else { '' }
            $moved = if ($minute) { " $([math]::Round($worked)) ms $([math]::Round($faults)) pages" } else { '' }
            "$($group.Name)$many $(Get-Sum $group.Group 'MemoryMB')/$(Get-Sum $group.Group 'CommitMB')$moved"
        }
        $before = @{}
        foreach ($row in $rows) { $before[$row.Id] = $row }
        $said = @($log.Parts.Keys | Sort-Object { -$log.Parts[$_] }, { $_ } | ForEach-Object { "$_ $($log.Parts[$_])" }) -join ', '
        $total = Get-Sum $rows 'MemoryMB'
        $line = "$minute min | $total of $(Get-Sum $rows 'CommitMB') MB | $($rows.Count) processes: $($by -join ', ') | log: $(if ($log.Unread) { 'not read' } elseif ($said) { $said } else { 'nothing' })$(if ($notes) { " | $($notes -join ', ')" })"
        Write-Host $line
        $readings += [pscustomobject]@{ Minute = $minute; MemoryMB = $total; Rows = $rows; Line = $line }
    }
    return $readings
}

# What the readings say, in numbers: the lowest, the highest, the last ten
# minutes, and which processes grew since the lowest.
function Format-Rest($Readings) {
    $low = $Readings | Sort-Object MemoryMB, Minute | Select-Object -First 1
    $high = $Readings | Sort-Object @{ Expression = 'MemoryMB'; Descending = $true }, Minute | Select-Object -First 1
    $end = $Readings[-1]
    $sum = "lowest $($low.MemoryMB) MB at $($low.Minute) min, highest $($high.MemoryMB) MB at $($high.Minute) min, at the end $($end.MemoryMB) MB"
    $then = $Readings | Where-Object { $_.Minute -eq $end.Minute - 10 } | Select-Object -First 1
    if ($then) { $sum += ", in the last 10 minutes $([math]::Round($end.MemoryMB - $then.MemoryMB, 1)) MB" }
    $grew = foreach ($group in $end.Rows | Group-Object Role) {
        $was = Get-Sum @($low.Rows | Where-Object { $_.Role -eq $group.Name }) 'MemoryMB'
        [pscustomobject]@{ Name = $group.Name; MB = [math]::Round((Get-Sum $group.Group 'MemoryMB') - $was, 1) }
    }
    return "$sum | from the lowest to the end: $(@($grew | Sort-Object MB -Descending | ForEach-Object { "$($_.Name) $($_.MB)" }) -join ', ')"
}

if (-not $Exe) { $Exe = Find-Dock }
$version = (Get-Item $Exe).VersionInfo.ProductVersion
$built = (Get-Item $Exe).LastWriteTime.ToString('yyyy-MM-dd HH:mm')

if ($Rest) {
    $session = (Get-Process -Id $PID).SessionId
    $dock = Get-Process -Name ([IO.Path]::GetFileNameWithoutExtension($Exe)) -ErrorAction SilentlyContinue |
        Where-Object { $_.SessionId -eq $session } | Select-Object -First 1
    if (-not $dock) {
        Write-Host "Starting Kaleo Dock $version"
        $dock = Start-Process -FilePath $Exe -PassThru
        Start-Sleep -Seconds $StartAfter
    }
    if (-not $NoQuestions) {
        Write-Host ''
        Write-Host '1. Use Kaleo Dock for a minute or two as you usually do. Start a Focus timer and pause it, if you have one.'
        Write-Host '2. Come back here and press Enter.'
        Write-Host "3. Then leave the PC alone for $RestFor minutes: no mouse, no keyboard, no lock. Music may play."
        [void](Read-Host 'Ready? Press Enter')
    }
    Add-Windows
    try { [void][KaleoMemory.Windows]::StayAwake($true) } catch { Write-Host 'Windows may sleep meanwhile: it could not be asked not to.' }
    try { $readings = @(Read-AtRest $dock.Id $RestFor) } finally { try { [void][KaleoMemory.Windows]::StayAwake($false) } catch { $null = $_ } }
    $gpu = (@(Get-CimInstance Win32_VideoController | ForEach-Object { $_.Name }) -join ' + ')
    $ram = [math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB)
    $windows = (Get-CimInstance Win32_OperatingSystem).Version
    $text = @(
        "KALEO-MEMORY-REST v1 | build $version $built | $(Format-Rest $readings) | $(Get-WidgetsOut) | Windows $windows | $gpu | screens $(Get-Screens) | $ram GB RAM"
        'Each process: memory/reserved in MB, then processor time and pages that came in during that minute.'
        $readings | ForEach-Object { $_.Line }
        'KALEO-MEMORY-REST end'
    ) -join "`r`n"
    Write-Host ''
    Write-Host 'Done. Paste this back, from the first line to the last:'
    Write-Host ''
    Write-Host $text
    Write-Host ''
    $file = Join-Path $PSScriptRoot 'kaleo-memory-rest.txt'
    try {
        Set-Content -Path $file -Value $text -Encoding UTF8
        Write-Host "It is also in $file"
    } catch { Write-Host 'It could not be written to a file, so copy it from here.' }
    if (-not $NoQuestions) {
        [void](Read-Host 'Press Enter to copy it')
        Set-Clipboard -Value $text
        Write-Host 'Copied.'
    }
    return
}

if (Get-Process -Name 'kaleo-dock' -ErrorAction SilentlyContinue) {
    Write-Host 'Quitting Kaleo Dock to start it fresh...'
    Start-Process -FilePath $Exe -ArgumentList '--quit' -Wait
    $deadline = (Get-Date).AddSeconds(20)
    while ((Get-Process -Name 'kaleo-dock' -ErrorAction SilentlyContinue) -and (Get-Date) -lt $deadline) {
        Start-Sleep -Milliseconds 250
    }
    if (Get-Process -Name 'kaleo-dock' -ErrorAction SilentlyContinue) { throw 'Kaleo Dock did not quit. Quit it from its menu and run this again.' }
    Start-Sleep -Seconds 2
}

Write-Host "Starting Kaleo Dock $version ($Exe)"
$dock = Start-Process -FilePath $Exe -PassThru
$started = Get-Date

if ($Steps) {
    $readings = @()
    function Read-Step([string]$When) {
        if ($dock.HasExited) { throw 'Kaleo Dock stopped while being measured.' }
        $sample = Get-Sample $When $dock.Id
        Write-Host "${When}: $($sample.MemoryMB) MB (commit $($sample.CommitMB) MB)"
        $sample.Rows | Sort-Object MemoryMB -Descending | Format-Table Role, MemoryMB, CommitMB -AutoSize | Out-Host
        return $sample
    }
    Write-Host ''
    Write-Host 'Open two windows of the same app now, such as two folders. Then leave the dock alone.'
    Wait-For $started.AddSeconds($StartAfter) 'First reading' 'Leave the dock alone.'
    $readings += Read-Step 'start'
    foreach ($round in 1, 2) {
        Write-Host "Round $round of 2. Do this, then come back here:"
        Write-Host '  1. Right-click an empty spot on the dock. Press Esc.'
        Write-Host '  2. Click Search on the dock, type note, press Esc.'
        Write-Host '  3. Rest the pointer on the app with two windows until its pictures show. Move away.'
        Write-Host '  4. Press Alt+4, Alt+6, Alt+2, Alt+0, with about 3 seconds after each.'
        Write-Host '     Alt+0 turns the Scene off, and your own wallpaper comes back.'
        Write-Host '     Keep the pointer off the dock from here on.'
        [void](Read-Host 'Done? Press Enter')
        $readings += Read-Step "used $round"
        Wait-For (Get-Date).AddSeconds($AloneFor) 'Next reading' 'Leave the dock alone, the pointer too.'
        $readings += Read-Step "alone $round"
        Write-Host 'Move the pointer over the dock once and take it away. Then come back here, without crossing the dock:'
        [void](Read-Host 'Done? Press Enter')
        Wait-For (Get-Date).AddSeconds($SweptFor) 'Next reading' 'Keep the pointer off the dock.'
        $readings += Read-Step "swept $round"
    }
    $gpu = (@(Get-CimInstance Win32_VideoController | ForEach-Object { $_.Name }) -join ' + ')
    $ram = [math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB)
    $windows = (Get-CimInstance Win32_OperatingSystem).Version
    $line = "KALEO-MEMORY-STEPS v1 | build $version $built | $(($readings | ForEach-Object { Format-Sample $_ }) -join ' | ') | Windows $windows | $gpu | screens $(Get-Screens) | $ram GB RAM"
    Write-Host 'Paste this line back:'
    Write-Host ''
    Write-Host $line
    return
}

Wait-For $started.AddSeconds($StartAfter) 'First reading'
if ($dock.HasExited) { throw 'Kaleo Dock stopped while being measured.' }
$first = Get-Sample "$StartAfter s after start" $dock.Id
Write-Host ''
Write-Host "$($first.When): $($first.MemoryMB) MB (commit $($first.CommitMB) MB)"
$first.Rows | Sort-Object MemoryMB -Descending | Format-Table Role, MemoryMB, CommitMB -AutoSize | Out-Host

Wait-For $started.AddSeconds($EndAfter) 'Second reading'
if ($dock.HasExited) { throw 'Kaleo Dock stopped while being measured.' }
$last = Get-Sample "$([math]::Round($EndAfter / 60, 1)) min after start" $dock.Id
Write-Host "$($last.When): $($last.MemoryMB) MB (commit $($last.CommitMB) MB)"
$last.Rows | Sort-Object MemoryMB -Descending | Format-Table Role, MemoryMB, CommitMB -AutoSize | Out-Host

$os = (Get-CimInstance Win32_OperatingSystem)
$gpu = (@(Get-CimInstance Win32_VideoController | ForEach-Object { $_.Name }) -join ' + ')
$verdict = if ([math]::Max($first.MemoryMB, $last.MemoryMB) -lt 150) { 'under 150 MB' } else { 'OVER 150 MB' }
$line = "KALEO-MEMORY v1 | build $version $built | start $($first.MemoryMB) MB | $($last.When) $($last.MemoryMB) MB | $verdict | commit $($last.CommitMB) MB | $($last.Rows.Count) processes | by process: $(Format-Roles $last) | Windows $($os.Version) | $gpu"
Write-Host 'Paste this line back:'
Write-Host ''
Write-Host $line
