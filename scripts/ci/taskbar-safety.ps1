# Taskbar safety tests on a real Windows desktop (GitHub's Windows runner).
# Every way Kaleo Dock can end must give the taskbar back. Exits non-zero on
# the first failure.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$BenchDir
)
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"

$results = [System.Collections.Generic.List[object]]::new()
function Record([string]$Name, [scriptblock]$Body) {
    Write-Host "::group::$Name"
    try {
        & $Body
        $results.Add([pscustomobject]@{ Test = $Name; Result = 'pass'; Detail = '' })
        Write-Host "PASS $Name"
    } catch {
        $results.Add([pscustomobject]@{ Test = $Name; Result = 'FAIL'; Detail = "$_" })
        Write-Host "::error::FAIL $Name : $_"
    } finally {
        # Whatever happened, leave the runner with a taskbar for the next test.
        Get-Process kaleo-dock, kaleo-dock-bench -ErrorAction SilentlyContinue | Stop-Process -Force
        Start-Sleep -Milliseconds 500
        if (Test-Path $script:Watchdog) {
            Start-Process -FilePath $script:Watchdog -ArgumentList '--restore' -Wait -NoNewWindow
        }
        Write-Host '::endgroup::'
    }
}

function Assert([bool]$Condition, [string]$Message) { if (-not $Condition) { throw $Message } }

function Assert-Hidden {
    $s = Get-TaskbarStatus $script:Watchdog
    Assert ($s.primaryTaskbarVisible -eq $false) "taskbar should be hidden: $($s | ConvertTo-Json -Compress)"
    Assert ($s.autohide -eq $true) 'auto-hide should be on while the dock runs'
    Assert ($s.journal -eq 'present') 'restore journal should exist while hidden'
}

function Assert-Restored([bool]$ExpectAutoHide = $false) {
    Wait-Until -TimeoutMs 15000 -What 'taskbar restored' -Condition {
        $s = Get-TaskbarStatus $script:Watchdog
        $s.primaryTaskbarVisible -eq $true -and $s.autohide -eq $ExpectAutoHide -and $s.journal -eq 'missing'
    } | Out-Null
    Assert (-not (Test-RunOnceArmed)) 'sign-in safety net should be removed after a restore'
}

# Install, the way a user would (per-user, no admin prompt).
Write-Host "Installing $Installer"
Start-Process -FilePath $Installer -ArgumentList '/S' -Wait
$dock = Find-InstalledDock
$installDir = Split-Path $dock
$script:Watchdog = Join-Path $installDir 'kaleo-watchdog.exe'
Assert (Test-Path $script:Watchdog) 'watchdog is installed next to the app'

$initial = Get-TaskbarStatus $script:Watchdog
Write-Host "Initial: $($initial | ConvertTo-Json -Compress)"
if (-not $initial.shellRunning) {
    Write-Host '::error::No Explorer shell on this runner; the taskbar tests cannot run.'
    exit 1
}
Set-TaskbarAutoHide $false
$fullWorkArea = Get-WorkArea

# Dock heights (DIPs) from design/tokens.json; the gap is never reserved.
$dockHeights = @{ s = 48; m = 62; l = 76 }
$dockGap = 20
$dockInset = 32

Record 'Clean quit restores the taskbar and the work area' {
    $run = Start-Dock $dock
    Assert-Hidden
    $wa = Get-WorkArea
    $want = [math]::Ceiling($dockHeights.m * (Get-DisplayScale))
    Assert ($wa.ScreenHeight - $wa.Bottom -eq $want) "maximised windows should stop $want px up, at the dock (work area bottom $($wa.Bottom))"
    Write-Host "Work area bottom with dock: $($wa.Bottom) of $($wa.ScreenHeight)"
    Stop-Dock $dock $run.Process
    Assert-Restored
    Wait-Until -What 'work area back' -Condition { (Get-WorkArea).Bottom -eq $fullWorkArea.Bottom } | Out-Null
}

