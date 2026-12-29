# KD-176: two people signed in on one PC, both with Kaleo Dock. An installer
# or uninstaller in one account, elevated (every program is, on this
# runner), leaves the other account's dock, watchdog and taskbar alone.
#
#   1. Programs with Kaleo's names that run as another account in this very
#      session are not ended either.
#   2. A second account, really signed in (Remote Desktop to this PC), runs
#      its own installed dock. The first account installs over its copy and
#      uninstalls it: the second's programs are the same ones as before.
#      Then its dock is ended as Task Manager does: its watchdog brings its
#      taskbar back, so that person was never at risk.
#
#      The other way round comes first: the second account, with a home
#      person's rights, installs while the first is signed in with its dock
#      on. It gets a Kaleo Dock of its own, and the first account's program,
#      its entry in Windows' list of apps, its pins and widgets, its dock,
#      its watchdog and its taskbar are what they were.
#
# The build before the fix fails both: its installer ran `taskkill /F /IM`.
param(
    [Parameter(Mandatory)] [string]$Installer
)
. $PSScriptRoot/Kaleo.ps1

function Assert([bool]$Condition, [string]$Message) {
    if (-not $Condition) { throw $Message }
    Write-Host "  ok   $Message"
}

$name = 'kaleosecond'
$password = "Kd!$([guid]::NewGuid().ToString('N').Substring(0, 20))"
$secret = ConvertTo-SecureString $password -AsPlainText -Force
$account = "$env:COMPUTERNAME\$name"
$credential = New-Object System.Management.Automation.PSCredential($account, $secret)
# A folder both accounts can use.
$shared = Join-Path $env:PUBLIC 'kaleo-two-accounts'
$failed = @()

$identity = [Security.Principal.WindowsIdentity]::GetCurrent()
Assert ([Security.Principal.WindowsPrincipal]::new($identity).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) 'this script runs elevated, and so will the installer'

New-LocalUser -Name $name -Password $secret -AccountNeverExpires -PasswordNeverExpires | Out-Null
# By its own name: inside a case, $Name is the case's.
$secondsId = (Get-LocalUser $name).SID.Value
Add-LocalGroupMember -SID 'S-1-5-32-545' -Member $name -ErrorAction SilentlyContinue # Users
Add-LocalGroupMember -SID 'S-1-5-32-555' -Member $name # Remote Desktop Users
New-Item -ItemType Directory -Force $shared | Out-Null
icacls $shared /grant '*S-1-5-32-545:(OI)(CI)M' | Out-Null
$setup = Join-Path $shared 'setup.exe'
Copy-Item $Installer $setup

# The second account's Kaleo programs, each watchdog with what it was started
# to do. The one that guards the taskbar runs with --watch. The dock also
# runs kaleo-watchdog.exe for one question at a time (Do Not Disturb, a
# stack): those end by themselves, at any moment, and aren't the ones to
# compare (run 51652971292 took one for the guard).
function Get-Seconds {
    $does = @{}
    Get-CimInstance Win32_Process -Filter "Name = 'kaleo-watchdog.exe'" -ErrorAction SilentlyContinue | ForEach-Object {
        $does[[int]$_.ProcessId] = if ("$($_.CommandLine)" -match '\s(--[a-z-]+)') { $Matches[1] } else { 'unknown' }
    }
    @(Get-Process -Name 'kaleo-dock', 'kaleo-watchdog' -IncludeUserName -ErrorAction SilentlyContinue |
        Where-Object UserName -eq $account | Sort-Object Id |
        ForEach-Object { $_ | Add-Member -NotePropertyName Does -NotePropertyValue "$($does[[int]$_.Id])" -PassThru })
}
function Format-Seconds($Processes) { (@($Processes) | ForEach-Object { "$($_.ProcessName) $($_.Id) $($_.Does)".Trim() }) -join ', ' }

