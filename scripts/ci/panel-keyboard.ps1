# Opening a panel never holds the dock's own thread, and its first show is
# quick (KD-334: on the owner's PC the thread stood still for up to 843 ms,
# and the first Notifications took 417 ms to show).
#
# Each panel twice on a fresh dock: the first time is the one that loads its
# part of the page. It shows within -ShownMs, the dock's thread stands still
# for the keyboard for at most -HeldMs, the panel has the keyboard, and one
# Esc closes it. The dock's own log says the times ("panels: shown", "panels:
# keyboard"), so a panel that gets slower shows here even where nothing
# stalls.
#
# Then the same with a browser that is busy: its thread is held still for
# -BusyMs from the moment the panel's window comes. The dock's thread must
# go on, and the panel gets the keyboard once the browser is back. That is
# what a quick runner never shows by itself.
#
# Hidden icons and the File shelf open and take the keyboard the same way;
# they need an icon or a file and are not opened here.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [int]$ShownMs = 200,
    [int]$HeldMs = 100,
    [int]$BusyMs = 1800
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type -Path "$PSScriptRoot\HoldPage.cs"
Add-Type -Namespace KaleoCi -Name PanelKeys -MemberDefinition '[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, System.UIntPtr extra);'

$script:failures = 0
$script:unjudged = [System.Collections.Generic.List[string]]::new()
$script:rows = [System.Collections.Generic.List[string]]::new()
function Assert([bool]$Condition, [string]$What) {
    if ($Condition) { Write-Host "  PASS $What" } else { Write-Host "##[error]  FAIL $What"; $script:failures++ }
}
function Write-NotJudged([string]$What) {
    Write-Host "##[warning]  NOT JUDGED $What"
    $script:unjudged.Add($What)
}

function Find-Tile([string]$Pattern, [int]$TimeoutMs = 10000) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $kind = New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
    do {
        $dockWindow = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock')
        if ($dockWindow -ne [IntPtr]::Zero) {
            $all = [Windows.Automation.AutomationElement]::FromHandle($dockWindow).FindAll([Windows.Automation.TreeScope]::Descendants, $kind)
            $found = $all | Where-Object { $_.Current.Name -match $Pattern } | Select-Object -First 1
            if ($found) {
                $r = $found.Current.BoundingRectangle
                return [pscustomobject]@{ X = [int]($r.X + $r.Width / 2); Y = [int]($r.Y + $r.Height / 2); Name = $found.Current.Name }
            }
        }
        Start-Sleep -Milliseconds 200
    } while ($clock.ElapsedMilliseconds -lt $TimeoutMs)
    return $null
}

function Get-Panel([string]$Title) { [KaleoCi.Native]::FindWindowW([NullString]::Value, $Title) }

function Send-Esc {
    [KaleoCi.PanelKeys]::keybd_event(0x1B, 0, 0, [UIntPtr]::Zero)
    [KaleoCi.PanelKeys]::keybd_event(0x1B, 0, 2, [UIntPtr]::Zero)
}

function Write-PanelLog([long]$Since) {
    (Read-LogSince $Since) -split "`n" | Where-Object { $_ -match 'panels|popups|handoff|menus|page focus' } | Select-Object -Last 14 | ForEach-Object { Write-Host "  log | $($_.Trim())" }
}

# Opens one panel from its tile, looks, and closes it with one Esc.
function Test-Panel([string]$Kind, [string]$Title, [string]$Tile, [string]$Time, [bool]$Busy) {
    $name = "$Kind, $Time"
    $tileAt = Find-Tile $Tile
    if ($null -eq $tileAt) { Write-NotJudged "${name}: no tile /$Tile/ in the dock"; return }
    $since = Get-LogLength
    $hold = $null
    try {
        if ($Busy) { $hold = New-Object KaleoCi.HoldPage $Title, $BusyMs }
        Send-Click $tileAt.X $tileAt.Y
        $limit = if ($Busy) { $BusyMs + 6000 } else { 6000 }
        Wait-Until -TimeoutMs $limit -What "$name on screen" -Condition {
            (Read-LogSince $since) -match "panels: shown.*kind=$Kind" -and (Test-PanelShown (Get-Panel $Title))
        } | Out-Null
        if ($hold) { $hold.Wait() }
        $gave = $false
        try {
            Wait-Until -TimeoutMs 5000 -What "$name with the keyboard" -Condition { (Read-LogSince $since) -match "panels: keyboard.*kind=$Kind" } | Out-Null
            $gave = $true
        } catch { Write-Host "  $($_.Exception.Message)" }
        $log = Read-LogSince $since
        $shown = if ($log -match "panels: shown.*kind=$Kind.* ms=(\d+)") { [int]$Matches[1] } else { -1 }
        $held = if ($log -match "panels: keyboard.*kind=$Kind.* waited=(\d+) held=(\d+)") { [int]$Matches[2] } else { -1 }
        $waited = if ($held -ge 0) { [int]$Matches[1] } else { -1 }
        Write-Host "PANEL $name`: shown after $shown ms, the browser answered after $waited ms, the dock's thread held for $held ms"
        $script:rows.Add("| $name | $shown | $waited | $held |")
        Assert $gave "$name`: the log says how its keyboard went"
        if ($gave) { Assert ($held -le $HeldMs) "$name`: the dock's thread stood still for it for $held ms (at most $HeldMs)" }
        if ($Busy) {
            if (-not $hold.Held) { Write-NotJudged "$name`: $($hold.Did)" }
            else { Assert ($waited -gt $BusyMs / 4) "$name`: the panel waited for the browser ($waited ms), not the dock" }
        } else {
            Assert ($shown -ge 0 -and $shown -le $ShownMs) "$name`: on screen $shown ms after the press (at most $ShownMs)"
        }
        # The page can take a moment to say it has the focus.
        Start-Sleep -Milliseconds 300
        $front = [KaleoCi.Native]::GetForegroundWindow()
        Assert ($front -eq (Get-Panel $Title)) "$name`: it is the window in front"
        Send-Esc
        $closed = $true
        try {
            Wait-Until -TimeoutMs 3000 -What "$name closed by Esc" -Condition { -not [KaleoCi.Native]::IsWindowVisible((Get-Panel $Title)) } | Out-Null
        } catch { $closed = $false }
        Assert $closed "$name`: one Esc closes it"
        if (-not $closed) { Send-Click $tileAt.X $tileAt.Y; Start-Sleep -Milliseconds 800 }
    } catch {
        Assert $false "$name`: $($_.Exception.Message)"
        Write-PanelLog $since
        Send-Esc
    } finally {
        if ($hold) { $hold.Wait() }
        Start-Sleep -Milliseconds 400
    }
}