$bands = [System.Collections.Generic.List[object]]::new()
Record 'Reserved band: the dock height at S, M and L, nothing when turned off' {
    $scale = Get-DisplayScale
    $settings = Join-Path $script:DataDir 'settings.json'
    foreach ($size in 's', 'm', 'l') {
        foreach ($reserve in $true, $false) {
            $json = @{ version = 2; taskbar = @{ mode = 'full' }; dock = @{ size = $size; reserveSpace = $reserve } }
            New-Item -ItemType Directory -Force -Path $script:DataDir | Out-Null
            $json | ConvertTo-Json -Depth 4 | Set-Content -Path $settings -Encoding utf8NoBOM
            $run = Start-Dock $dock
            $height = [math]::Ceiling($dockHeights[$size] * $scale)
            $want = if ($reserve) { $height } else { 0 }
            $wa = Get-WorkArea
            $got = $wa.ScreenHeight - $wa.Bottom
            $win = Get-DockWindowRect
            $bands.Add([pscustomobject]@{
                Size = $size.ToUpper(); Keep = $reserve; Scale = $scale; Reserved = $got
                WindowTop = $win.Top; WindowBottom = $win.Bottom; WindowLeft = $win.Left; WindowRight = $win.Right
            })
            Stop-Dock $dock $run.Process
            Assert-Restored
            Assert ($got -eq $want) "$size reserve=$reserve : reserved $got px, expected $want"
            $gap = [math]::Ceiling($dockGap * $scale)
            $wantBottom = if ($reserve) { $wa.ScreenHeight } else { $wa.ScreenHeight - $gap }
            Assert ($win.Bottom -eq $wantBottom) "$size reserve=$reserve : window bottom $($win.Bottom), expected $wantBottom"
            Assert ($win.Top -eq $wa.ScreenHeight - $gap - $height) "$size reserve=$reserve : window top $($win.Top)"
            Assert ($win.Left -eq [math]::Ceiling($dockInset * $scale)) "window should start at the dock inset ($($win.Left))"
        }
    }
    Remove-Item $settings -Force
    Wait-Until -What 'work area back' -Condition { (Get-WorkArea).Bottom -eq $fullWorkArea.Bottom } | Out-Null
}
$bands | Format-Table -AutoSize | Out-String | Write-Host
$bandRows = ($bands | ForEach-Object { "| $($_.Size) | $($_.Keep) | $($_.Scale) | $($_.Reserved) | $($_.WindowTop)-$($_.WindowBottom) |" }) -join "`n"
"### Reserved band`n`n| Size | Keep windows clear | Scale | Reserved px | Dock window rows |`n|---|---|---|---|---|`n$bandRows`n" | Out-File -Append -FilePath $env:GITHUB_STEP_SUMMARY
$bands | ConvertTo-Json | Out-File (Join-Path $env:RUNNER_TEMP 'bands.json')

Record 'Killing the app (End task) restores the taskbar via the watchdog' {
    $run = Start-Dock $dock
    Assert-Hidden
    Stop-Process -Id $run.Process.Id -Force
    Assert-Restored
}

Record 'Killing the app tree (End process tree) restores the taskbar' {
    $run = Start-Dock $dock
    & taskkill /F /T /PID $run.Process.Id | Out-Null
    Assert-Restored
}

Record 'A killed watchdog is replaced' {
    $run = Start-Dock $dock
    Wait-Until -What 'watchdog running' -Condition { (Get-WatchdogProcesses).Count -ge 1 } | Out-Null
    $first = (Get-WatchdogProcesses)[0].Id
    Stop-Process -Id $first -Force
    Wait-Until -What 'new watchdog' -Condition { @(Get-WatchdogProcesses | Where-Object Id -ne $first).Count -ge 1 } | Out-Null
    Assert-Hidden
    Stop-Process -Id $run.Process.Id -Force
    Assert-Restored
}

Record 'Both processes killed: the sign-in safety net restores' {
    $run = Start-Dock $dock
    Assert (Test-RunOnceArmed) 'sign-in safety net should be armed while hidden'
    Get-WatchdogProcesses | Stop-Process -Force
    Stop-Process -Id $run.Process.Id -Force
    Start-Sleep -Seconds 1
    # This is what Windows runs at the next sign-in.
    Start-Process -FilePath $script:Watchdog -ArgumentList '--restore' -Wait -NoNewWindow
    Assert-Restored
}