# Runs one command line in the second account's own session, and waits.
function Invoke-AsSecond([string]$What, [string]$Command, [int]$TimeoutMs = 120000, [switch]$NoWait) {
    $script:tasks = 1 + $script:tasks
    $task = "kaleo-two-accounts-$script:tasks"
    $script = Join-Path $shared "$task.cmd"
    $done = Join-Path $shared "$task.done"
    # The file first: in `echo 0> file` cmd takes the 0 for the handle to send
    # there, and the file stays empty for good (run 51580033475).
    Set-Content -Path $script -Encoding ascii -Value "@echo off`r`n$Command`r`n> `"$done`" echo %errorlevel%"
    $action = New-ScheduledTaskAction -Execute 'cmd.exe' -Argument "/c `"$script`""
    $who = New-ScheduledTaskPrincipal -UserId $account -LogonType Interactive
    Register-ScheduledTask -TaskName $task -Action $action -Principal $who -Force | Out-Null
    Start-ScheduledTask -TaskName $task
    if ($NoWait) { return }
    try {
        Wait-Until -TimeoutMs $TimeoutMs -What $What -Condition { (Test-Path $done) -and "$(Get-Content $done -Raw)".Trim() } | Out-Null
    } catch {
        Write-SecondsState $task
        throw
    }
    return "$(Get-Content $done -Raw)".Trim()
}

# What the second account was doing when a command of its own didn't end:
# its task, its programs and their windows, and what its install left.
function Write-SecondsState([string]$Task) {
    Write-Host "-- what the second account was doing ($Task)"
    $info = Get-ScheduledTaskInfo -TaskName $Task -ErrorAction SilentlyContinue
    $state = (Get-ScheduledTask -TaskName $Task -ErrorAction SilentlyContinue).State
    Write-Host "task: $state, last result 0x$('{0:X}' -f [int64]$info.LastTaskResult), ran $($info.LastRunTime)"
    $theirs = @(Get-Process -IncludeUserName -ErrorAction SilentlyContinue | Where-Object UserName -eq $account | Sort-Object StartTime)
    foreach ($p in $theirs) {
        $cpu = if ($null -ne $p.CPU) { '{0:N1}' -f $p.CPU } else { '?' }
        Write-Host ("process {0} {1}, session {2}, started {3:HH:mm:ss}, cpu {4} s, window '{5}'" -f $p.ProcessName, $p.Id, $p.SessionId, $p.StartTime, $cpu, $p.MainWindowTitle)
    }
    if (-not $theirs) { Write-Host 'no process of the second account' }
    # The installer's own windows, whoever's they are: a page or a message
    # that waits for an answer.
    foreach ($p in @(Get-Process -Name 'setup', 'Un_*', 'Au_' -IncludeUserName -ErrorAction SilentlyContinue)) {
        Write-Host ("installer process {0} {1} of {2}, session {3}, window '{4}'" -f $p.ProcessName, $p.Id, $p.UserName, $p.SessionId, $p.MainWindowTitle)
    }
    $their = Get-CimInstance Win32_UserProfile -ErrorAction SilentlyContinue | Where-Object { $_.LocalPath -like "*\$name" } | Select-Object -First 1
    if ($their) {
        $folder = Join-Path $their.LocalPath 'AppData\Local\Kaleo Dock'
        if (Test-Path $folder) {
            Write-Host "its install folder: $((Get-ChildItem $folder -Name -ErrorAction SilentlyContinue) -join ', ')"
            Get-ChildItem $folder -Filter '*.log' -Recurse -ErrorAction SilentlyContinue | ForEach-Object {
                Write-Host "-- $($_.Name), last 30 lines"
                Get-Content $_.FullName -Tail 30 -ErrorAction SilentlyContinue | ForEach-Object { Write-Host $_ }
            }
        } else { Write-Host "no install folder in $($their.LocalPath)" }
    } else { Write-Host 'the second account has no profile' }
    Get-ChildItem $shared -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "shared: $($_.Name) $($_.Length) bytes" }
}

