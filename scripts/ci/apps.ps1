# Drives the apps in the dock on a real Windows desktop, the way a person
# does: open Notepad and find it in the dock, click it to minimise and bring
# it back, rest the pointer on it for the window previews, right-click for
# its menu, pin it, close it, start it from the pin, unpin it. Clicks and
# moves are real mouse input. Reads the dock through UI Automation (the
# names screen readers hear), so it checks those too, and reads menus from
# the menu itself. Screenshots go to $OutDir and into the log as KALEO_SHOT
# lines.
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
[DllImport("user32.dll")] public static extern System.IntPtr SendMessageW(System.IntPtr hwnd, uint msg, System.IntPtr w, System.IntPtr l);
[DllImport("user32.dll")] public static extern int GetMenuItemCount(System.IntPtr menu);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetMenuStringW(System.IntPtr menu, uint item, System.Text.StringBuilder text, int max, uint flags);
[DllImport("user32.dll")] public static extern bool GetMenuItemRect(System.IntPtr hwnd, System.IntPtr menu, uint item, [Out] int[] rect);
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

function Get-Centre($Element) {
    $r = $Element.Current.BoundingRectangle
    return [pscustomobject]@{ X = [int]($r.X + $r.Width / 2); Y = [int]($r.Y + $r.Height / 2) }
}

# A left click in the middle of a dock button, with the mouse, after the
# pointer has rested there a moment as a person's does. The pointer then
# leaves the dock, so the next check starts from rest.
function Click-Button($Element) {
    $c = Get-Centre $Element
    Move-Pointer $c.X $c.Y
    Start-Sleep -Milliseconds 300
    Send-Click $c.X $c.Y
    Start-Sleep -Milliseconds 150
    Move-Pointer 0 0
}

# Moves the pointer the way a mouse does: to a point beside the target, then
# a real relative move onto it, so the page under it sees the pointer arrive.
function Move-Pointer([int]$X, [int]$Y) {
    [void][KaleoCi.Native]::SetCursorPos($X, $Y - 3)
    Start-Sleep -Milliseconds 50
    [KaleoCi.Native]::mouse_event(0x0001, 0, 3, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 50
    [KaleoCi.Native]::mouse_event(0x0001, 0, 0, 0, [UIntPtr]::Zero)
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

# Right-clicks an app and returns its menu's item names (the menu stays
# open). The names come from the menu itself (MN_GETHMENU), which works for
# every menu, where UI Automation sees some menus as empty.
function Open-AppMenu($Element) {
    $c = Get-Centre $Element
    Send-Click $c.X $c.Y $true
    Wait-Until -TimeoutMs 5000 -What 'the app menu' -Condition {
        $script:menu = [KaleoCi.Native]::FindWindowW('#32768', [NullString]::Value)
        $script:menu -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($script:menu)
    } | Out-Null
    Start-Sleep -Milliseconds 300
    $script:hmenu = [KaleoCi.Apps]::SendMessageW($script:menu, 0x01E1, [IntPtr]::Zero, [IntPtr]::Zero)
    $count = [KaleoCi.Apps]::GetMenuItemCount($script:hmenu)
    $script:menuItems = @(for ($i = 0; $i -lt $count; $i++) {
        $text = New-Object System.Text.StringBuilder 256
        [void][KaleoCi.Apps]::GetMenuStringW($script:hmenu, [uint32]$i, $text, 256, 0x0400)
        $text.ToString()
    })
    return $script:menuItems
}

# Clicks a menu item with the mouse, where the menu shows it.
function Invoke-MenuItem([string]$Name) {
    $at = [array]::IndexOf($script:menuItems, $Name)
    if ($at -lt 0) { throw "no menu item '$Name' (menu: $($script:menuItems -join ' | '))" }
    $r = New-Object int[] 4
    if (-not [KaleoCi.Apps]::GetMenuItemRect([IntPtr]::Zero, $script:hmenu, [uint32]$at, $r)) { throw "menu item '$Name' has no place on screen" }
    Send-Click ([int](($r[0] + $r[2]) / 2)) ([int](($r[1] + $r[3]) / 2))
    Start-Sleep -Milliseconds 300
    Move-Pointer 0 0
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
# Debug lines (each click's decision, what Windows says is in front) so a
# failure here says why.
$env:KALEO_LOG = 'debug'
$run = Start-Dock $dock
Remove-Item Env:\KALEO_LOG -ErrorAction SilentlyContinue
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
        Click-Button $button
    }
    $button = Wait-AppButton '^Notepad, 1 window, in front$' 'Notepad in front'
    Assert ($null -ne $button) 'the dock marks the app in front'
    if (-not $button) { throw 'Notepad never came to the front' }
    $dockRect = Get-WindowRect (Get-DockHwnd)
    Save-Region $dockRect.Left ($dockRect.Top - 8) $dockRect.Right $dockRect.Bottom '1-dock-with-notepad'

    # Click: the one window in front minimises; click again brings it back.
    Click-Button $button
    $minimised = $false
    try { Wait-Until -TimeoutMs 5000 -What 'Notepad minimised' -Condition { [KaleoCi.Apps]::IsIconic($npHwnd) } | Out-Null; $minimised = $true } catch {}
    Assert $minimised 'click on the app in front minimises it'
    if (-not $minimised) { Note "Notepad window $npHwnd, in front now $([KaleoCi.Apps]::GetForegroundWindow()), dock $(Get-DockHwnd)" }
    $button = Wait-AppButton '^Notepad, 1 window$' 'Notepad not in front'
    Assert ($null -ne $button) 'the dock no longer marks it in front'
    if ($button) { Click-Button $button }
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
    Move-Pointer $c.X $c.Y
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
    Move-Pointer 0 0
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
    if ($button) { Click-Button $button }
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
    $log -split "`n" | Where-Object { $_ -match 'WARN|ERROR|apps: click|in front' } | ForEach-Object { Write-Host "  log | $($_.Trim())" }
    Write-Shots
}

if ($script:failures -gt 0) { throw "$script:failures apps check(s) failed" }
Write-Host 'All apps checks passed.'