try { $dock = Find-InstalledDock } catch { $dock = $null }
if (-not $dock) {
    Install-Dock $Installer | Out-Null
    $dock = Find-InstalledDock
}
Invoke-WarmUpIfSkipped $dock

# The language tile is there with two keyboard layouts or more.
$languages = $null
try {
    $languages = Get-WinUserLanguageList
    $two = New-WinUserLanguageList 'en-US'
    $two.Add('de-DE')
    Set-WinUserLanguageList $two -Force -WarningAction SilentlyContinue
} catch { Write-Host "No second keyboard layout: $($_.Exception.Message)" }

$stallFile = Join-Path $env:LOCALAPPDATA 'KaleoDock\logs\ui-stalls.log'
$panels = @(
    @{ Kind = 'Notifications'; Title = 'Kaleo Dock notifications'; Tile = '^Notifications(,|$)' }
    @{ Kind = 'Language'; Title = 'Kaleo Dock keyboard'; Tile = '^Keyboard: ' }
    @{ Kind = 'Control'; Title = 'Kaleo Dock Control Center'; Tile = '^(Ethernet|Wi-Fi|Internet)' }
    @{ Kind = 'Clock'; Title = 'Kaleo Dock clock'; Tile = '^\d{1,2}:\d{2}\b' }
    @{ Kind = 'Search'; Title = 'Kaleo Dock search'; Tile = '^Search$' }
)
$env:KALEO_LOG = 'debug'
$run = Start-Dock $dock
Remove-Item Env:\KALEO_LOG -ErrorAction SilentlyContinue
$since = Get-LogLength
try {
    Wait-Until -TimeoutMs 20000 -What 'panels ready' -Condition { (Read-LogSince 0) -match 'panels ready' } | Out-Null
    # The popups' page loads and the start's own work ends.
    Start-Sleep -Seconds 8
    $from = if (Test-Path $stallFile) { (Get-Item $stallFile).Length } else { 0 }
    foreach ($panel in $panels) {
        Write-Host "##[group]$($panel.Kind)"
        Test-Panel $panel.Kind $panel.Title $panel.Tile 'first time' $false
        Test-Panel $panel.Kind $panel.Title $panel.Tile 'again' $false
        Test-Panel $panel.Kind $panel.Title $panel.Tile 'with a busy browser' $true
        Write-Host '##[endgroup]'
    }
    # The hang detector's own word: it hears of anything over 250 ms,
    # whichever call it is in.
    Start-Sleep -Seconds 2
    $stalls = if ((Test-Path $stallFile) -and (Get-Item $stallFile).Length -gt $from) { Read-FileFrom $stallFile $from } else { '' }
    $count = [regex]::Matches($stalls, '(?m)^\[\d+\] ui stall: ').Count
    if ($count) { Write-Host $stalls }
    Assert ($count -eq 0) "the hang detector saw no stall while the panels opened ($count)"
} finally {
    Stop-Dock $dock $run.Process
    if ($languages) { try { Set-WinUserLanguageList $languages -Force -WarningAction SilentlyContinue } catch { Write-Host "The languages stay as they are: $($_.Exception.Message)" } }
    if ($env:GITHUB_STEP_SUMMARY) {
        "### Panels and the keyboard`n`n| Panel | Shown after (ms) | Browser answered (ms) | Dock's thread held (ms) |`n|---|---|---|---|`n$($script:rows -join "`n")`n" | Out-File -Append $env:GITHUB_STEP_SUMMARY
    }
}
$names = if ($script:unjudged.Count) { ": $($script:unjudged -join '; ')" } else { '' }
Write-Host "Panels and the keyboard: $($script:failures) failed, $($script:unjudged.Count) not judged$names"
# A case that judged nothing is no pass.
if ($script:failures -gt 0 -or $script:unjudged.Count -gt 0) { throw "$($script:failures) check(s) failed, $($script:unjudged.Count) not judged" }