# What the second account's own watchdog says of its taskbar.
function Get-SecondsTaskbar {
    $out = Join-Path $shared 'status.json'
    Remove-Item $out -ErrorAction SilentlyContinue
    $null = Invoke-AsSecond 'the second account''s taskbar status' "`"%LOCALAPPDATA%\Kaleo Dock\kaleo-watchdog.exe`" --status > `"$out`""
    return Get-Content $out -Raw | ConvertFrom-Json
}

# All of this account's Kaleo Dock that another account's install must leave
# alone, in words to compare: every file of the program, Windows' entry for
# it, the start with Windows, and the pins and widgets.
$uninstall = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\Kaleo Dock'
function Get-FirstsOwn([string]$Folder) {
    foreach ($file in Get-ChildItem $Folder -File -Recurse | Sort-Object FullName) {
        "file $($file.FullName) $((Get-FileHash $file.FullName).Hash)"
    }
    $entry = Get-ItemProperty "HKCU:\$uninstall"
    foreach ($value in $entry.PSObject.Properties | Where-Object Name -notlike 'PS*' | Sort-Object Name) { "entry $($value.Name) $($value.Value)" }
    # An account may have no Run key at all: then nothing starts with Windows.
    $run = Get-Item 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -ErrorAction SilentlyContinue
    $starts = if ($null -ne $run) { $run.GetValueNames() | Where-Object { $_ -match 'Kaleo' } | ForEach-Object { "$_ $($run.GetValue($_))" } }
    "with Windows $starts"
    $settings = Get-Content (Join-Path $script:DataDir 'settings.json') -Raw | ConvertFrom-Json
    "pins $($settings.apps.pinned | ConvertTo-Json -Depth 8 -Compress)"
    "widgets $($settings.widgets.items | ConvertTo-Json -Depth 8 -Compress)"
}
function Get-FirstsPrograms {
    @(Get-Process -Name 'kaleo-dock' -IncludeUserName -ErrorAction SilentlyContinue | Where-Object UserName -ne $account)
}

function Invoke-Case([string]$Name, [scriptblock]$Body) {
    Write-Host "== $Name"
    try { & $Body; Write-Host "PASS $Name" } catch {
        $script:failed += $Name
        Write-Host "::error::FAIL $Name : $($_.Exception.Message)"
    }
}

