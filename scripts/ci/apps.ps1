# Drives the apps in the dock on a real Windows desktop, the way a person
# does: open Notepad and find it in the dock, click it to minimise and bring
# it back, rest the pointer on it for the window previews, right-click for
# its menu, pin it, close it, start it from the pin, unpin it. Reads the
# dock through UI Automation (the names screen readers hear), so it checks
# those too. Screenshots go to $OutDir and into the log as KALEO_SHOT lines.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$OutDir
)
. $PSScriptRoot/Kaleo.ps1
. $PSScriptRoot/Win32.ps1
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -Namespace KaleoCi -Name Apps -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool IsIconic(System.IntPtr hwnd);
[DllImport("user32.dll")] public static extern System.IntPtr GetForegroundWindow();
'@

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$script:failures = 0
function Assert([bool]$Condition, [string]$What) {
    if ($Condition) { Write-Host "  ok   $What" } else { Write-Host "  FAIL $What"; $script:failures++ }
}
function Note([string]$What) { Write-Host "  note $What" }

$Uia = [Windows.Automation.AutomationElement]
$Tree = [Windows.Automation.TreeScope]

function Get-DockHwnd { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock') }
function Get-PreviewHwnd { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock previews') }

# The app buttons in the dock, as UI Automation sees them.
function Get-AppButtons {
    $hwnd = Get-DockHwnd
    if ($hwnd -eq [IntPtr]::Zero) { return @() }
    $root = $Uia::FromHandle($hwnd)
    $button = New-Object Windows.Automation.PropertyCondition($Uia::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
    return @($root.FindAll($Tree::Descendants, $button) | Where-Object { $_.Current.Name -ne '' })
}

function Find-AppButton([string]$Pattern) {
    return Get-AppButtons | Where-Object { $_.Current.Name -match $Pattern } | Select-Object -First 1
}

function Wait-AppButton([string]$Pattern, [string]$What, [int]$TimeoutMs = 10000) {
    $script:found = $null
    try {
        Wait-Until -TimeoutMs $TimeoutMs -What $What -Condition {
            $script:found = Find-AppButton $Pattern
            $null -ne $script:found
        } | Out-Null
    } catch {
        Write-Host "  (dock buttons now: $((Get-AppButtons | ForEach-Object { $_.Current.Name }) -join ' | '))"
    }
    return $script:found
}

function Invoke-Button($Element) {
    $Element.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
}

function Get-Centre($Element) {
    $r = $Element.Current.BoundingRectangle
    return [pscustomobject]@{ X = [int]($r.X + $r.Width / 2); Y = [int]($r.Y + $r.Height / 2) }
}

function Save-Region([int]$Left, [int]$Top, [int]$Right, [int]$Bottom, [string]$Name) {
    $bitmap = New-Object Drawing.Bitmap ($Right - $Left), ($Bottom - $Top)
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    $graphics.CopyFromScreen($Left, $Top, 0, 0, $bitmap.Size)
    $graphics.Dispose()
    $bitmap.Save((Join-Path $OutDir "$Name.png"), [Drawing.Imaging.ImageFormat]::Png)
    $bitmap.Dispose()
    Write-Host "  shot $Name ($($Right - $Left) x $($Bottom - $Top))"
}

function Save-Window([IntPtr]$Hwnd, [string]$Name, [int]$Margin = 0) {
    $r = Get-WindowRect $Hwnd
    Save-Region ($r.Left - $Margin) ($r.Top - $Margin) ($r.Right + $Margin) ($r.Bottom + $Margin) $Name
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

# Right-clicks an app and returns its menu's item names (the menu stays open).
function Open-AppMenu($Element) {
    $c = Get-Centre $Element
    Send-Click $c.X $c.Y $true
    Wait-Until -TimeoutMs 5000 -What 'the app menu' -Condition {
        $script:menu = [KaleoCi.Native]::FindWindowW('#32768', [NullString]::Value)
        $script:menu -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($script:menu)
    } | Out-Null
    Start-Sleep -Milliseconds 300
    $item = New-Object Windows.Automation.PropertyCondition($Uia::ControlTypeProperty, [Windows.Automation.ControlType]::MenuItem)
    $script:menuItems = @($Uia::FromHandle($script:menu).FindAll($Tree::Descendants, $item))
    return @($script:menuItems | ForEach-Object { $_.Current.Name })
}

function Invoke-MenuItem([string]$Name) {
    $item = $script:menuItems | Where-Object { $_.Current.Name -eq $Name } | Select-Object -First 1
    if (-not $item) { throw "no menu item '$Name'" }
    Invoke-Button $item
    Start-Sleep -Milliseconds 300
}

function Get-Settings { Get-Content (Join-Path $script:DataDir 'settings.json') -Raw | ConvertFrom-Json }
function Test-NotepadPinned {
    @((Get-Settings).apps.pinned | Where-Object { $_.identity.exe -match 'notepad\.exe$' -or $_.name -match '^Notepad' }).Count -gt 0
}

function Get-NotepadWindows {
    @(Get-Process notepad -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne [IntPtr]::Zero })
}

Start-Process -FilePath $Installer -ArgumentList '/S' -Wait
$dock = Find-InstalledDock
Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
$logStart = Get-LogLength
$run = Start-Dock $dock
Start-Sleep -Seconds 2
$log = Read-LogSince $logStart
$log -split "`n" | Where-Object { $_ -match 'apps: ready|pins imported|pinned apps|window previews ready' } | ForEach-Object { Write-Host "  log | $($_.Trim())" }
Write-Host "  dock at start: $((Get-AppButtons | ForEach-Object { $_.Current.Name }) -join ' | ')"

try {
    # Open: Notepad appears with one window, in front.
    $np = Start-Process notepad -PassThru
    Wait-Until -TimeoutMs 10000 -What 'Notepad window' -Condition { $np.Refresh(); $np.MainWindowHandle -ne [IntPtr]::Zero } | Out-Null
    $npHwnd = $np.MainWindowHandle
    $button = Wait-AppButton '^Notepad, 1 window' 'Notepad in the dock'
    Assert ($null -ne $button) "Notepad shows in the dock with 1 window ($(if ($button) { $button.Current.Name }))"
    if (-not $button) { throw 'no Notepad in the dock' }
    if ($button.Current.Name -notmatch 'in front$') {
        # Windows gave the focus elsewhere: a click brings it forward.
        Note 'Notepad opened behind another window; clicking it in the dock'
        Invoke-Button $button
    }
    $button = Wait-AppButton '^Notepad, 1 window, in front$' 'Notepad in front'
    Assert ($null -ne $button) 'the dock marks the app in front'
    if (-not $button) { throw 'Notepad never came to the front' }
    $dockRect = Get-WindowRect (Get-DockHwnd)
    Save-Region $dockRect.Left ($dockRect.Top - 8) $dockRect.Right $dockRect.Bottom '1-dock-with-notepad'

    # Click: the one window in front minimises; click again brings it back.
    Invoke-Button $button
    $minimised = $false
    try { Wait-Until -TimeoutMs 5000 -What 'Notepad minimised' -Condition { [KaleoCi.Apps]::IsIconic($npHwnd) } | Out-Null; $minimised = $true } catch {}
    Assert $minimised 'click on the app in front minimises it'
    $button = Wait-AppButton '^Notepad, 1 window$' 'Notepad not in front'
    Assert ($null -ne $button) 'the dock no longer marks it in front'
    if ($button) { Invoke-Button $button }
    $restored = $false
    try { Wait-Until -TimeoutMs 5000 -What 'Notepad restored' -Condition { -not [KaleoCi.Apps]::IsIconic($npHwnd) } | Out-Null; $restored = $true } catch {}
    Assert $restored 'click again restores it'
    Start-Sleep -Milliseconds 500
    $front = [KaleoCi.Apps]::GetForegroundWindow() -eq $npHwnd
    if ($front) { Assert $true 'and brings it to the front' } else { Note 'Notepad restored but Windows kept another window in front (foreground lock on the runner)' }

    # A second window: the label counts both.
    $np2 = Start-Process notepad -PassThru
    Wait-Until -TimeoutMs 10000 -What 'second Notepad window' -Condition { $np2.Refresh(); $np2.MainWindowHandle -ne [IntPtr]::Zero } | Out-Null
    $button = Wait-AppButton '^Notepad, 2 windows' 'Notepad with 2 windows'
    Assert ($null -ne $button) "two windows group under one app ($(if ($button) { $button.Current.Name }))"

    # Previews: rest the pointer on the app.
    $c = Get-Centre $button
    [void][KaleoCi.Native]::SetCursorPos($c.X, $c.Y - 2)
    Start-Sleep -Milliseconds 100
    [void][KaleoCi.Native]::SetCursorPos($c.X, $c.Y)
    $shown = $false
    try {
        Wait-Until -TimeoutMs 5000 -What 'window previews' -Condition {
            $p = Get-PreviewHwnd
            $p -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($p)
        } | Out-Null
        $shown = $true
    } catch {}
    Assert $shown 'resting on the app opens its window previews'
    if ($shown) {
        Start-Sleep -Milliseconds 400
        $preview = Get-WindowRect (Get-PreviewHwnd)
        $dockRect = Get-WindowRect (Get-DockHwnd)
        Assert ($preview.Bottom -le $dockRect.Top) "previews sit above the dock (previews end at $($preview.Bottom), dock starts at $($dockRect.Top))"
        Assert ($preview.Left -le $c.X -and $preview.Right -ge $c.X) 'previews are over the app'
        $tile = New-Object Windows.Automation.PropertyCondition($Uia::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
        $names = @($Uia::FromHandle((Get-PreviewHwnd)).FindAll($Tree::Descendants, $tile) | ForEach-Object { $_.Current.Name })
        Assert (@($names | Where-Object { $_ -match '^Show ' }).Count -eq 2) "one tile per window ($($names -join ' | '))"
        Save-Region ($preview.Left - 16) ($preview.Top - 16) ($preview.Right + 16) ($dockRect.Bottom) '2-previews'
    }
    [void][KaleoCi.Native]::SetCursorPos(0, 0)
    $hidden = $false
    try {
        Wait-Until -TimeoutMs 3000 -What 'previews closed' -Condition {
            $p = Get-PreviewHwnd
            $p -eq [IntPtr]::Zero -or -not [KaleoCi.Native]::IsWindowVisible($p)
        } | Out-Null
        $hidden = $true
    } catch {}
    Assert $hidden 'leaving closes the previews'
    $np2.CloseMainWindow() | Out-Null
    Wait-Until -TimeoutMs 5000 -What 'second Notepad closed' -Condition { $np2.HasExited } | Out-Null

    # Menu: right-click, pin.
    $button = Wait-AppButton '^Notepad, 1 window' 'Notepad with 1 window'
    $items = Open-AppMenu $button
    Write-Host "  menu: $($items -join ' | ')"
    $menuRect = Get-WindowRect $script:menu
    Save-Region ($menuRect.Left - 8) ($menuRect.Top - 8) ($menuRect.Right + 8) ($menuRect.Bottom + 8) '3-app-menu'
    Assert ($items -contains 'Pin to dock') 'the menu offers Pin to dock'
    Assert ($items -contains 'Close window') 'the menu offers Close window'
    Invoke-MenuItem 'Pin to dock'
    $pinned = $false
    try { Wait-Until -TimeoutMs 5000 -What 'pin saved' -Condition { Test-NotepadPinned } | Out-Null; $pinned = $true } catch {}
    Assert $pinned 'Pin to dock saves the pin in settings.json'

    # Close it: a pinned app stays, without the running dot.
    $np.CloseMainWindow() | Out-Null
    Wait-Until -TimeoutMs 5000 -What 'Notepad closed' -Condition { $np.HasExited } | Out-Null
    $button = Wait-AppButton '^Notepad$' 'pinned Notepad, not running'
    Assert ($null -ne $button) 'a pinned app stays in the dock when closed'

    # Click the pin: it starts.
    if ($button) { Invoke-Button $button }
    $started = $false
    try { Wait-Until -TimeoutMs 10000 -What 'Notepad started from its pin' -Condition { (Get-NotepadWindows).Count -gt 0 } | Out-Null; $started = $true } catch {}
    Assert $started 'clicking a pinned app starts it'
    $button = Wait-AppButton '^Notepad, 1 window' 'Notepad running again'
    $dockRect = Get-WindowRect (Get-DockHwnd)
    Save-Region $dockRect.Left ($dockRect.Top - 8) $dockRect.Right $dockRect.Bottom '4-dock-pinned-running'

    # Unpin while it runs: it stays (running) but is no longer saved.
    $items = Open-AppMenu $button
    Assert ($items -contains 'Unpin from dock') 'a pinned app offers Unpin from dock'
    Invoke-MenuItem 'Unpin from dock'
    $unpinned = $false
    try { Wait-Until -TimeoutMs 5000 -What 'pin removed' -Condition { -not (Test-NotepadPinned) } | Out-Null; $unpinned = $true } catch {}
    Assert $unpinned 'Unpin from dock removes the pin from settings.json'

    # Close from the menu: the app leaves the dock.
    $button = Wait-AppButton '^Notepad, 1 window' 'Notepad running'
    $items = Open-AppMenu $button
    Invoke-MenuItem 'Close window'
    $gone = $false
    try {
        Wait-Until -TimeoutMs 8000 -What 'Notepad gone from the dock' -Condition { $null -eq (Find-AppButton '^Notepad') } | Out-Null
        $gone = $true
    } catch {}
    Assert $gone 'Close window closes it, and an unpinned app leaves the dock'
} catch {
    Write-Host "  FAIL $($_.Exception.Message)"
    $script:failures++
} finally {
    Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
    [void][KaleoCi.Native]::SetCursorPos(0, 0)
    Stop-Dock $dock $run.Process
    Start-Sleep -Seconds 2
    Assert (Test-TaskbarVisible) 'taskbar is back after quitting'
    $log = Read-LogSince $logStart
    $log -split "`n" | Where-Object { $_ -match 'WARN|ERROR' } | ForEach-Object { Write-Host "  log | $($_.Trim())" }
    Write-Shots
}

if ($script:failures -gt 0) { throw "$script:failures apps check(s) failed" }
Write-Host 'All apps checks passed.'
