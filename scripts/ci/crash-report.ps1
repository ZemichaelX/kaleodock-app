# CI only: catches kaleo-dock.exe (and the bench build, kaleo-dock-bench.exe)
# and its watchdog, kaleo-watchdog.exe, ending with an exception, and says
# where.
#   -Arm     Windows Error Reporting writes a small dump for each one.
#   -Expect  a case that makes one of them crash on purpose names it here,
#            by process ID, before it does: -ProcessId <id> -Why '<case>'.
#   -Report  prints Windows' Application Error events for them and, for each
#            dump, the faulting module and stack (cdb, if the runner has it).
#            Any crash that no case named is red.
# A process that is killed (End task, Stop-Process) ends without an
# exception: Windows writes no event and no dump for it, so a kill needs no
# -Expect. The runner is a throwaway VM with admin rights; nothing here ships.
param(
    [switch]$Arm,
    [switch]$Expect,
    [int]$ProcessId,
    [string]$Why,
    [switch]$Report
)
$ErrorActionPreference = 'Stop'

$dumps = Join-Path $env:RUNNER_TEMP 'kaleo-dumps'
$expected = Join-Path $env:RUNNER_TEMP 'kaleo-expected-crashes.tsv'
$base = 'HKLM:\SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps'
$programs = 'kaleo-dock.exe', 'kaleo-dock-bench.exe', 'kaleo-watchdog.exe'
$ours = 'kaleo-dock|kaleo-watchdog'

if ($Arm) {
    New-Item -ItemType Directory -Force -Path $dumps | Out-Null
    foreach ($exe in $programs) {
        $key = Join-Path $base $exe
        New-Item -Force -Path $key | Out-Null
        Set-ItemProperty -Path $key -Name DumpFolder -Value $dumps -Type ExpandString
        Set-ItemProperty -Path $key -Name DumpType -Value 1 -Type DWord
        Set-ItemProperty -Path $key -Name DumpCount -Value 5 -Type DWord
    }
    Write-Host "crash dumps for $($programs -join ', ') go to $dumps"
}

if ($Expect) {
    if (-not $ProcessId -or -not $Why) { throw '-Expect needs -ProcessId and -Why' }
    $at = (Get-Date).ToUniversalTime().ToString('o')
    Add-Content -Path $expected -Value "$ProcessId`t$at`t$Why"
    Write-Host "crash expected: process $ProcessId ($Why), from $at"
}

if ($Report) {
    # The crashes the cases caused on purpose, by process ID and from when.
    $named = @{}
    foreach ($line in @(Get-Content $expected -ErrorAction SilentlyContinue)) {
        $id, $at, $case = $line -split "`t", 3
        $named[[int]$id] = [pscustomobject]@{
            At  = [datetime]::Parse($at, [Globalization.CultureInfo]::InvariantCulture, [Globalization.DateTimeStyles]::RoundtripKind).ToUniversalTime()
            Why = $case
        }
    }
    # Named for this process, and the crash no more than a minute older than
    # the naming (a case names the process just after starting it, and it
    # may crash at once); a process ID Windows gave out again before that is
    # not covered.
    function Test-Named([int]$id, [datetime]$when) {
        $entry = $named[$id]
        return [bool]($entry -and $when.ToUniversalTime() -ge $entry.At.AddSeconds(-60))
    }

    $events = @(Get-WinEvent -FilterHashtable @{ LogName = 'Application'; Id = 1000, 1001, 1026 } -ErrorAction SilentlyContinue |
        Where-Object Message -match $ours)
    Write-Host "== Application Error events for $($programs -join ', '): $($events.Count)"
    $unnamed = @()
    foreach ($e in $events) {
        # Application Error (1000) carries the process ID. Windows Error
        # Reporting's own event (1001) for the same crash does not: it goes
        # with a named crash when one was named in the 5 minutes before it.
        $verdict = 'not named by any case'
        if ($e.Message -match 'Faulting process id: (0x[0-9a-fA-F]+)') {
            $id = [Convert]::ToInt32($Matches[1], 16)
            if (Test-Named $id $e.TimeCreated) { $verdict = "expected: process $id, $($named[$id].Why)" }
            else { $verdict = "process $id, not named by any case" }
        } elseif ($e.Id -eq 1001) {
            $when = $e.TimeCreated.ToUniversalTime()
            $near = @($named.Values | Where-Object { $when -ge $_.At.AddSeconds(-60) -and $when -le $_.At.AddMinutes(5) })
            if ($near.Count) { $verdict = "expected: Windows' report of $($near[0].Why)" }
        }
        if ($verdict -notlike 'expected:*') { $unnamed += $e }
        Write-Host "-- $($e.TimeCreated.ToString('HH:mm:ss.fff')) id $($e.Id): $verdict"
        ($e.Message -split "`r?`n" | Where-Object { $_ -match '\S' } | Select-Object -First 14) | ForEach-Object { Write-Host "   $_" }
    }

    # A dump is named <program>.<process id>.dmp.
    $files = @(Get-ChildItem $dumps -Filter *.dmp -ErrorAction SilentlyContinue)
    Write-Host "== dumps: $($files.Count)"
    $unnamedDumps = @()
    foreach ($file in $files) {
        $verdict = 'not named by any case'
        if ($file.Name -match '\.(\d+)\.dmp$' -and (Test-Named ([int]$Matches[1]) $file.CreationTimeUtc)) {
            $verdict = "expected: $($named[[int]$Matches[1]].Why)"
        } else {
            $unnamedDumps += $file
        }
        Write-Host "-- $($file.Name): $verdict"
    }
    $cdb = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\Debuggers\x64\cdb.exe'
    if ($files.Count -and -not (Test-Path $cdb)) { Write-Host 'no debugger on this runner' }
    # The stacks of the ones no case named come first.
    $first = @($unnamedDumps) + @($files | Where-Object { $unnamedDumps -notcontains $_ })
    foreach ($file in $first | Select-Object -First 3) {
        Write-Host "-- stack of $($file.Name)"
        if (-not (Test-Path $cdb)) { continue }
        $out = Join-Path $env:RUNNER_TEMP "$($file.BaseName).txt"
        $debugger = Start-Process -FilePath $cdb -NoNewWindow -PassThru -RedirectStandardOutput $out -ArgumentList '-z', "`"$($file.FullName)`"", '-y', 'srv*https://msdl.microsoft.com/download/symbols', '-c', '".exr -1; .ecxr; kcn 40; ~*kcn 12; q"'
        if (-not $debugger.WaitForExit(180000)) { $debugger.Kill() }
        Get-Content $out -ErrorAction SilentlyContinue |
            Where-Object { $_ -match '^(ExceptionCode|ExceptionAddress|ExceptionFlags|NumberParameters|   Parameter)|^[0-9a-f]{2} |^\s*\.?\s*\d+\s+Id:' } |
            Select-Object -First 160 | ForEach-Object { Write-Host "   $_" }
    }
    # A dock or watchdog that ends with an exception is a fault, also when
    # the user sees nothing of it: in run 51752052594 every Quit was one,
    # with exit code 0, and the jobs that printed it stayed green (KD-322).
    # Only a crash a case caused on purpose, and named, is left out.
    if ($unnamed.Count -or $unnamedDumps.Count) {
        throw "Kaleo Dock or its watchdog ended with an exception no case caused: $($unnamed.Count) event(s), $($unnamedDumps.Count) dump(s); see above"
    }
    if ($named.Count) { Write-Host "== crashes caused on purpose and named: $($named.Count); none other" }
}
