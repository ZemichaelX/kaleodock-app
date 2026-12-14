# Other apps' tray icons, mirrored in the dock (docs/tray-research.md,
# option b), on a real Windows desktop. A test app adds a tray icon; the
# script turns it on in Windows the way a person does in Settings > Taskbar
# > Other system tray icons (IsPromoted on the icon's record, put back
# after), then checks that the dock shows it with a picture and its
# tooltip as its name, forwards a left and a right click to the app,
# follows a tooltip change, finds the icon again after Explorer restarts,
# drops it when the app ends, and puts the taskbar back on quit. Logs the
# dock's memory with the icon showing. Screenshots go to $OutDir and into
# the log as KALEO_SHOT lines.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$OutDir
)
. $PSScriptRoot/Kaleo.ps1
. $PSScriptRoot/Win32.ps1
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$script:failures = 0
function Assert([bool]$Condition, [string]$What) {
    if ($Condition) { Write-Host "  ok   $What" } else { Write-Host "  FAIL $What"; $script:failures++ }
}

$Uia = [Windows.Automation.AutomationElement]
$Tree = [Windows.Automation.TreeScope]
$Tip = 'Kaleo test icon'
$Renamed = 'Kaleo test icon renamed'
$appLog = Join-Path $OutDir 'tray-test-app.log'
$settingsKey = 'HKCU:\Control Panel\NotifyIconSettings'

function Get-DockHwnd { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock') }

function Find-DockButton([string]$Name) {
    $hwnd = Get-DockHwnd
    if ($hwnd -eq [IntPtr]::Zero) { return $null }
    $condition = New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, $Name)
    return $Uia::FromHandle($hwnd).FindFirst($Tree::Descendants, $condition)
}

function Wait-DockButton([string]$Name, [string]$What, [int]$TimeoutMs = 15000) {
    $script:button = $null
    try {
        Wait-Until -TimeoutMs $TimeoutMs -What $What -Condition {
            $script:button = Find-DockButton $Name
            $null -ne $script:button
        } | Out-Null
    } catch { Write-Host "  ($($_.Exception.Message))" }
    return $script:button
}

# The names of the dock's mirrored icons, to say what it shows when a
# check misses (the test icon's tooltips only, nothing of the user's).
function Get-MirrorNames {
    $hwnd = Get-DockHwnd
    if ($hwnd -eq [IntPtr]::Zero) { return 'no dock' }
    $condition = New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, "Other apps' icons")
    $group = $Uia::FromHandle($hwnd).FindFirst($Tree::Descendants, $condition)
    if ($null -eq $group) { return 'none' }
    $buttons = $group.FindAll($Tree::Children, [Windows.Automation.Condition]::TrueCondition)
    # Characters outside plain ASCII as \uXXXX, so hidden ones show.
    return (@($buttons | ForEach-Object {
        $shown = -join ($_.Current.Name.ToCharArray() | ForEach-Object {
            if ([int]$_ -lt 0x20 -or [int]$_ -gt 0x7e) { '\u{0:x4}' -f [int]$_ } else { [string]$_ }
        })
        "'$shown'"
    }) -join ', ')
}

# A mirrored icon by its exact name, from the group's own list of
# buttons: only other apps' icons, never a tile or app of the same name.
function Find-MirrorButton([string]$Name) {
    $hwnd = Get-DockHwnd
    if ($hwnd -eq [IntPtr]::Zero) { return $null }
    $condition = New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, "Other apps' icons")
    $group = $Uia::FromHandle($hwnd).FindFirst($Tree::Descendants, $condition)
    if ($null -eq $group) { return $null }
    foreach ($button in $group.FindAll($Tree::Children, [Windows.Automation.Condition]::TrueCondition)) {
        if ($button.Current.Name -ceq $Name) { return $button }
    }
    return $null
}

function Get-Centre($Element) {
    $r = $Element.Current.BoundingRectangle
    return [pscustomobject]@{ X = [int]($r.X + $r.Width / 2); Y = [int]($r.Y + $r.Height / 2) }
}

function Get-AppLog { if (Test-Path $appLog) { @(Get-Content $appLog) } else { @() } }

