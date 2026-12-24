# The "Windows taskbar" tile: where the dock finds no tray it can mirror
# (neither Windows 11's nor Windows 10's), the pointer on the tile holds
# the Windows taskbar up, in front of the dock, for as long as the pointer
# is on the tile or the taskbar, and it goes again once the pointer is on
# neither. The bench build shows the tile on any Windows (windows-tray);
# the installed build shows it only where it is needed, which is on
# neither Windows we know. Every way out still gives the taskbar back.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$BenchDir
)
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$Uia = [Windows.Automation.AutomationElement]
$Tree = [Windows.Automation.TreeScope]
$TileName = "Other apps' icons: point here to show the Windows taskbar"

$failures = [System.Collections.Generic.List[string]]::new()
function Record([string]$Name, [scriptblock]$Body) {
    Write-Host "::group::$Name"
    try {
        & $Body
        Write-Host "PASS $Name"
    } catch {
        $failures.Add("$Name : $_")
        Write-Host "::error::FAIL $Name : $_"
    } finally {
        Get-Process kaleo-dock, kaleo-dock-bench -ErrorAction SilentlyContinue | Stop-Process -Force
        Start-Sleep -Milliseconds 500
        if (Test-Path $script:Watchdog) { Start-Process -FilePath $script:Watchdog -ArgumentList '--restore' -Wait -NoNewWindow }
        Write-Host '::endgroup::'
    }
}
function Assert([bool]$Condition, [string]$Message) { if (-not $Condition) { throw $Message } }

function Get-DockHwnd { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock') }
function Get-Taskbar { [KaleoCi.Native]::FindWindowW('Shell_TrayWnd', [NullString]::Value) }
function Test-TaskbarUp { [KaleoCi.Native]::IsWindowVisible((Get-Taskbar)) }
function Find-Tile {
    $hwnd = Get-DockHwnd
    if ($hwnd -eq [IntPtr]::Zero) { return $null }
    $condition = New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, $TileName)
    return $Uia::FromHandle($hwnd).FindFirst($Tree::Descendants, $condition)
}
function Get-Middle($Element) {
    $box = $Element.Current.BoundingRectangle
    return @([int]($box.X + $box.Width / 2), [int]($box.Y + $box.Height / 2))
}
function Get-TaskbarRect {
    $rect = New-Object KaleoCi.Native+RECT
    [void][KaleoCi.Native]::GetWindowRect((Get-Taskbar), [ref]$rect)
    return $rect
}

