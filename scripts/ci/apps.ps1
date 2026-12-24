# Drives the apps in the dock on a real Windows desktop, the way a person
# does: open Notepad and find it in the dock, click it to minimise and bring
# it back, rest the pointer on it for the window previews, right-click for
# its menu, pin it, close it, start it from the pin, unpin it; open the
# dock's own menu; take focus to the dock with its shortcut; flash a window
# for attention; start a slow app from its pin and click it again while it
# starts; then previews of 1, 3 and 9 windows over a bright and a dark
# window, scrolled with the wheel when they don't all fit. Menus must open
# fully above the dock, centred on their icon. The dock must never take the
# front from a click. Clicks and moves are real mouse input. Reads the dock through UI Automation (the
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
[DllImport("user32.dll")] public static extern bool ShowWindow(System.IntPtr hwnd, int how);
[DllImport("user32.dll")] public static extern System.IntPtr GetForegroundWindow();
[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, System.UIntPtr extra);
[StructLayout(LayoutKind.Sequential)]
public struct FLASHWINFO { public uint cbSize; public System.IntPtr hwnd; public uint dwFlags; public uint uCount; public uint dwTimeout; }
[DllImport("user32.dll")] public static extern bool FlashWindowEx(ref FLASHWINFO info);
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
# open), as UI Automation reads them from the menu's window.
function Open-AppMenu($Element) {
    $c = Get-Centre $Element
    return Open-ContextMenu $c.X $c.Y
}