Record 'A panic restores the taskbar' {
    $bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
    $run = Start-Dock $bench 'panic'
    Wait-Until -TimeoutMs 20000 -What 'panic exit' -Condition { $run.Process.HasExited } | Out-Null
    Assert-Restored
    Assert ((Get-Content $script:LogFile -Raw) -match 'panic; taskbar restored') 'panic hook should log its restore'
}

Record 'Explorer restart: the dock hides the new taskbar again' {
    $run = Start-Dock $dock
    Get-Process explorer | Stop-Process -Force
    Start-Sleep -Seconds 3
    if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe }
    Wait-Until -TimeoutMs 30000 -What 'taskbar hidden again' -Condition {
        $s = Get-TaskbarStatus $script:Watchdog
        $s.shellRunning -and $s.primaryTaskbarVisible -eq $false
    } | Out-Null
    Assert (-not $run.Process.HasExited) 'the dock survives an Explorer restart'
    Stop-Dock $dock $run.Process
    Assert-Restored
}

Record 'A second copy exits and leaves the first alone' {
    $run = Start-Dock $dock
    $second = Start-Process -FilePath $dock -PassThru
    Wait-Until -What 'second copy exits' -Condition { $second.HasExited } | Out-Null
    Assert ($second.ExitCode -eq 0) "second copy exit code $($second.ExitCode)"
    Assert (-not $run.Process.HasExited) 'first copy still running'
    Assert-Hidden
    Stop-Dock $dock $run.Process
    Assert-Restored
}

Record 'A user who already used auto-hide keeps it' {
    Set-TaskbarAutoHide $true
    $run = Start-Dock $dock
    Stop-Process -Id $run.Process.Id -Force
    Assert-Restored -ExpectAutoHide $true
    Set-TaskbarAutoHide $false
}

Record 'A corrupted settings file is set aside, the dock still starts' {
    Set-Content -Path (Join-Path $script:DataDir 'settings.json') -Value '{"version": 1, "taskb'
    $run = Start-Dock $dock
    Assert (@(Get-ChildItem $script:DataDir -Filter 'settings.corrupt-*.json').Count -ge 1) 'corrupt file kept for support'
    Stop-Dock $dock $run.Process
    Assert-Restored
}

Record 'Uninstall while running restores the taskbar and removes everything' {
    $run = Start-Dock $dock
    $uninstaller = Join-Path $installDir 'uninstall.exe'
    Start-Process -FilePath $uninstaller -ArgumentList '/S' -Wait
    Wait-Until -TimeoutMs 30000 -What 'app gone' -Condition { $run.Process.HasExited } | Out-Null
    Wait-Until -TimeoutMs 30000 -What 'install folder removed' -Condition { -not (Test-Path $dock) } | Out-Null
    Wait-Until -What 'taskbar visible, auto-hide off' -Condition {
        (Test-TaskbarVisible) -and -not (Get-TaskbarAutoHide)
    } | Out-Null
    Wait-Until -What 'data folder removed' -Condition { -not (Test-Path $script:DataDir) } | Out-Null
    Assert (-not (Test-RunOnceArmed)) 'no RunOnce entry left behind'
    $wa = Get-WorkArea
    Assert ($wa.Bottom -eq $fullWorkArea.Bottom) "work area restored ($($wa.Bottom))"
}

$results | Format-Table -AutoSize | Out-String | Write-Host
$table = ($results | ForEach-Object { "| $($_.Test) | $($_.Result) | $($_.Detail) |" }) -join "`n"
"### Taskbar safety`n`n| Test | Result | Detail |`n|---|---|---|`n$table`n" | Out-File -Append -FilePath $env:GITHUB_STEP_SUMMARY
$results | ConvertTo-Json | Out-File (Join-Path $env:RUNNER_TEMP 'safety.json')
if ($results | Where-Object Result -ne 'pass') { exit 1 }