Start-Process -FilePath $Installer -ArgumentList '/S' -Wait
$dock = Find-InstalledDock
$installDir = Split-Path $dock
$script:Watchdog = Join-Path $installDir 'kaleo-watchdog.exe'
$bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
$build = [int](Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion').CurrentBuildNumber
Write-Host "Windows build $build"
$screenW = [KaleoCi.Native]::GetSystemMetrics(0)
$screenH = [KaleoCi.Native]::GetSystemMetrics(1)

Record 'The installed dock has the tile only where other apps'' icons cannot show' {
    $run = Start-Dock $dock
    Wait-Until -TimeoutMs 10000 -What 'the taskbar hidden' -Condition { -not (Test-TaskbarUp) } | Out-Null
    Start-Sleep -Seconds 2
    $tile = Find-Tile
    # Windows 11's tray and Windows 10's are both mirrored.
    Assert ($null -eq $tile) "the dock mirrors other apps' icons on this Windows (build $build), so the tile should not be there"
    Stop-Dock $dock $run.Process
}

# The net itself: a dock whose mirror finds no tray shows the tile by
# itself. The test build gives up at once (no-tray-found) where the
# installed one tries for half a minute first; the tile then comes the
# way it does there, by the page asking again when the icons are told.
Record 'A dock whose mirror finds no tray shows the tile by itself' {
    $at = Get-LogLength
    $run = Start-Dock $bench 'renderer-limit,no-tray-found'
    try {
        Wait-Until -TimeoutMs 10000 -What 'the taskbar hidden' -Condition { -not (Test-TaskbarUp) } | Out-Null
        Wait-Until -TimeoutMs 15000 -What 'the mirror giving up' -Condition { (Read-LogSince $at) -match 'the test build finds no tray' } | Out-Null
        $script:tile = $null
        $came = $true
        try {
            Wait-Until -TimeoutMs 10000 -What 'the tile' -Condition { $script:tile = Find-Tile; $null -ne $script:tile } | Out-Null
        } catch { $came = $false }
        Assert $came 'the tile should come once the mirror has given up finding a tray'
        Assert (-not (Test-TaskbarUp)) 'the taskbar stays hidden while nobody points at the tile'
    } finally {
        Stop-Dock $bench $run.Process
    }
}

Record 'The pointer on the tile holds the taskbar up, in front of the dock, and lets it go' {
    $at = Get-LogLength
    $run = Start-Dock $bench 'renderer-limit,windows-tray'
    Wait-Until -TimeoutMs 10000 -What 'the taskbar hidden' -Condition { -not (Test-TaskbarUp) } | Out-Null
    $tile = $null
    Wait-Until -TimeoutMs 10000 -What 'the tile' -Condition { $script:tile = Find-Tile; $null -ne $script:tile } | Out-Null
    $x, $y = Get-Middle $script:tile
    Send-PointerTo ($screenW / 2) ($screenH / 3)
    Start-Sleep -Milliseconds 400
    $timer = [Diagnostics.Stopwatch]::StartNew()
    Send-PointerTo $x $y
    Wait-Until -TimeoutMs 2000 -What 'the taskbar up' -Condition { Test-TaskbarUp } | Out-Null
    Write-Host "  the taskbar was up $($timer.ElapsedMilliseconds) ms after the pointer reached the tile"
    Start-Sleep -Milliseconds 500
    $bar = Get-TaskbarRect
    Write-Host "  taskbar at $($bar.Left),$($bar.Top)-$($bar.Right),$($bar.Bottom)"
    # The tray's end of the taskbar takes the click there, not the dock.
    $trayX = $bar.Right - 60
    $trayY = [int](($bar.Top + $bar.Bottom) / 2)
    Assert ((Get-WindowAtPoint $trayX $trayY) -eq (Get-Taskbar)) "the taskbar should take a click at its tray ($trayX,$trayY)"
    # Onto the taskbar and along it: it stays.
    Send-PointerTo ($bar.Left + [int](($bar.Right - $bar.Left) / 2)) $trayY
    Start-Sleep -Milliseconds 300
    Send-PointerTo $trayX $trayY
    Start-Sleep -Seconds 2
    Assert (Test-TaskbarUp) 'the taskbar should stay up while the pointer is on it'
    # Off both: it goes within the grace and a look.
    $timer.Restart()
    Send-PointerTo ($screenW / 2) ($screenH / 3)
    Wait-Until -TimeoutMs 3000 -What 'the taskbar hidden again' -Condition { -not (Test-TaskbarUp) } | Out-Null
    $goneMs = $timer.ElapsedMilliseconds
    Write-Host "  the taskbar went $goneMs ms after the pointer left it"
    Assert ($goneMs -ge 500) "the taskbar went after $goneMs ms; it should wait the grace (700 ms)"
    # Hidden by the dock again, not fought: it stays hidden.
    Start-Sleep -Seconds 3
    Assert (-not (Test-TaskbarUp)) 'the taskbar should stay hidden after the hold'
    $log = Read-LogSince $at
    Assert ($log -match 'windows taskbar tile: the taskbar is held up') 'the dock should log the hold'
    Assert ($log -notmatch 'the taskbar keeps coming back') 'the hold must not count as a fight with another taskbar tool'
    Stop-Dock $bench $run.Process
    Assert (Test-TaskbarUp) 'the taskbar should be back after Quit'
}

Record 'A quit while the tile holds the taskbar up gives it back' {
    $run = Start-Dock $bench 'renderer-limit,windows-tray'
    Wait-Until -TimeoutMs 10000 -What 'the taskbar hidden' -Condition { -not (Test-TaskbarUp) } | Out-Null
    $tile = $null
    Wait-Until -TimeoutMs 10000 -What 'the tile' -Condition { $script:tile = Find-Tile; $null -ne $script:tile } | Out-Null
    $x, $y = Get-Middle $script:tile
    Send-PointerTo $x $y
    Wait-Until -TimeoutMs 2000 -What 'the taskbar up' -Condition { Test-TaskbarUp } | Out-Null
    $null = $run.Process.Handle
    Start-Process -FilePath $bench -ArgumentList '--quit' -NoNewWindow
    Wait-Until -TimeoutMs 15000 -What 'dock exit' -Condition { $run.Process.HasExited } | Out-Null
    Assert ($run.Process.ExitCode -eq 0) ('Quit ended the dock with 0x{0:x8}, not 0' -f $run.Process.ExitCode)
    Send-PointerTo ($screenW / 2) ($screenH / 3)
    Start-Sleep -Seconds 2
    Assert (Test-TaskbarUp) 'the taskbar should be back after Quit, with the pointer away'
}

Start-Process -FilePath (Join-Path $installDir 'uninstall.exe') -ArgumentList '/S' -Wait
if ($failures.Count) { throw "$($failures.Count) failed:`n$($failures -join "`n")" }
Write-Host 'All Windows taskbar tile cases passed.'