# Opens Notepad windows until there are $Count.
# Each window opens its own file, so each tile has its own title and a
# scroll shows as a different set of titles in view.
$notes = Join-Path ([IO.Path]::GetTempPath()) 'kaleo-notes'
New-Item -ItemType Directory -Force -Path $notes | Out-Null
function Set-NotepadWindows([int]$Count) {
    while ((Get-NotepadWindows).Count -lt $Count) {
        $before = (Get-NotepadWindows).Count
        $file = Join-Path $notes "Window $($before + 1).txt"
        Set-Content -Path $file -Value '' -NoNewline
        Start-Process notepad -ArgumentList "`"$file`"" | Out-Null
        Wait-Until -TimeoutMs 10000 -What "Notepad window $($before + 1)" -Condition { (Get-NotepadWindows).Count -gt $before } | Out-Null
    }
}

function Test-PreviewsShown {
    $p = Get-PreviewHwnd
    return $p -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($p)
}

# Closes an open menu the way a click elsewhere does.
function Close-Menu {
    Send-Click 2 2
    Wait-Until -TimeoutMs 3000 -What 'menu closed' -Condition {
        -not [KaleoCi.Native]::IsWindowVisible($script:menuWindow)
    } | Out-Null
    Move-Pointer 0 0
}

# Presses keys together, then lets go in reverse, as fingers do.
function Send-Keys([byte[]]$Keys) {
    # The Windows key and the arrows are extended keys
    # (KEYEVENTF_EXTENDEDKEY); the others are the left-hand ones.
    # KEYEVENTF_KEYUP is 2.
    $extended = { param($key) if ($key -eq 0x5B -or ($key -ge 0x25 -and $key -le 0x28)) { 1 } else { 0 } }
    foreach ($key in $Keys) { [KaleoCi.Apps]::keybd_event($key, 0, (& $extended $key), [UIntPtr]::Zero); Start-Sleep -Milliseconds 30 }
    # A copy: Reverse turns the caller's own array round, and its next press with it.
    $up = [byte[]]$Keys.Clone()
    [array]::Reverse($up)
    foreach ($key in $up) { [KaleoCi.Apps]::keybd_event($key, 0, ((& $extended $key) -bor 2), [UIntPtr]::Zero); Start-Sleep -Milliseconds 30 }
}

# The UI Automation path from an element up to its window: what a screen
# reader sees around it.
function Get-UiaAncestry($Element) {
    $walker = [Windows.Automation.TreeWalker]::ControlViewWalker
    $chain = @()
    $at = $walker.GetParent($Element)
    while ($null -ne $at -and $chain.Count -lt 4) {
        $chain += [pscustomobject]@{ Type = $at.Current.ControlType.ProgrammaticName; Name = $at.Current.Name }
        $at = $walker.GetParent($at)
    }
    return $chain
}

# A dock app is a button in a list item of the list named "Apps".
function Test-AppInNamedList($Element) {
    $chain = @(Get-UiaAncestry $Element)
    Write-Host "  uia: $($Element.Current.ControlType.ProgrammaticName) '$($Element.Current.Name)' < $(($chain | ForEach-Object { "$($_.Type) '$($_.Name)'" }) -join ' < ')"
    return $Element.Current.ControlType -eq [Windows.Automation.ControlType]::Button -and
        $chain.Count -ge 2 -and $chain[0].Type -eq 'ControlType.ListItem' -and
        $chain[1].Type -eq 'ControlType.List' -and $chain[1].Name -eq 'Apps'
}

function Save-Dock([string]$Name) {
    $dockRect = Get-DockWindowRect
    Save-Region $dockRect.Left ($dockRect.Top - 8) $dockRect.Right $dockRect.Bottom $Name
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
# Two Windows settings the previews depend on: the wheel goes to the window
# under the pointer (MouseWheelRouting 2) and the blur behind the card
# (EnableTransparency 1).
$routing = (Get-ItemProperty 'HKCU:\Control Panel\Desktop' -Name MouseWheelRouting -ErrorAction SilentlyContinue).MouseWheelRouting
$transparency = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' -Name EnableTransparency -ErrorAction SilentlyContinue).EnableTransparency
Write-Host "  windows: MouseWheelRouting=$routing EnableTransparency=$transparency"
Write-Host "  dock at start: $((Get-AppButtons | ForEach-Object { $_.Current.Name }) -join ' | ')"
# The glass's top: the top of the dock window's shown part while the
# pointer is away from it (on the dock, its room for magnified icons shows too).
Move-Pointer 0 0
Start-Sleep -Milliseconds 600
$glassTop = (Get-DockWindowRect).Top
$scale = Get-DisplayScale
$menuGap = Get-FlyoutGap $scale
$sideGap = [int][math]::Round(8 * $scale)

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
    $dockRect = Get-DockWindowRect
    Save-Region $dockRect.Left ($dockRect.Top - 8) $dockRect.Right $dockRect.Bottom '1-dock-with-notepad'

    # Click: the one window in front minimises; click again brings it back.
    Click-Button $button
    $minimised = $false
    try { Wait-Until -TimeoutMs 5000 -What 'Notepad minimised' -Condition { [KaleoCi.Apps]::IsIconic($npHwnd) } | Out-Null; $minimised = $true } catch {}
    Assert $minimised 'click on the app in front minimises it'
    if (-not $minimised) { Note "Notepad window $npHwnd, in front now $([KaleoCi.Apps]::GetForegroundWindow()), dock $(Get-DockHwnd)" }
    # As on the taskbar, a click never makes the dock the active window, so
    # Windows hands the front to the next app (or the desktop), never to us.
    Assert ([KaleoCi.Apps]::GetForegroundWindow() -ne (Get-DockHwnd)) 'the dock does not take the front from the click'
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

    # A click on an app with several windows shows its previews; a second
    # click closes them (the pointer stays on the app, too briefly for the
    # hover to open them by itself).
    $c = Get-Centre $button
    Move-Pointer $c.X $c.Y
    Send-Click $c.X $c.Y
    $toggled = $false
    try { Wait-Until -TimeoutMs 3000 -What 'previews from a click' -Condition { Test-PreviewsShown } | Out-Null; $toggled = $true } catch {}
    Assert $toggled 'a click on an app with 2 windows shows its previews'
    Send-Click $c.X $c.Y
    $closed = $false
    try { Wait-Until -TimeoutMs 3000 -What 'previews closed by a second click' -Condition { -not (Test-PreviewsShown) } | Out-Null; $closed = $true } catch {}
    Assert $closed 'a second click closes them'
    Move-Pointer 0 0
    Wait-Until -TimeoutMs 3000 -What 'previews closed' -Condition { -not (Test-PreviewsShown) } | Out-Null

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
        $dockRect = Get-DockWindowRect
        # They sit the flyout gap off the glass, inside the dock window's
        # room for magnified icons but clear of the magnified icon itself
        # (44 px x 1.35, from 8 px inside the glass).
        $iconTop = $glassTop + [int][math]::Round(8 * $scale) - [int][math]::Ceiling(44 * 0.35 * $scale)
        Assert ($preview.Bottom -le $iconTop) "previews clear the magnified icon (previews end at $($preview.Bottom), the icon rises to $iconTop)"
        Assert ([math]::Abs($preview.Bottom - ($glassTop - $menuGap)) -le 1) "previews end $menuGap px above the glass (at $($glassTop - $menuGap), they end at $($preview.Bottom))"
        Assert ($preview.Left -le $c.X -and $preview.Right -ge $c.X) 'previews are over the app'
        $tile = New-Object Windows.Automation.PropertyCondition($Uia::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
        $names = @($Uia::FromHandle((Get-PreviewHwnd)).FindAll($Tree::Descendants, $tile) | ForEach-Object { $_.Current.Name })
        Assert (@($names | Where-Object { $_ -match '^Show ' }).Count -eq 2) "one tile per window ($($names -join ' | '))"
        Save-Region ($preview.Left - 16) ($preview.Top - 16) ($preview.Right + 16) ($dockRect.Bottom) '2-previews'
        # A right-click while they show: the menu opens and they close.
        $items = Open-AppMenu $button
        Assert (-not (Test-PreviewsShown)) "opening the app's menu closes the previews"
        Close-Menu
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
    $menuRect = Get-WindowRect $script:menuWindow
    $dockRect = Get-DockWindowRect
    Save-Region ([Math]::Max(0, $menuRect.Left - 48)) ($menuRect.Top - 8) ($menuRect.Right + 48) $dockRect.Bottom '3-app-menu'
    try { Assert-MenuClearOfDock $glassTop $menuGap 'app'; Assert $true "the app menu opens fully above the dock, $menuGap px away, on top" }
    catch { Assert $false "$_" }
    $iconX = (Get-Centre $button).X
    $menuX = [int](($menuRect.Left + $menuRect.Right) / 2)
    $monitor = Get-MonitorRect (Get-DockHwnd)
    $atEdge = $menuRect.Left -le $monitor.Left + $sideGap -or $menuRect.Right -ge $monitor.Right - $sideGap
    Assert ([Math]::Abs($menuX - $iconX) -le 1 -or $atEdge) "the app menu is centred over its icon (menu centre $menuX, icon $iconX)"
    Assert ($items -contains 'Pin to dock') 'the menu offers Pin to dock'
    Assert ($items -contains 'Close window') 'the menu offers Close window'
    Invoke-MenuItem 'Pin to dock'
    $pinned = $false
    try { Wait-Until -TimeoutMs 5000 -What 'pin saved' -Condition { Test-NotepadPinned } | Out-Null; $pinned = $true } catch {}
    Assert $pinned 'Pin to dock saves the pin in settings.json'

    # Close it: a pinned app stays, without the running dot.
    $np.CloseMainWindow() | Out-Null
    Wait-Until -TimeoutMs 5000 -What 'Notepad closed' -Condition { $np.HasExited } | Out-Null
    $button = Wait-AppButton '^Notepad, not running$' 'pinned Notepad, not running'
    Assert ($null -ne $button) 'a pinned app stays in the dock when closed'

    # Click the pin: it starts.
    if ($button) { Click-Button $button }
    $started = $false
    try { Wait-Until -TimeoutMs 10000 -What 'Notepad started from its pin' -Condition { (Get-NotepadWindows).Count -gt 0 } | Out-Null; $started = $true } catch {}
    Assert $started 'clicking a pinned app starts it'
    $button = Wait-AppButton '^Notepad, 1 window' 'Notepad running again'
    $dockRect = Get-DockWindowRect
    Save-Region $dockRect.Left ($dockRect.Top - 8) $dockRect.Right $dockRect.Bottom '4-dock-pinned-running'

    # Middle click starts another copy, as Shift+click does.
    $c = Get-Centre $button
    Move-Pointer $c.X $c.Y
    Start-Sleep -Milliseconds 150
    [KaleoCi.Native]::mouse_event(0x0020, 0, 0, 0, [UIntPtr]::Zero) # MIDDLEDOWN
    [KaleoCi.Native]::mouse_event(0x0040, 0, 0, 0, [UIntPtr]::Zero) # MIDDLEUP
    Move-Pointer 0 0
    $another = $false
    try { Wait-Until -TimeoutMs 10000 -What 'a second Notepad from a middle click' -Condition { (Get-NotepadWindows).Count -ge 2 } | Out-Null; $another = $true } catch {}
    Assert $another 'a middle click starts another copy'
    Get-NotepadWindows | Select-Object -Skip 1 | ForEach-Object { [void]$_.CloseMainWindow() }
    Wait-Until -TimeoutMs 8000 -What 'back to one Notepad' -Condition { (Get-NotepadWindows).Count -eq 1 } | Out-Null
    $button = Wait-AppButton '^Notepad, 1 window' 'Notepad with 1 window again'

    # Shift+right-click: the window menu, here for one window.
    $c = Get-Centre $button
    [KaleoCi.Apps]::keybd_event(0x10, 0, 0, [UIntPtr]::Zero) # Shift down
    try { $items = Open-ContextMenu $c.X $c.Y }
    finally { [KaleoCi.Apps]::keybd_event(0x10, 0, 2, [UIntPtr]::Zero) }
    Write-Host "  window menu: $($items -join ' | ')"
    Assert (($items -contains 'Minimise') -and ($items -contains 'Close window')) 'Shift+right-click opens the window menu'
    $npHwnd = (Get-NotepadWindows | Select-Object -First 1).MainWindowHandle
    Invoke-MenuItem 'Minimise'
    $minimised = $false
    try { Wait-Until -TimeoutMs 5000 -What 'Notepad minimised from the window menu' -Condition { [KaleoCi.Apps]::IsIconic($npHwnd) } | Out-Null; $minimised = $true } catch {}
    Assert $minimised 'Minimise in the window menu minimises it'
    $button = Wait-AppButton '^Notepad, 1 window' 'Notepad still running'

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

    # The dock's own menu, from the empty glass before the tray tiles.
    $dockRect = Get-DockWindowRect
    $at = Get-DockEmptyPoint
    $items = Open-ContextMenu $at.X $at.Y
    Write-Host "  dock menu: $($items -join ' | ')"
    Assert (($items -contains 'Copy diagnostics') -and ($items -contains 'Quit Kaleo Dock')) 'the dock menu offers Copy diagnostics and Quit'
    $menuRect = Get-WindowRect $script:menuWindow
    Save-Region ($menuRect.Left - 48) ($menuRect.Top - 8) ([Math]::Min($dockRect.Right, $menuRect.Right + 48)) $dockRect.Bottom '5-dock-menu'
    try { Assert-MenuClearOfDock $glassTop $menuGap 'dock'; Assert $true "the dock menu opens fully above the dock, $menuGap px away, on top" }
    catch { Assert $false "$_" }
    Close-Menu

    # The dock shortcut: focus goes to the app in front, which UI Automation
    # (so Narrator) reads as its name, window count and state, a button in
    # a list item of the list "Apps".
    $shortcutLog = @((Read-LogSince $logStart) -split "`n" | Where-Object { $_ -match 'shortcut: (focuses the dock|taken)|refused every dock shortcut' })
    $shortcutLog | ForEach-Object { Write-Host "  log | $($_.Trim())" }
    $registered = $shortcutLog | Where-Object { $_ -match 'focuses the dock' } | Select-Object -First 1
    Assert ($null -ne $registered) 'the dock has a shortcut'
    Set-NotepadWindows 1
    $button = Wait-AppButton '^Notepad, 1 window' 'Notepad with 1 window'
    if ($button -and $button.Current.Name -notmatch 'in front') { Click-Button $button }
    $button = Wait-AppButton '^Notepad, 1 window, in front' 'Notepad in front'
    $npHwnd = (Get-NotepadWindows)[0].MainWindowHandle
    # VK_LWIN, VK_MENU (Alt), VK_CONTROL, D
    $keys = if ($registered -match 'Ctrl\+Win\+Alt\+D') { [byte[]](0x11, 0x5B, 0x12, 0x44) } else { [byte[]](0x5B, 0x12, 0x44) }
    Write-Host "  pressing $(if ($keys.Count -eq 4) { 'Ctrl+Win+Alt+D' } else { 'Win+Alt+D' })"
    $focusLog = Get-LogLength
    Send-Keys $keys
    $script:focused = $null
    try {
        Wait-Until -TimeoutMs 3000 -What 'focus in the dock' -Condition {
            $script:focused = [Windows.Automation.AutomationElement]::FocusedElement
            $null -ne $script:focused -and $script:focused.Current.NativeWindowHandle -eq 0 -and $script:focused.Current.Name -match '^Notepad, '
        } | Out-Null
    } catch {}
    (Read-LogSince $focusLog) -split "`n" | Where-Object { $_ -match 'shortcut' } | ForEach-Object { Write-Host "  log | $($_.Trim())" }
    $name = if ($script:focused) { $script:focused.Current.Name } else { '(nothing)' }
    Assert ($name -match '^Notepad, 1 window') "the shortcut takes focus to the app in front (focused: $name)"
    if ($script:focused) {
        Assert (Test-AppInNamedList $script:focused) 'the focused app is a button in a list item of the list "Apps"'
    }
    Assert ([KaleoCi.Apps]::GetForegroundWindow() -eq (Get-DockHwnd)) 'the shortcut brings the dock to the front'
    Save-Dock '7-shortcut-focus'

    # Attention: Notepad flashes while the dock has the focus. The slot
    # glows (never the focus ring's look) and reads "wants attention".
    # Focus moves one app left first, so the shot shows the focus ring and
    # the attention glow side by side.
    Send-Keys ([byte[]](0x25)) # Left
    Start-Sleep -Milliseconds 300
    $left = [Windows.Automation.AutomationElement]::FocusedElement
    Write-Host "  focus moved to: $(if ($left) { $left.Current.Name })"
    $flash = New-Object KaleoCi.Apps+FLASHWINFO
    $flash.cbSize = [Runtime.InteropServices.Marshal]::SizeOf([type][KaleoCi.Apps+FLASHWINFO])
    $flash.hwnd = $npHwnd
    $flash.dwFlags = 0x0E # FLASHW_TRAY | FLASHW_TIMERNOFG: until it comes to the front
    [void][KaleoCi.Apps]::FlashWindowEx([ref]$flash)
    $button = Wait-AppButton '^Notepad, 1 window.*wants attention' 'Notepad wants attention' 5000
    Assert ($null -ne $button) "a flashing window reads as wanting attention ($(if ($button) { $button.Current.Name }))"
    Move-Pointer 0 0
    Start-Sleep -Milliseconds 400
    Save-Dock '8-attention'
    if ($button) {
        Click-Button $button
        Start-Sleep -Milliseconds 400
        if ([KaleoCi.Apps]::IsIconic($npHwnd)) { Click-Button (Wait-AppButton '^Notepad' 'Notepad') }
        $cleared = $false
        try {
            Wait-Until -TimeoutMs 5000 -What 'attention cleared' -Condition {
                $b = Find-AppButton '^Notepad'
                $null -ne $b -and $b.Current.Name -notmatch 'wants attention'
            } | Out-Null
            $cleared = $true
        } catch {}
        Assert $cleared 'opening the app clears its attention'
    }
    Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force

    # Launching: an app slow to show a window, started from its pin, reads
    # "starting" and pulses; more plain clicks while it starts open nothing.
    $slowDir = Join-Path ([IO.Path]::GetTempPath()) 'kaleo-slow'
    New-Item -ItemType Directory -Force -Path $slowDir | Out-Null
    $slowSource = Join-Path $slowDir 'SlowStart.cs'
    $slowExe = Join-Path $slowDir 'SlowStart.exe'
    Set-Content -Path $slowSource -Value @"
using System.Reflection;
using System.Threading;
using System.Windows.Forms;
[assembly: AssemblyTitle("Slow Start")]
[assembly: AssemblyProduct("Slow Start")]
static class SlowStart {
    [System.STAThread]
    static void Main() {
        Thread.Sleep(6000);
        Application.Run(new Form { Text = "Slow Start", Width = 480, Height = 320 });
    }
}
"@
    $csc = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
    & $csc /nologo /target:winexe "/out:$slowExe" /r:System.Windows.Forms.dll $slowSource | Out-Host
    Assert (Test-Path $slowExe) 'built a test app that takes 6 s to show its window'
    $slowWindows = { @(Get-Process SlowStart -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne [IntPtr]::Zero }) }
    Start-Process $slowExe | Out-Null
    $button = Wait-AppButton '^Slow ?Start, 1 window' 'Slow Start in the dock' 15000
    Assert ($null -ne $button) "the slow app shows in the dock ($(if ($button) { $button.Current.Name }))"
    if ($button) {
        [void](Open-AppMenu $button)
        Invoke-MenuItem 'Pin to dock'
        Get-Process SlowStart -ErrorAction SilentlyContinue | Stop-Process -Force
        $button = Wait-AppButton '^Slow ?Start, not running$' 'pinned Slow Start, not running'
    }
    if ($button) {
        Click-Button $button
        $button = Wait-AppButton '^Slow ?Start, starting$' 'Slow Start starting' 3000
        Assert ($null -ne $button) 'a pinned app started from the dock reads "starting" until its window shows'
        Start-Sleep -Milliseconds 300
        Save-Dock '9-launching'
        if ($button) {
            Click-Button $button
            Click-Button $button
        }
        $shown = $false
        try { Wait-Until -TimeoutMs 15000 -What 'Slow Start window' -Condition { (& $slowWindows).Count -gt 0 } | Out-Null; $shown = $true } catch {}
        Assert $shown 'the slow app shows its window'
        Start-Sleep -Seconds 2
        $copies = @(Get-Process SlowStart -ErrorAction SilentlyContinue).Count
        Assert ($copies -eq 1) "clicks while it starts open no more copies ($copies running)"
        $button = Wait-AppButton '^Slow ?Start, 1 window' 'Slow Start running'
        Assert ($null -ne $button -and $button.Current.Name -notmatch 'starting') "its first window ends the starting state ($(if ($button) { $button.Current.Name }))"
        if ($button) {
            [void](Open-AppMenu $button)
            Invoke-MenuItem 'Unpin from dock'
        }
    }
    Get-Process SlowStart -ErrorAction SilentlyContinue | Stop-Process -Force

    # A program the Start menu doesn't list (a portable app): the dock names
    # it as Windows does, by its description, not its file name.
    $probeSource = Join-Path $slowDir 'NameProbe.cs'
    $probeExe = Join-Path $slowDir 'kaleoprobe3.exe'
    Set-Content -Path $probeSource -Value @"
using System.Reflection;
using System.Windows.Forms;
[assembly: AssemblyTitle("Kaleo Name Probe")]
static class NameProbe {
    [System.STAThread]
    static void Main(string[] args) { Application.Run(new Form { Text = args.Length > 0 ? "" : "Probe window", Width = 480, Height = 320 }); }
}
"@
    & $csc /nologo /target:winexe "/out:$probeExe" /r:System.Windows.Forms.dll $probeSource | Out-Host
    Assert (Test-Path $probeExe) 'built a portable test app: file kaleoprobe3.exe, description "Kaleo Name Probe"'
    Start-Process $probeExe | Out-Null
    $button = Wait-AppButton '^Kaleo Name Probe, 1 window' 'the portable app in the dock, by its description' 15000
    Assert ($null -ne $button) "a portable app is named by its description ($(if ($button) { $button.Current.Name } else { (Get-AppButtons | ForEach-Object { $_.Current.Name }) -join ' | ' }))"
    Assert ($null -eq (Find-AppButton '^kaleoprobe3')) 'never by its file name'
    Get-Process kaleoprobe3 -ErrorAction SilentlyContinue | Stop-Process -Force
    Wait-Until -TimeoutMs 10000 -What 'the portable app out of the dock' -Condition { $null -eq (Find-AppButton '^Kaleo Name Probe') } | Out-Null

    # KD-171: a window without a title. The taskbar shows it, so the dock
    # does, by its app's name; minimised, a click brings it back.
    $bare = Start-Process $probeExe -ArgumentList 'untitled' -PassThru
    $button = Wait-AppButton '^Kaleo Name Probe, 1 window' 'a window without a title in the dock' 15000
    Assert ($null -ne $button) "a window without a title shows in the dock ($(if ($button) { $button.Current.Name } else { (Get-AppButtons | ForEach-Object { $_.Current.Name }) -join ' | ' }))"
    if ($button) {
        $bare.Refresh()
        $bareHwnd = $bare.MainWindowHandle
        Assert ($bareHwnd -ne [IntPtr]::Zero -and $bare.MainWindowTitle -eq '') 'it really has no title'
        [void][KaleoCi.Apps]::ShowWindow($bareHwnd, 6)
        Wait-Until -TimeoutMs 5000 -What 'the window minimised' -Condition { [KaleoCi.Apps]::IsIconic($bareHwnd) } | Out-Null
        Start-Sleep -Milliseconds 500
        $button = Wait-AppButton '^Kaleo Name Probe, 1 window' 'it stays in the dock while minimised'
        Assert ($null -ne $button) 'minimised, it stays in the dock'
        if ($button) {
            Click-Button $button
            $back = $false
            try { Wait-Until -TimeoutMs 5000 -What 'the window back' -Condition { -not [KaleoCi.Apps]::IsIconic($bareHwnd) } | Out-Null; $back = $true } catch {}
            Assert $back 'a click brings it back'
        }
        Save-Dock '5-untitled-window'
    }
    Get-Process kaleoprobe3 -ErrorAction SilentlyContinue | Stop-Process -Force

    # Previews with 1, 3 and 9 windows, over a bright and a dark window.
    $areaLeft = (Get-MonitorRect (Get-DockHwnd)).Left
    $areaRight = (Get-MonitorRect (Get-DockHwnd)).Right
    $sideMargin = [int][math]::Round(12 * $scale)
    foreach ($count in 1, 3, 9) {
        Set-NotepadWindows $count
        $label = if ($count -eq 1) { '^Notepad, 1 window' } else { "^Notepad, $count windows" }
        foreach ($backdrop in @(@{ Name = 'light'; Color = '#FFFFFF' }, @{ Name = 'dark'; Color = '#000000' })) {
            $behind = Start-Backdrop $backdrop.Color
            try {
                $button = Wait-AppButton $label "Notepad with $count windows"
                if (-not $button) { Assert $false "Notepad shows $count windows"; continue }
                $c = Get-Centre $button
                Move-Pointer $c.X $c.Y
                $shown = $false
                try { Wait-Until -TimeoutMs 5000 -What 'window previews' -Condition { Test-PreviewsShown } | Out-Null; $shown = $true } catch {}
                Assert $shown "previews of $count windows over a $($backdrop.Name) window"
                if (-not $shown) { continue }
                Start-Sleep -Milliseconds 700
                $card = Get-WindowRect (Get-PreviewHwnd)
                $dockRect = Get-DockWindowRect
                $name = "6-previews-$count-$($backdrop.Name)"
                Save-Region ([Math]::Max($areaLeft, $card.Left - 24)) ($card.Top - 24) ([Math]::Min($areaRight, $card.Right + 24)) $dockRect.Bottom $name
                Assert ($card.Left -ge $areaLeft + $sideMargin - 1 -and $card.Right -le $areaRight - $sideMargin + 1) "the card stays $sideMargin px inside the screen ($($card.Left)-$($card.Right) of $areaLeft-$areaRight)"
                if ($count -eq 9) {
                    $tile = New-Object Windows.Automation.PropertyCondition($Uia::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
                    $before = @($Uia::FromHandle((Get-PreviewHwnd)).FindAll($Tree::Descendants, $tile) | ForEach-Object { $_.Current.Name } | Where-Object { $_ -match '^Show ' })
                    Write-Host "  in view: $($before -join ' | ')"
                    # Onto the card, then one notch of the wheel: one tile on.
                    $cardLog = Get-LogLength
                    Move-Pointer ([int](($card.Left + $card.Right) / 2)) ([int](($card.Top + $card.Bottom) / 2))
                    Start-Sleep -Milliseconds 200
                    $wheelLog = Get-LogLength
                    [KaleoCi.Native]::mouse_event(0x0800, 0, 0, [uint32]::MaxValue - 119, [UIntPtr]::Zero) # MOUSEEVENTF_WHEEL, -120
                    Start-Sleep -Milliseconds 700
                    (Read-LogSince $wheelLog) -split "`n" | Where-Object { $_ -match 'previews: ' } | ForEach-Object { Write-Host "  log | $($_.Trim())" }
                    $after = @($Uia::FromHandle((Get-PreviewHwnd)).FindAll($Tree::Descendants, $tile) | ForEach-Object { $_.Current.Name } | Where-Object { $_ -match '^Show ' })
                    Write-Host "  in view after a wheel notch: $($after -join ' | ')"
                    if ($before.Count -lt 9) {
                        $scrolled = $before.Count -eq $after.Count -and ($after -join '|') -ne ($before -join '|')
                        if (-not $scrolled) {
                            # What happened from the pointer reaching the card on.
                            Write-Host "  previews shown now: $(Test-PreviewsShown)"
                            (Read-LogSince $cardLog) -split "`n" | Where-Object { $_.Trim() } | ForEach-Object { Write-Host "  log since the card | $($_.Trim())" }
                        }
                        Assert $scrolled 'the wheel scrolls the previews by a whole tile'
                    } else {
                        Note 'all 9 tiles fit on this screen; no scrolling to check'
                    }
                    Save-Region ([Math]::Max($areaLeft, $card.Left - 24)) ($card.Top - 24) ([Math]::Min($areaRight, $card.Right + 24)) $dockRect.Bottom "$name-scrolled"
                }
                Move-Pointer 0 0
                try { Wait-Until -TimeoutMs 3000 -What 'previews closed' -Condition { -not (Test-PreviewsShown) } | Out-Null } catch {}
            } finally {
                Stop-Process -Id $behind.Id -Force -ErrorAction SilentlyContinue
                Start-Sleep -Milliseconds 300
            }
        }
    }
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
    $log -split "`n" | Where-Object { $_ -match 'WARN|ERROR|apps: click|in front|attention' } | ForEach-Object { Write-Host "  log | $($_.Trim())" }
    Write-Shots
}

# KD-062: another program holds settings.json, alarms.json or both, or
# calendar.json (KD-076), as the dock starts. For a moment: the dock waits for it. For longer: that run says
# so once, whichever files it is, and writes nothing to them, and the next
# start has everything back.
Write-Host '== settings.json, alarms.json and calendar.json held by another program at the start'
$settingsFile = Join-Path $script:DataDir 'settings.json'
$alarmsFile = Join-Path $script:DataDir 'alarms.json'
$calendarFile = Join-Path $script:DataDir 'calendar.json'
# alarms.json as the dock writes it, with alarms of widget 5, which no
# settings here have. $At is in seconds from now.
function Set-Alarms([int[]]$At) {
    $now = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
    $id = 0
    $coming = @($At | ForEach-Object { $id++; @{ at = $now + 1000 * [long]$_; widget = 5; id = $id; name = 'Test' } })
    [IO.File]::WriteAllText($alarmsFile, (@{ coming = $coming; missed = @() } | ConvertTo-Json -Depth 4 -Compress))
}
$run = $null
$settingsBefore = $null
try {
    $hash = (Get-FileHash $settingsFile).Hash
    $pins = @((Get-Content $settingsFile -Raw | ConvertFrom-Json).apps.pinned).Count
    Write-Host "  $pins pinned apps in the file"
    $cases = @(
        @{ Name = 'settings for 2 s'; Files = @($settingsFile); Seconds = 2; Told = 0; Rings = $false }
        @{ Name = 'settings for the whole start'; Files = @($settingsFile); Seconds = 90; Told = 1; Rings = $true; Says = 'Settings'; Shot = '7-settings-not-read' }
        @{ Name = 'alarms for the whole start'; Files = @($alarmsFile); Seconds = 90; Told = 1; Rings = $false; Says = 'Alarms'; Shot = '7-alarms-not-read' }
        @{ Name = 'both for the whole start'; Files = @($settingsFile, $alarmsFile); Seconds = 90; Told = 1; Rings = $false; Says = 'Settings, Alarms|Alarms, Settings'; Shot = '7-both-not-read' }
        @{ Name = 'calendar for the whole start'; Files = @($calendarFile); Seconds = 90; Told = 1; Rings = $false; Says = 'Calendar'; Shot = '7-calendar-not-read' }
    )
    # Nothing answers there: no address ends in .example.
    [IO.File]::WriteAllText($calendarFile, '{"link":"https://fieldnote.example/a.ics"}')
    $calendarHash = (Get-FileHash $calendarFile).Hash
    foreach ($case in $cases) {
        # With both other files read, an alarm no widget has is let go.
        $alarmsStay = $case.Told -and $case.Says -ne 'Calendar'
        if ($alarmsStay) {
            Set-Alarms 40
            $alarmsHash = (Get-FileHash $alarmsFile).Hash
        }
        $since = Get-LogLength
        # Nobody else can open it, as while a backup or a virus scan runs.
        # A process of its own holds it: Start-Dock waits for the dock.
        $free = Join-Path $OutDir 'free.txt'
        Remove-Item $free, "$free.held", "$free.go" -ErrorAction SilentlyContinue
        $holder = Start-Process pwsh -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-Command', "`"`$f = @($(($case.Files | ForEach-Object { "'$_'" }) -join ', ')) | ForEach-Object { [IO.File]::Open(`$_, 'Open', 'Read', 'None') }; Set-Content '$free.held' x; while (-not (Test-Path '$free.go')) { Start-Sleep -Milliseconds 20 }; `$t = [Diagnostics.Stopwatch]::StartNew(); while (-not (Test-Path '$free') -and `$t.Elapsed.TotalSeconds -lt $($case.Seconds)) { Start-Sleep -Milliseconds 20 }; `$f | ForEach-Object { `$_.Dispose() }`""
        try {
            Wait-Until -TimeoutMs 20000 -What 'the file held' -Condition { Test-Path "$free.held" } | Out-Null
            # The time counts from here, right before the dock starts.
            Set-Content "$free.go" x
            $run = Start-Dock $dock
            if ($case.Rings) {
                # An alarm that was set still rings, and says so (KD-063).
                Wait-Until -TimeoutMs 60000 -What 'the alarm' -Condition { (Read-LogSince $since) -match 'ringing=1' } | Out-Null
                Start-Sleep -Milliseconds 700
                $screen = Get-DisplayResolution
                Save-Region 0 0 $screen.Width $screen.Height '7-alarm-settings-not-read'
            }
            if ($case.Told) {
                Wait-Until -TimeoutMs 20000 -What 'the toast' -Condition { (Read-LogSince $since) -match "the user was told that they couldn't be read" } | Out-Null
                Start-Sleep -Milliseconds 700
                $screen = Get-DisplayResolution
                Save-Region 0 0 $screen.Width $screen.Height $case.Shot
                # A second toast would come within seconds of the first.
                Start-Sleep -Seconds 6
            } else { Start-Sleep -Seconds 8 }
        } finally {
            Set-Content $free, "$free.go" x
            if (-not $holder.WaitForExit(5000)) { $holder.Kill() }
        }
        Stop-Dock $dock $run.Process
        $run = $null
        $log = Read-LogSince $since
        $told = [regex]::Matches($log, "the user was told that they couldn't be read").Count
        Assert ($told -eq $case.Told) "held $($case.Name): the toast shows $($case.Told) time(s), not $told"
        if ($case.Told) { Assert ($log -match "files=\[($($case.Says))\]") "held $($case.Name): it is about $($case.Says)" }
        Assert ((Get-FileHash $settingsFile).Hash -eq $hash) "held $($case.Name): settings.json is as it was"
        Assert ((Get-FileHash $calendarFile).Hash -eq $calendarHash) "held $($case.Name): calendar.json is as it was"
        Assert (@(Get-ChildItem $script:DataDir -Filter 'settings.corrupt-*').Count -eq 0) "held $($case.Name): it isn't put aside as damaged"
        Assert (Test-TaskbarVisible) "held $($case.Name): the taskbar is back after quitting"
        if ($alarmsStay) {
            Assert ((Test-Path $alarmsFile) -and (Get-FileHash $alarmsFile).Hash -eq $alarmsHash) "held $($case.Name): alarms.json is as it was"
        }
    }

    Write-Host '== settings.json from a newer version, with an alarm of a widget this one cannot see'
    $settingsBefore = [IO.File]::ReadAllBytes($settingsFile)
    $newer = Get-Content $settingsFile -Raw | ConvertFrom-Json
    $newer.version = 99
    $newer | Add-Member later 'x'
    [IO.File]::WriteAllText($settingsFile, ($newer | ConvertTo-Json -Depth 20))
    $newerBytes = [IO.File]::ReadAllBytes($settingsFile)
    # One was due an hour ago: noting it as missed writes the file anew.
    Set-Alarms -3600, 86400
    $since = Get-LogLength
    $run = Start-Dock $dock
    Wait-Until -TimeoutMs 20000 -What 'the missed alarm' -Condition { (Read-LogSince $since) -match 'missed=1' } | Out-Null
    # KD-064: said once, a few seconds after the dock is there.
    Wait-Until -TimeoutMs 20000 -What 'the newer-settings toast' -Condition { (Read-LogSince $since) -match 'the user was told that they are from a newer version' } | Out-Null
    Start-Sleep -Milliseconds 700
    $screen = Get-DisplayResolution
    Save-Region 0 0 $screen.Width $screen.Height '7-settings-newer'
    Start-Sleep -Seconds 6
    Stop-Dock $dock $run.Process
    $run = $null
    $log = Read-LogSince $since
    $told = [regex]::Matches($log, 'the user was told that they are from a newer version').Count
    Assert ($told -eq 1) "newer settings: the toast shows once, not $told times"
    Assert ([regex]::Matches($log, "the user was told that they couldn't be read").Count -eq 0) "newer settings: it isn't called unreadable"
    Assert ([Convert]::ToBase64String([IO.File]::ReadAllBytes($settingsFile)) -eq [Convert]::ToBase64String($newerBytes)) 'newer settings: settings.json is as the newer version wrote it'
    $kept = if (Test-Path $alarmsFile) { Get-Content $alarmsFile -Raw | ConvertFrom-Json } else { $null }
    Assert (@($kept.coming).Count -eq 1 -and $kept.coming[0].widget -eq 5) 'newer settings: the alarm to come is still kept'
    Assert (@($kept.missed).Count -eq 1 -and $kept.missed[0].widget -eq 5) 'newer settings: the one that was missed is kept as missed'
    Assert (Test-TaskbarVisible) 'newer settings: the taskbar is back after quitting'
} catch {
    Write-Host "  FAIL $($_.Exception.Message)"
    $script:failures++
} finally {
    if ($run) { Stop-Dock $dock $run.Process }
    if ($settingsBefore) { [IO.File]::WriteAllBytes($settingsFile, $settingsBefore) }
    Remove-Item $alarmsFile, $calendarFile, (Join-Path $script:DataDir 'settings.v99.json') -ErrorAction SilentlyContinue
}

if ($script:failures -gt 0) { throw "$script:failures apps check(s) failed" }
Write-Host 'All apps checks passed.'
