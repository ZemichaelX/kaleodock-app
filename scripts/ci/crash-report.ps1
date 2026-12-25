# CI only: catches kaleo-dock.exe (and the bench build, kaleo-dock-bench.exe)
# ending with an exception, and says where.
#   -Arm     Windows Error Reporting writes a small dump for each one.
#   -Report  prints Windows' Application Error events for it and, for each
#            dump, the faulting module and stack (cdb, if the runner has it).
# The runner is a throwaway VM with admin rights; nothing here ships.
param([switch]$Arm, [switch]$Report)
$ErrorActionPreference = 'Stop'

$dumps = Join-Path $env:RUNNER_TEMP 'kaleo-dumps'
$base = 'HKLM:\SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps'

if ($Arm) {
    New-Item -ItemType Directory -Force -Path $dumps | Out-Null
    foreach ($exe in 'kaleo-dock.exe', 'kaleo-dock-bench.exe') {
        $key = Join-Path $base $exe
        New-Item -Force -Path $key | Out-Null
        Set-ItemProperty -Path $key -Name DumpFolder -Value $dumps -Type ExpandString
        Set-ItemProperty -Path $key -Name DumpType -Value 1 -Type DWord
        Set-ItemProperty -Path $key -Name DumpCount -Value 5 -Type DWord
    }
    Write-Host "crash dumps for kaleo-dock.exe and kaleo-dock-bench.exe go to $dumps"
}

if ($Report) {
    $events = @(Get-WinEvent -FilterHashtable @{ LogName = 'Application'; Id = 1000, 1001, 1026 } -ErrorAction SilentlyContinue |
        Where-Object Message -match 'kaleo-dock')
    Write-Host "== Application Error events for kaleo-dock.exe: $($events.Count)"
    foreach ($e in $events | Select-Object -First 6) {
        Write-Host "-- $($e.TimeCreated.ToString('HH:mm:ss.fff')) id $($e.Id)"
        ($e.Message -split "`r?`n" | Where-Object { $_ -match '\S' } | Select-Object -First 14) | ForEach-Object { Write-Host "   $_" }
    }
    $files = @(Get-ChildItem $dumps -Filter *.dmp -ErrorAction SilentlyContinue)
    Write-Host "== dumps: $($files.Count)"
    $cdb = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\Debuggers\x64\cdb.exe'
    if ($files.Count -and -not (Test-Path $cdb)) { Write-Host 'no debugger on this runner' }
    foreach ($file in $files | Select-Object -First 3) {
        Write-Host "-- $($file.Name)"
        if (-not (Test-Path $cdb)) { continue }
        $out = Join-Path $env:RUNNER_TEMP "$($file.BaseName).txt"
        $debugger = Start-Process -FilePath $cdb -NoNewWindow -PassThru -RedirectStandardOutput $out -ArgumentList '-z', "`"$($file.FullName)`"", '-y', 'srv*https://msdl.microsoft.com/download/symbols', '-c', '".exr -1; .ecxr; kcn 40; ~*kcn 12; q"'
        if (-not $debugger.WaitForExit(180000)) { $debugger.Kill() }
        Get-Content $out -ErrorAction SilentlyContinue |
            Where-Object { $_ -match '^(ExceptionCode|ExceptionAddress|ExceptionFlags|NumberParameters|   Parameter)|^[0-9a-f]{2} |^\s*\.?\s*\d+\s+Id:' } |
            Select-Object -First 160 | ForEach-Object { Write-Host "   $_" }
    }
    # A dock that ends with an exception is a fault, also when the user sees
    # nothing of it: in run 51752052594 every Quit was one, with exit code 0,
    # and the jobs that printed it stayed green (KD-322). No job that calls
    # this makes the dock crash on purpose.
    if ($events.Count -or $files.Count) {
        throw "Kaleo Dock ended with an exception: $($events.Count) event(s), $($files.Count) dump(s); see above"
    }
}