function Save-Region([int]$Left, [int]$Top, [int]$Right, [int]$Bottom, [string]$Name) {
    $bitmap = New-Object Drawing.Bitmap ($Right - $Left), ($Bottom - $Top)
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    $graphics.CopyFromScreen($Left, $Top, 0, 0, $bitmap.Size)
    $graphics.Dispose()
    $bitmap.Save((Join-Path $OutDir "$Name.png"), [Drawing.Imaging.ImageFormat]::Png)
    $bitmap.Dispose()
    Write-Host "  shot $Name ($($Right - $Left) x $($Bottom - $Top))"
}

function Write-Shots {
    Get-ChildItem $OutDir -Filter '*.png' | Sort-Object Name | ForEach-Object {
        $data = [Convert]::ToBase64String([IO.File]::ReadAllBytes($_.FullName))
        $size = 12000
        $count = [Math]::Ceiling($data.Length / $size)
        for ($i = 0; $i -lt $count; $i++) {
            $chunk = $data.Substring($i * $size, [Math]::Min($size, $data.Length - $i * $size))
            Write-Host "KALEO_SHOT $($_.BaseName) $($i + 1)/$count $chunk"
        }
    }
}

# The tray end of the dock: the last 480 px of its window.
function Save-TrayEnd([string]$Name, [int]$Above = 8) {
    $r = Get-WindowRect (Get-DockHwnd)
    Save-Region ([Math]::Max($r.Left, $r.Right - 480)) ($r.Top - $Above) $r.Right $r.Bottom $Name
}

# Windows' record of the test icon, once Windows has seen it.
function Get-TestRecords {
    @(Get-ChildItem $settingsKey -ErrorAction SilentlyContinue | Where-Object {
        $p = Get-ItemProperty $_.PSPath
        $p.InitialTooltip -eq $Tip -or ($p.ExecutablePath -match 'pwsh\.exe$' -and $p.InitialTooltip -match '^Kaleo test')
    })
}