try {
    $null = Install-Dock $Installer
    $dock = Find-InstalledDock
    $null = Start-Dock $dock

    Invoke-Case 'An installer ends no program of another account in this session' {
        # Any program that runs on will do: Windows' own ping under our names.
        $stand = @()
        try {
            foreach ($as in 'kaleo-dock', 'kaleo-watchdog') {
                $exe = Join-Path $shared "$as.exe"
                Copy-Item "$env:SystemRoot\System32\PING.EXE" $exe -Force
                $stand += Start-Process -FilePath $exe -ArgumentList '-n 900 127.0.0.1' -Credential $credential -WorkingDirectory $shared -WindowStyle Hidden -PassThru
            }
            Start-Sleep -Seconds 2
            Assert (@($stand | Where-Object HasExited).Count -eq 0) 'the other account''s two programs run'
            $null = Install-Dock $Installer
            Assert (@(Get-Process -Name 'kaleo-dock' -IncludeUserName -ErrorAction SilentlyContinue | Where-Object UserName -ne $account).Count -eq 0) 'the installer ended this account''s dock'
            Assert (-not $stand[0].HasExited) 'the other account''s kaleo-dock.exe still runs'
            Assert (-not $stand[1].HasExited) 'the other account''s kaleo-watchdog.exe still runs'
            Assert ((Get-TaskbarStatus (Join-Path (Split-Path $dock) 'kaleo-watchdog.exe')).primaryTaskbarVisible -eq $true) 'this account''s taskbar is back'
        } finally {
            $stand | Where-Object { $_ -and -not $_.HasExited } | Stop-Process -Force
        }
    }

    Invoke-Case 'With a second account signed in, an install and an uninstall leave its dock and taskbar alone' {
        # Remote Desktop to this very PC, with nothing to click on the way.
        Set-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Terminal Server' fDenyTSConnections 0
        Set-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Terminal Server\WinStations\RDP-Tcp' UserAuthentication 0
        # -Type is known to Set-ItemProperty only with a path of its own,
        # not through the pipe (run 51553332305): New-ItemProperty, then.
        if (-not (Test-Path 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\OOBE')) { New-Item 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\OOBE' -Force | Out-Null }
        New-ItemProperty 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\OOBE' -Name DisablePrivacyExperience -Value 1 -PropertyType DWord -Force | Out-Null
        if (-not (Test-Path 'HKCU:\Software\Microsoft\Terminal Server Client')) { New-Item 'HKCU:\Software\Microsoft\Terminal Server Client' -Force | Out-Null }
        New-ItemProperty 'HKCU:\Software\Microsoft\Terminal Server Client' -Name AuthenticationLevelOverride -Value 0 -PropertyType DWord -Force | Out-Null
        Start-Service TermService
        Wait-Until -TimeoutMs 30000 -What 'Remote Desktop listening' -Condition { @(Get-NetTCPConnection -State Listen -LocalPort 3389 -ErrorAction SilentlyContinue).Count -gt 0 } | Out-Null
        cmdkey.exe /generic:TERMSRV/127.0.0.2 /user:$account /pass:$password | Out-Null
        $remote = Start-Process mstsc.exe -ArgumentList '/v:127.0.0.2 /w:1280 /h:800' -PassThru
        try {
            Wait-Until -TimeoutMs 150000 -What 'the second account signed in (Remote Desktop to this PC, its own Explorer)' -Condition {
                @(Get-Process -Name explorer -IncludeUserName -ErrorAction SilentlyContinue | Where-Object UserName -eq $account).Count -gt 0
            } | Out-Null
            $explorer = Get-Process -Name explorer -IncludeUserName | Where-Object UserName -eq $account | Select-Object -First 1
            $mine = (Get-Process -Id $PID).SessionId
            Assert ($explorer.SessionId -ne $mine) "the second account has a session of its own ($($explorer.SessionId), this one is $mine)"

            # The first account has its dock on, its first pins saved.
            $first = Start-Dock $dock
            Wait-Until -TimeoutMs 30000 -What 'this account''s settings' -Condition { Test-Path (Join-Path $script:DataDir 'settings.json') } | Out-Null
            Start-Sleep -Seconds 5
            $status = Join-Path (Split-Path $dock) 'kaleo-watchdog.exe'
            Assert ((Get-TaskbarStatus $status).primaryTaskbarVisible -eq $false) 'this account''s dock is in its taskbar''s place'
            $own = @(Get-FirstsOwn (Split-Path $dock))
            $rights = Join-Path $shared 'rights.txt'
            $null = Invoke-AsSecond 'the second account''s rights' "whoami /groups > `"$rights`""
            $said = Get-Content $rights -Raw
            Assert ($said -match 'S-1-16-8192' -and $said -notmatch 'S-1-5-32-544') 'the second account has a home person''s rights, no administrator''s'

            $code = Invoke-AsSecond 'the second account''s install' "`"$setup`" /S" 240000
            Assert ($code -eq '0') "the second account installs while this one is signed in (exit code $code)"
            $home2 = (Get-CimInstance Win32_UserProfile | Where-Object SID -eq $secondsId).LocalPath
            $folder2 = Join-Path $home2 'AppData\Local\Kaleo Dock'
            Assert ((Test-Path (Join-Path $folder2 'kaleo-dock.exe')) -and (Test-Path (Join-Path $folder2 'kaleo-watchdog.exe'))) 'it has the program in its own folder'
            $entry2 = Get-ItemProperty "Registry::HKEY_USERS\$secondsId\$uninstall" -ErrorAction SilentlyContinue
            Assert ("$($entry2.InstallLocation)" -like "*$folder2*") "Windows' list of apps has it for that account ($($entry2.InstallLocation))"
            Assert (-not (Test-Path "HKLM:\$uninstall") -and -not (Test-Path "HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Kaleo Dock")) 'nothing of it is there for the whole PC'
            $now = @(Get-FirstsOwn (Split-Path $dock))
            $differs = @(Compare-Object $own $now | ForEach-Object { "$($_.SideIndicator) $($_.InputObject)" })
            Assert ($differs.Count -eq 0) "this account's $($own.Count) things are as they were$(if ($differs) { ': ' + ($differs -join '; ') })"
            Assert (-not $first.Process.HasExited -and (Get-FirstsPrograms).Count -eq 1) 'its dock is the same one'
            Assert ((Get-TaskbarStatus $status).primaryTaskbarVisible -eq $false) 'and still in its taskbar''s place'
            Stop-Dock $dock $first.Process
            Assert ((Get-TaskbarStatus $status).primaryTaskbarVisible -eq $true) 'quit brings this account''s taskbar back'
            Invoke-AsSecond 'the second account''s dock' 'start "" "%LOCALAPPDATA%\Kaleo Dock\kaleo-dock.exe"' -NoWait
            Wait-Until -TimeoutMs 90000 -What 'the second account''s dock in place of its taskbar' -Condition {
                $script:theirs = Get-SecondsTaskbar
                $script:theirs.appRunning -and $script:theirs.primaryTaskbarVisible -eq $false
            } | Out-Null
            $all = Get-Seconds
            $before = @($all | Where-Object { $_.ProcessName -eq 'kaleo-dock' -or $_.Does -eq '--watch' })
            Assert (@($before | Where-Object ProcessName -eq 'kaleo-dock').Count -eq 1 -and @($before | Where-Object ProcessName -eq 'kaleo-watchdog').Count -eq 1) "the second account's dock and the watchdog that guards it run ($(Format-Seconds $all))"

            foreach ($step in 'installs over its copy', 'uninstalls') {
                if ($step -eq 'uninstalls') {
                    Start-Process -FilePath (Join-Path (Split-Path $dock) 'uninstall.exe') -ArgumentList '/S' -Wait
                    Wait-Until -TimeoutMs 60000 -What 'this account''s app gone' -Condition { -not (Test-Path $dock) } | Out-Null
                } else {
                    $null = Start-Dock $dock
                    $null = Install-Dock $Installer
                }
                $gone = @($before | Where-Object { $_.HasExited })
                Assert ($gone.Count -eq 0) "this account ${step}: the second's dock and watchdog are the same ones ($(Format-Seconds (Get-Seconds)))"
                $theirs = Get-SecondsTaskbar
                Assert ($theirs.appRunning -and $theirs.primaryTaskbarVisible -eq $false) "this account ${step}: the second's dock still has its taskbar's place"
            }

            ($before | Where-Object ProcessName -eq 'kaleo-dock') | Stop-Process -Force
            Wait-Until -TimeoutMs 30000 -What 'the second account''s taskbar back after its dock was ended' -Condition { (Get-SecondsTaskbar).primaryTaskbarVisible -eq $true } | Out-Null
            Write-Host '  ok   its dock ended as Task Manager does: its own watchdog brought its taskbar back'
        } finally {
            Get-Process -Name 'kaleo-dock', 'kaleo-watchdog' -IncludeUserName -ErrorAction SilentlyContinue | Where-Object UserName -eq $account | Stop-Process -Force -ErrorAction SilentlyContinue
            $session = Get-Process -Name explorer -IncludeUserName -ErrorAction SilentlyContinue | Where-Object UserName -eq $account | Select-Object -First 1
            if ($session) { logoff.exe $session.SessionId }
            if (-not $remote.HasExited) { $remote | Stop-Process -Force -ErrorAction SilentlyContinue }
            cmdkey.exe /delete:TERMSRV/127.0.0.2 | Out-Null
        }
    }
} finally {
    Get-ScheduledTask -TaskName 'kaleo-two-accounts-*' -ErrorAction SilentlyContinue | Unregister-ScheduledTask -Confirm:$false
    Stop-LeftDocks
    Remove-LocalUser -Name $name -ErrorAction SilentlyContinue
}
if ($failed.Count) { exit 1 }
