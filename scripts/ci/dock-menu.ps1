# The dock's menu stays inside the work area, on every PR (the smoke job)
# and in the full tier: at 125% and 175%, its top and every row. On the
# owner's PC (125%, 1920 x 1200) it ran off the top of the screen with no
# way to scroll, when it still had a row for every widget.
param([Parameter(Mandatory)] [string]$Installer)
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"

$script:failures = 0
function Assert([bool]$Condition, [string]$What) {
    if ($Condition) { Write-Host "  ok   $What" } else { Write-Host "  FAIL $What"; $script:failures++ }
}

try { $dock = Find-InstalledDock } catch { $dock = $null }
if (-not $dock) {
    Start-Process -FilePath $Installer -ArgumentList '/S' -Wait
    $dock = Find-InstalledDock
}
$original = Get-DisplayResolution
[void](Set-DisplayResolution 1920 1080)
try {
    foreach ($percent in 125, 175) {
        Write-Host "== The dock's menu at ${percent}%"
        Set-DisplayScale $percent
        Start-Sleep -Seconds 2
        $run = Start-Dock $dock
        try {
            $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock')
            Wait-Until -TimeoutMs 15000 -What "the dock at ${percent}%" -Condition { [KaleoCi.Native]::GetDpiForWindow($hwnd) -eq [int]($percent * 96 / 100) } | Out-Null
            $at = Get-DockEmptyPoint
            $items = @(Open-ContextMenu $at.X $at.Y)
            Start-Sleep -Milliseconds 300
            $menu = Get-WindowRect (Get-MenuWindow)
            $work = New-Object KaleoCi.Native+RECT
            [void][KaleoCi.Native]::SystemParametersInfoW(0x30, 0, [ref]$work, 0) # SPI_GETWORKAREA
            Write-Host "  $($items.Count) rows; menu $($menu.Left),$($menu.Top)-$($menu.Right),$($menu.Bottom); work area from $($work.Top)"
            Assert ($menu.Top -ge $work.Top) "${percent}%: the menu's top is inside the work area"
            $outside = @(Get-MenuRows | Where-Object {
                    $r = $_.Current.BoundingRectangle
                    $r.IsEmpty -or $r.Top -lt $menu.Top - 1 -or $r.Bottom -gt $menu.Bottom + 1
                } | ForEach-Object { $_.Current.Name })
            Assert ($outside.Count -eq 0) "${percent}%: every row is inside the menu$(if ($outside) { ", not $($outside -join ', ')" })"
            $pages = @($items | Where-Object { $_ -in 'Widgets', 'Scenes', 'Settings' }) -join ', '
            Assert ($pages -eq 'Widgets, Scenes, Settings') "${percent}%: Settings' pages are in it in this order ($pages)"
            Assert (-not ($items -match '^Add .* widget$')) "${percent}%: widgets are added in the library, not here ($($items -join ' | '))"
        } catch {
            Assert $false "${percent}%: $($_.Exception.Message)"
        } finally {
            Stop-Dock $dock $run.Process
        }
    }
} finally {
    Set-DisplayScale 100
    [void](Set-DisplayResolution $original.Width $original.Height)
}
if ($script:failures) { throw "$($script:failures) check(s) failed" }