function Start-TestApp {
    Remove-Item "$appLog*" -ErrorAction SilentlyContinue
    $pwsh = (Get-Process -Id $PID).Path
    # Start-Process joins the arguments with spaces and quotes none, so each
    # one with a space (the tooltip) is quoted here.
    $appScript = Join-Path $PSScriptRoot 'tray-test-app.ps1'
    $arguments = "-NoProfile -STA -File `"$appScript`" -Log `"$appLog`" -Tip `"$Tip`""
    $script:testApp = Start-Process -FilePath $pwsh -PassThru -WindowStyle Hidden -ArgumentList $arguments `
        -RedirectStandardError "$appLog.err" -RedirectStandardOutput "$appLog.out"
    try {
        Wait-Until -What 'the test app added its icon' -Condition { (Get-AppLog) -contains 'ready' } | Out-Null
    } catch {
        foreach ($file in "$appLog.err", "$appLog.out") {
            if (Test-Path $file) { Get-Content $file | ForEach-Object { Write-Host "  test app | $_" } }
        }
        throw
    }
}

$promoted = @{}
Start-Process -FilePath $Installer -ArgumentList '/S' -Wait
$dock = Find-InstalledDock
$logStart = Get-LogLength
$run = $null
try {
    Start-TestApp
    Wait-Until -What "Windows' record of the test icon" -Condition { (Get-TestRecords).Count -gt 0 } | Out-Null
    foreach ($record in Get-TestRecords) {
        $promoted[$record.PSPath] = (Get-ItemProperty $record.PSPath).IsPromoted
        Set-ItemProperty $record.PSPath -Name IsPromoted -Value 1 -Type DWord
    }
    Write-Host "  turned on $($promoted.Count) record(s) of the test icon in Windows"

    # Debug lines: each time Windows wakes the tray icons thread.
    $env:KALEO_LOG = 'debug'
    $run = Start-Dock $dock
    # Holding the handle keeps the exit code readable after the dock ends.
    $null = $run.Process.Handle
    Remove-Item Env:\KALEO_LOG -ErrorAction SilentlyContinue
    $icon = Wait-DockButton $Tip 'the test icon in the dock'
    Assert ($null -ne $icon) 'the dock mirrors the test icon, named by its tooltip'
    $log = Read-LogSince $logStart
    $log -split "`n" | Where-Object { $_ -match 'tray icons:' } | ForEach-Object { Write-Host "  log | $($_.Trim())" }
    Assert ($log -match 'tray icons: changed[^\n]*pictures=[1-9]|pictures=[1-9][^\n]*tray icons: changed') 'the icon has a picture'
    Assert ($log -notmatch [regex]::Escape($Tip)) 'the log never holds a tooltip'

    if ($icon) {
        $c = Get-Centre $icon
        Move-Pointer 0 0
        Start-Sleep -Milliseconds 400
        Save-TrayEnd 'm-mirrored'

        # The tooltip, after the same rest as an app.
        Move-Pointer $c.X $c.Y
        $tooltip = $true
        try { Wait-Until -TimeoutMs 3000 -What 'the icon tooltip' -Condition { Test-FlyoutShown } | Out-Null } catch { $tooltip = $false }
        Assert $tooltip 'resting on it shows its tooltip'
        if ($tooltip) {
            Start-Sleep -Milliseconds 300
            Save-TrayEnd 'm-mirrored-tooltip' 80
        }

        # A left click reaches the app as a click on its icon.
        Send-Click $c.X $c.Y
        $left = $true
        try { Wait-Until -TimeoutMs 5000 -What 'the left click in the app' -Condition { (Get-AppLog) -contains 'click Left' } | Out-Null } catch { $left = $false }
        Assert $left 'a click on it reaches the app'
        Move-Pointer 0 0

        # A right click reaches it as the right button (its menu).
        Send-Click $c.X $c.Y $true
        $right = $true
        try { Wait-Until -TimeoutMs 5000 -What 'the right click in the app' -Condition { (Get-AppLog) -contains 'click Right' } | Out-Null } catch { $right = $false }
        Assert $right 'a right click on it reaches the app'
        Move-Pointer 0 0
        Write-Host "  test app heard: $((Get-AppLog) -join ', ')"
        Assert (-not (Test-TaskbarVisible)) 'the taskbar stayed hidden through the clicks'
    }

    # Live tooltips: Windows' name event, not a reread on a timer.
    $renameLog = Get-LogLength
    Set-Content -Path "$appLog.rename" -Value $Renamed
    # Not $renamed: PowerShell's names ignore case, and that would replace
    # the tooltip $Renamed with the button.
    $renamedButton = Wait-DockButton $Renamed 'the renamed icon'
    Write-Host "  test app heard: $((Get-AppLog) -join ', ')"
    (Read-LogSince $renameLog) -split "`n" | Where-Object { $_ -match 'tray icons' } | ForEach-Object { Write-Host "  log | $($_.Trim())" }
    if (-not $renamedButton) { Write-Host "  the dock shows: $(Get-MirrorNames)" }
    Assert ($null -ne $renamedButton) 'a new tooltip shows in the dock'

    # The dock's memory with the icon on it.
    $dockProcess = Get-Process -Id $run.Process.Id -ErrorAction SilentlyContinue
    if ($dockProcess) {
        $mb = [math]::Round($dockProcess.PrivateMemorySize64 / 1MB, 1)
        Write-Host "  memory: kaleo-dock.exe private bytes with one mirrored icon: $mb MB"
    }

    # Explorer restarts: the dock finds its notification area again, and the
    # app's icon (re-added by the app) comes back.
    # Windows starts a new Explorer by itself, often within a second, so
    # this waits for the old processes to end, not for none to be left.
    $restartLog = Get-LogLength
    $old = @(Get-Process explorer -ErrorAction SilentlyContinue | ForEach-Object Id)
    $old | ForEach-Object { Stop-Process -Id $_ -Force -ErrorAction SilentlyContinue }
    Wait-Until -What 'the old Explorer gone' -Condition {
        @($old | Where-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue }).Count -eq 0
    } | Out-Null
    Start-Sleep -Seconds 3
    if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe }
    # The old Explorer's button (same name) can still be on the dock for a
    # moment, so look only once the dock has read icons from the new
    # Explorer, and afresh each time.
    try {
        Wait-Until -TimeoutMs 30000 -What "the dock reading the new Explorer's icons" -Condition {
            (Read-LogSince $restartLog) -match "(?s)tray icons: watching Explorer's notification area attempt.*tray icons: changed icons=[1-9]"
        } | Out-Null
    } catch { Write-Host "  ($($_.Exception.Message))" }
    $name = if ($renamedButton) { $Renamed } else { $Tip }
    $back = $null
    try {
        Wait-Until -TimeoutMs 30000 -What 'the icon after Explorer restarted, with its last tooltip' -Condition {
            $null -ne (Find-MirrorButton $name)
        } | Out-Null
        $back = Find-MirrorButton $name
    } catch { Write-Host "  ($($_.Exception.Message))" }
    if (-not $back) { Write-Host "  the dock shows: $(Get-MirrorNames)" }
    Assert ($null -ne $back) 'the icon comes back after Explorer restarts, with the tooltip its app gave it last'

    # Nothing changes now: the thread sleeps. Its planned work after the
    # restart ends 20 s after it binds; then 10 s with no change should
    # wake it at most once or twice (another icon on the runner updating).
    Start-Sleep -Seconds 21
    $quiet = Get-LogLength
    Start-Sleep -Seconds 10
    $wakes = @((Read-LogSince $quiet) -split "`n" | Where-Object { $_ -match 'tray icons: (woke|changed)' })
    $wakes | ForEach-Object { Write-Host "  log | $($_.Trim())" }
    Assert ($wakes.Count -le 2) "the tray icons thread sleeps while nothing changes ($($wakes.Count) wake(s) in 10 s)"
    (Read-LogSince $restartLog) -split "`n" | Where-Object { $_ -match 'tray icons:|Explorer restarted' } | Select-Object -First 40 | ForEach-Object { Write-Host "  log | $($_.Trim())" }

    # The app ends: its icon goes.
    $stopLog = Get-LogLength
    Set-Content -Path "$appLog.stop" -Value ''
    Wait-Until -What 'the test app ended' -Condition { $script:testApp.HasExited } | Out-Null
    $gone = $true
    try {
        Wait-Until -TimeoutMs 10000 -What 'the icon gone' -Condition {
            $null -eq (Find-MirrorButton $Renamed) -and $null -eq (Find-MirrorButton $Tip)
        } | Out-Null
    } catch { $gone = $false }
    if (-not $gone) {
        Write-Host "  the dock shows: $(Get-MirrorNames)"
        (Read-LogSince $stopLog) -split "`n" | Where-Object { $_ -match 'tray icons' } | ForEach-Object { Write-Host "  log | $($_.Trim())" }
    }
    Assert $gone 'the icon goes when its app ends'
} catch {
    Write-Host "  FAIL $($_.Exception.Message)"
    $script:failures++
} finally {
    if ($script:testApp -and -not $script:testApp.HasExited) { $script:testApp | Stop-Process -Force }
    foreach ($path in $promoted.Keys) {
        if ($null -eq $promoted[$path]) { Remove-ItemProperty $path -Name IsPromoted -ErrorAction SilentlyContinue }
        else { Set-ItemProperty $path -Name IsPromoted -Value $promoted[$path] -Type DWord }
    }
    [void][KaleoCi.Native]::SetCursorPos(0, 0)
    if ($run) {
        Stop-Dock $dock $run.Process
        Start-Sleep -Seconds 2
        Assert (Test-TaskbarVisible) 'taskbar is back after quitting'
        # 0xc0000374 here was a heap the tooltip events had corrupted.
        $code = '0x{0:x8}' -f $run.Process.ExitCode
        Assert ($run.Process.ExitCode -eq 0) "the dock ran to the end and quit cleanly (exit code $code)"
    }
    (Read-LogSince $logStart) -split "`n" | Where-Object { $_ -match 'WARN|ERROR' } | ForEach-Object { Write-Host "  log | $($_.Trim())" }
    Write-Shots
}

if ($script:failures -gt 0) { throw "$script:failures tray icon check(s) failed" }
Write-Host 'All tray icon checks passed.'
