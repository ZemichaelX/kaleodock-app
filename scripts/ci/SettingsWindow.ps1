# KD-516: Kaleo's own Settings under the Island and behind the dock, handled
# as a person does it: opened from the dock's menu, dragged by its title bar
# with the mouse, minimised and closed with its own buttons. Loaded by
# island-look.ps1 and dock-over-windows.ps1, after Win32.ps1.
#
# Its drag is Kaleo's own (settings_window/win.rs), so Windows tells of no
# move that begins or ends, and MoveWindow would not try that.

function Get-SettingsWindow { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock settings') }

# $Name: a row of the dock's menu, or a pattern for one whose words change.
function Open-FromDockMenu([string]$Name, [string]$Title) {
    $at = Get-DockEmptyPoint
    [void](Open-ContextMenu $at.X $at.Y)
    $row = @($script:menuItems | Where-Object { $_ -match "^$Name$" })[0]
    if (-not $row) { throw "the dock's menu has no '$Name' ($($script:menuItems -join ' | '))" }
    Invoke-MenuItem $row
    $script:ownWindow = [IntPtr]::Zero
    Wait-Until -TimeoutMs 15000 -What "the window '$Title'" -Condition {
        $script:ownWindow = [KaleoCi.Native]::FindWindowW([NullString]::Value, $Title)
        if ($script:ownWindow -eq [IntPtr]::Zero -or -not [KaleoCi.Native]::IsWindowVisible($script:ownWindow)) { return $false }
        # Clipped to nothing until its page has drawn: a click goes past it.
        $r = Get-WindowRect $script:ownWindow
        (Get-WindowAtPoint ([int](($r.Left + $r.Right) / 2)) ([int](($r.Top + $r.Bottom) / 2))) -eq $script:ownWindow
    } | Out-Null
    Start-Sleep -Milliseconds 600
    return $script:ownWindow
}
function Open-Settings { Open-FromDockMenu 'Settings' 'Kaleo Dock settings' }

# Drags Settings until its upper edge is at $Top, by its title bar left of
# the middle, where neither the Island nor a button of its own is.
function Move-SettingsTo([int]$Top) {
    $scale = Get-DisplayScale
    $r = Get-WindowRect (Get-SettingsWindow)
    $x = $r.Left + [int](215 * $scale)
    $y = $r.Top + [int](24 * $scale)
    $by = $Top - $r.Top
    Move-Pointer $x $y
    Start-Sleep -Milliseconds 150
    [KaleoCi.Native]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
    try {
        Start-Sleep -Milliseconds 80
        $steps = [math]::Max(8, [int]([math]::Abs($by) / 24))
        for ($i = 1; $i -le $steps; $i++) {
            Send-PointerTo $x ($y + [int]($by * $i / $steps))
            Start-Sleep -Milliseconds 20
        }
        # The page tells the app of each move: the last one has to arrive.
        Start-Sleep -Milliseconds 150
    } finally {
        [KaleoCi.Native]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
    }
    Start-Sleep -Milliseconds 100
    $now = (Get-WindowRect (Get-SettingsWindow)).Top
    if ([math]::Abs($now - $Top) -gt 4) { throw "the check itself: Settings was dragged to $Top and is at $now" }
}

# 'Minimise' or 'Close', with the mouse. Both take it off the screen.
function Invoke-SettingsButton([string]$Name) {
    $hwnd = Get-SettingsWindow
    $named = New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::NameProperty, $Name)
    $button = [Windows.Automation.AutomationElement]::FromHandle($hwnd).FindFirst([Windows.Automation.TreeScope]::Descendants, $named)
    if ($null -eq $button) { throw "the check itself: Settings has no button '$Name'" }
    $r = $button.Current.BoundingRectangle
    Send-Click ([int]($r.X + $r.Width / 2)) ([int]($r.Y + $r.Height / 2))
    Wait-Until -TimeoutMs 5000 -What "Settings off the screen after '$Name'" -Condition { -not [KaleoCi.Native]::IsWindowVisible($hwnd) } | Out-Null
}

function Close-OwnWindow([string]$Title) {
    $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, $Title)
    if ($hwnd -ne [IntPtr]::Zero) { [void][KaleoCi.Native]::SendMessageW($hwnd, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) }
}

# Whether Settings is dark where it is dragged by, from the screen. The
# pointer has to be elsewhere.
function Test-SettingsDark {
    $scale = Get-DisplayScale
    $r = Get-WindowRect (Get-SettingsWindow)
    $bitmap = Get-ScreenBitmap ($r.Left + [int](215 * $scale)) ($r.Top + [int](12 * $scale)) 24 16
    $all = for ($y = 0; $y -lt 16; $y++) { for ($x = 0; $x -lt 24; $x++) { $c = $bitmap.GetPixel($x, $y); 0.2126 * $c.R + 0.7152 * $c.G + 0.0722 * $c.B } }
    $bitmap.Dispose()
    return @($all | Sort-Object)[192] -lt 128
}
