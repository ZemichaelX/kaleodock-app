# The glitch watcher (docs/windows.md): records the screen frame by frame
# (Watch.cs, once per composed frame) while it repeats what the owner did,
# and judges every frame:
#   hover      20 crossings of the dock's top edge, slow and fast, at icons,
#              empty glass, tray tiles and both ends;
#   switching  20 switches between two apps (their dock icons, a click on
#              the other window, Alt+Tab), the pointer on the dock or not;
#   minimise   a window over the dock minimised and restored, from its dock
#              icon and by Windows;
#   toast      a notification arriving;
#   tone       the dock's tone flipping (the wallpaper turns dark and back);
#   panels     every panel opened and closed 10 times, and straight from one
#              panel to another.
# A frame fails when it shows a caption or a frame Windows drew on the dock
# (a full-width line at the dock window's top or sides, or the red close
# button), a resize cursor over the dock, panel content that is not the
# panel being opened, a panel going from hidden to shown (or back) in one
# frame, a panel changing after it was shown, or an open tray tile with no
# glyph. Frames that fail are saved as PNGs and printed into the log
# (PNG64 lines) beside the frame before them.
# -Expect clean: fail on any glitch. -Expect caught: fail unless each of the
# owner's four glitches is seen (run on the build the owner recorded, to
# show the watcher sees them).
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$BenchDir,
    [Parameter(Mandatory)] [string]$Name,
    [Parameter(Mandatory)] [string]$OutDir,
    [Parameter(Mandatory)] [ValidateSet('clean', 'caught')] [string]$Expect
)
$ErrorActionPreference = 'Stop'
. $PSScriptRoot/Kaleo.ps1
. $PSScriptRoot/Win32.ps1
Add-Type -AssemblyName System.Drawing
Add-Type -Path (Join-Path $PSScriptRoot 'Frames.cs'), (Join-Path $PSScriptRoot 'Probe.cs'), (Join-Path $PSScriptRoot 'Watch.cs')
Add-Type -Namespace KaleoCi -Name Keys -MemberDefinition @'
[DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, System.UIntPtr extra);
[DllImport("user32.dll")] public static extern bool ShowWindow(System.IntPtr hwnd, int cmd);
[DllImport("user32.dll")] public static extern bool MoveWindow(System.IntPtr hwnd, int x, int y, int w, int h, bool repaint);
[DllImport("user32.dll")] public static extern System.IntPtr GetForegroundWindow();
'@

$OutDir = Join-Path $OutDir ($Name -replace '\W+', '-')
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$summary = [Collections.Generic.List[string]]::new()
function Note([string]$Line) { Write-Host $Line; $summary.Add($Line) }

$Uia = [Windows.Automation.AutomationElement]
$Tree = [Windows.Automation.TreeScope]
function Get-DockHwnd { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock') }
function Get-DockButton([string]$Pattern, [int]$TimeoutMs = 10000) {
    $any = New-Object Windows.Automation.PropertyCondition($Uia::IsControlElementProperty, $true)
    $script:element = $null
    Wait-Until -TimeoutMs $TimeoutMs -What "dock button $Pattern" -Condition {
        $script:element = @($Uia::FromHandle((Get-DockHwnd)).FindAll($Tree::Descendants, $any)) |
            Where-Object { $_.Current.Name -match $Pattern } | Select-Object -First 1
        $null -ne $script:element
    } | Out-Null
    $r = $script:element.Current.BoundingRectangle
    return [pscustomobject]@{
        X = [int]($r.X + $r.Width / 2); Y = [int]($r.Y + $r.Height / 2)
        Left = [int]$r.X; Top = [int]$r.Y; Width = [int]$r.Width; Height = [int]$r.Height
        Name = $script:element.Current.Name
    }
}

# A frame (B, G, R, unused a pixel) as a PNG in the output folder and,
# base64 in lines of 3000, in the log: the artifact holds them too, but the
# log is what can always be read.
$script:pngs = 0
function Write-Png([byte[]]$Bytes, [int]$Width, [int]$Height, [string]$File) {
    if ($script:pngs -ge 60) { return }
    $script:pngs++
    $format = [Drawing.Imaging.PixelFormat]::Format32bppRgb
    $bitmap = New-Object Drawing.Bitmap $Width, $Height, $format
    $data = $bitmap.LockBits((New-Object Drawing.Rectangle 0, 0, $Width, $Height), [Drawing.Imaging.ImageLockMode]::WriteOnly, $format)
    for ($row = 0; $row -lt $Height; $row++) {
        [Runtime.InteropServices.Marshal]::Copy($Bytes, $row * $Width * 4, [IntPtr]($data.Scan0.ToInt64() + $row * $data.Stride), $Width * 4)
    }
    $bitmap.UnlockBits($data)
    $path = Join-Path $OutDir "$File.png"
    $bitmap.Save($path, [Drawing.Imaging.ImageFormat]::Png)
    $bitmap.Dispose()
    $text = [Convert]::ToBase64String([IO.File]::ReadAllBytes($path))
    $parts = [math]::Ceiling($text.Length / 3000)
    for ($i = 0; $i -lt $parts; $i++) {
        Write-Host "PNG64 $($Name -replace '\W+', '-')-$File $($i + 1)/$parts $($text.Substring($i * 3000, [math]::Min(3000, $text.Length - $i * 3000)))"
    }
}

# A box of a recording's frame (screen coordinates), clamped to it, as a PNG.
function Write-Crop($Rec, $Shot, [int]$Left, [int]$Top, [int]$Right, [int]$Bottom, [string]$File) {
    $l = [Math]::Max(0, $Left - $Rec.X); $t = [Math]::Max(0, $Top - $Rec.Y)
    $r = [Math]::Min($Rec.Width, $Right - $Rec.X); $b = [Math]::Min($Rec.Height, $Bottom - $Rec.Y)
    if ($r -le $l -or $b -le $t) { return }
    Write-Png ([KaleoCi.Watch]::Crop($Shot.Pixels, $Rec.Width, $l, $t, $r - $l, $b - $t)) ($r - $l) ($b - $t) $File
}

$found = [Collections.Generic.List[object]]::new()
$shown = @{}
# One glitch in one frame: noted, and the first two of each kind in each
# scenario saved with the frame before.
function Found([string]$Kind, [string]$Scenario, [string]$What, $Rec, $Shots, [int]$I, [int[]]$Box) {
    $found.Add([pscustomobject]@{ Kind = $Kind; Scenario = $Scenario; What = $What })
    $key = "$Kind|$Scenario"
    $n = if ($shown.ContainsKey($key)) { $shown[$key] } else { 0 }
    $shown[$key] = $n + 1
    if ($n -ge 2) { return }
    $at = [math]::Round($Shots[$I].At)
    Note "  - $Kind in $Scenario at $at ms ($($Rec.Rate().ToString('0')) fps): $What"
    $file = "$($Scenario -replace '\W+', '-')-$($Kind -replace '\W+', '-')-$n"
    if ($I -gt 0) { Write-Crop $Rec $Shots[$I - 1] $Box[0] $Box[1] $Box[2] $Box[3] "$file-before" }
    Write-Crop $Rec $Shots[$I] $Box[0] $Box[1] $Box[2] $Box[3] $file
}

function New-Recorder([int]$X, [int]$Y, [int]$Width, [int]$Height, [int]$Max = 400) {
    $watched = [IntPtr[]]@((Get-DockHwnd), (Get-PanelWindow))
    return New-Object KaleoCi.Watch+Recorder $X, $Y, $Width, $Height, $watched, $Max
}

# The popups' window, whatever holds it now: the app's Tauri window that
# isn't the dock (it takes the name of what holds it).
function Get-PanelWindow {
    if ($script:popup -and $script:popup -ne [IntPtr]::Zero) { return $script:popup }
    $h = [IntPtr]::Zero
    while ($true) {
        $h = [KaleoCi.Native]::FindWindowExW([IntPtr]::Zero, $h, 'Tauri Window', [NullString]::Value)
        if ($h -eq [IntPtr]::Zero) { break }
        if ([KaleoCi.Probe]::TitleOf($h).StartsWith('Kaleo Dock ')) { $script:popup = $h; return $h }
    }
    return [IntPtr]::Zero
}

function Stopped([string]$Scenario, $Err) {
    Note "  - the $Scenario scenario stopped: $($Err.Exception.Message) at line $($Err.InvocationInfo.ScriptLineNumber)"
    $found.Add([pscustomobject]@{ Kind = 'watcher stopped'; Scenario = $Scenario; What = $Err.Exception.Message })
}

# --- Captions and frames on the dock ----------------------------------------

# Full-width lines at the dock window's top, lines down its sides beside
# the room, and red pixels at its top, in one frame.
function Get-DockLook($Rec, $Shot) {
    $r = $Shot.Rects[0]
    $l = $r.Left - $Rec.X; $t = $r.Top - $Rec.Y; $rt = $r.Right - $Rec.X; $b = $r.Bottom - $Rec.Y
    $depth = [Math]::Min($b - $t, $script:captionDepth)
    $glass = [Math]::Max($t + 2, $script:band.Top - $Rec.Y)
    [pscustomobject]@{
        Rows = @([KaleoCi.Watch]::EdgeRows($Shot.Pixels, $Rec.Width, $Rec.Height, $l, $t, $rt, $depth, 60))
        Cols = @([KaleoCi.Watch]::EdgeColumns($Shot.Pixels, $Rec.Width, $Rec.Height, $l, $rt, $t, $glass, $script:sideDepth, 60))
        Red = [KaleoCi.Watch]::Red($Shot.Pixels, $Rec.Width, $l, $t, $rt, $t + $depth)
    }
}

function Test-DockFrames([string]$Scenario, $Rec, $Shots, $Rest) {
    $restRows = [Collections.Generic.HashSet[int]]::new()
    foreach ($row in $Rest.Rows) { foreach ($d in -1..1) { [void]$restRows.Add($row + $d) } }
    $restCols = [Collections.Generic.HashSet[int]]::new([int[]]@($Rest.Cols))
    $box = @(($script:frame.Left - 8), ($script:frame.Top - 24), ($script:frame.Right + 8), ($script:frame.Bottom))
    for ($i = 0; $i -lt $Shots.Count; $i++) {
        $s = $Shots[$i]
        $r = $s.Rects[0]
        if ($s.Cursor.StartsWith('size-') -and $s.X -ge $r.Left - 16 -and $s.X -lt $r.Right + 16 -and $s.Y -ge $r.Top - 16 -and $s.Y -lt $r.Bottom) {
            Found 'resize cursor' $Scenario "$($s.Cursor) at $($s.X),$($s.Y)" $Rec $Shots $i $box
        }
        $look = Get-DockLook $Rec $s
        $rows = @($look.Rows | Where-Object { -not $restRows.Contains($_) })
        $cols = @($look.Cols | Where-Object { -not $restCols.Contains($_) })
        $red = $look.Red - $Rest.Red
        if ($rows.Count -or $cols.Count -or $red -gt 12) {
            Found 'caption or frame' $Scenario "full-width lines at rows +$($rows -join ',+') of the dock window, side lines at $($cols -join ','), $red red pixels; region $($s.RegionKinds[0]) $($s.Regions[0].Left),$($s.Regions[0].Top)-$($s.Regions[0].Right),$($s.Regions[0].Bottom)" $Rec $Shots $i $box
        }
    }
}

# Records the dock's area while $Act runs, then judges every frame.
function Watch-Dock([string]$Scenario, [scriptblock]$Act, [int]$AfterMs = 400) {
    $rec = New-Recorder 0 $script:areaTop $script:screenW ($script:screenH - $script:areaTop)
    try {
        $rest = Get-DockLook $rec $rec.Take()
        $rec.Start()
        & $Act
        Start-Sleep -Milliseconds $AfterMs
        $shots = $rec.Finish()
        $script:rates.Add($rec.Rate())
        Test-DockFrames $Scenario $rec $shots $rest
        return $shots.Count
    } finally { $rec.Dispose() }
}

# --- Panels --------------------------------------------------------------

$block = 8
# The panel area of a frame, in blocks, for Explain.
function Get-Blocks($Rec, $Shot, $Box) {
    [KaleoCi.Watch]::Blocks($Shot.Pixels, $Rec.Width, $Box[0] - $Rec.X, $Box[1] - $Rec.Y, $Box[2] - $Box[0], $Box[3] - $Box[1], $block)
}

# Where a panel is on screen (its window's region box), from a frame.
function Get-PanelBox($Shot) {
    $r = $Shot.Rects[1]; $g = $Shot.Regions[1]
    if (-not $Shot.Shown[1] -or $Shot.RegionKinds[1] -lt 2) { return $null }
    return @(($r.Left + $g.Left), ($r.Top + $g.Top), ($r.Left + $g.Right), ($r.Top + $g.Bottom))
}

function Join-Box($A, $B) {
    if (-not $A) { return $B }
    if (-not $B) { return $A }
    return @([Math]::Min($A[0], $B[0]), [Math]::Min($A[1], $B[1]), [Math]::Max($A[2], $B[2]), [Math]::Max($A[3], $B[3]))
}

function Get-Ink($Rec, $Shot, $Tile) {
    [KaleoCi.Watch]::Ink($Shot.Pixels, $Rec.Width, $Tile.Left - $Rec.X, $Tile.Top - $Rec.Y, $Tile.Width, $Tile.Height)
}

# Records the panel area while $Act runs and judges it against the
# panels' settled looks: $From is the panel shown before (or $null), $To
# the one that should be shown after (or $null when it closes).
function Watch-Panel([string]$Scenario, $From, $To, [scriptblock]$Act, [int]$Ms = 900) {
    $rec = New-Recorder 0 0 $script:screenW $script:screenH 160
    try {
        $rec.Start()
        & $Act
        Start-Sleep -Milliseconds $Ms
        $shots = $rec.Finish()
        $script:rates.Add($rec.Rate())
        $box = Join-Box $(if ($From) { $From.Box }) $(if ($To) { $To.Box })
        # Whole blocks only.
        $box = @($box[0], $box[1], ($box[0] + [int][Math]::Floor(($box[2] - $box[0]) / $block) * $block), ($box[1] + [int][Math]::Floor(($box[3] - $box[1]) / $block) * $block))
        $looks = @()
        if ($From) { $looks += , (Get-Blocks $script:panelRec $From.Shot $box) }
        if ($To) { $looks += , (Get-Blocks $script:panelRec $To.Shot $box) }
        $empty = Get-Blocks $script:panelRec $script:emptyShot $box
        $crop = @(($box[0] - 8), ($box[1] - 8), ($box[2] + 8), ($script:frame.Bottom))
        $prev = $null
        $shownAt = -1
        $trace = [Collections.Generic.List[string]]::new()
        $glyphless = $false
        for ($i = 0; $i -lt $shots.Count; $i++) {
            $fit = [KaleoCi.Watch]::Explain((Get-Blocks $rec $shots[$i] $box), $empty, [double[][]]$looks)
            $left = $fit[$fit.Length - 1]
            $c = $fit[0..($fit.Length - 2)]
            $trace.Add((($c | ForEach-Object { $_.ToString('0.00') }) -join '/') + " r" + $left.ToString('0.00'))
            $most = ($c | Measure-Object -Maximum).Maximum
            if ($left -gt 0.35 -and $most -gt 0.25) {
                Found 'panel content' $Scenario "the frame is not the panels expected (looks $($trace[$i]))" $rec $shots $i $crop
            }
            if ($prev) {
                for ($k = 0; $k -lt $c.Count; $k++) {
                    if ([Math]::Abs($c[$k] - $prev[$k]) -gt 0.85) {
                        Found 'panel pop' $Scenario "panel $k went from $($prev[$k].ToString('0.00')) to $($c[$k].ToString('0.00')) shown in one frame" $rec $shots $i $crop
                    }
                }
            }
            $target = if ($To) { $c[$c.Count - 1] } else { -1 }
            if ($To -and $shownAt -lt 0 -and $target -gt 0.95 -and $left -lt 0.12) { $shownAt = $i }
            elseif ($shownAt -ge 0 -and $left -gt 0.2) {
                Found 'panel changed' $Scenario "the panel changed after it was shown (looks $($trace[$i]))" $rec $shots $i $crop
            }
            if ($To -and $target -gt 0.9 -and -not $glyphless) {
                $ink = Get-Ink $rec $shots[$i] $To.Tile
                if ($ink -lt [Math]::Max(0.02, 0.35 * $To.ClosedInk)) {
                    $glyphless = $true
                    $t = $To.Tile
                    Found 'tile glyph' $Scenario "the open $($To.Label) tile has ink $($ink.ToString('0.000')), closed $($To.ClosedInk.ToString('0.000'))" $rec $shots $i @(($t.Left - $t.Width), ($t.Top - $t.Height), ($t.Left + 2 * $t.Width), ($t.Top + 2 * $t.Height))
                }
            }
            $prev = $c
        }
        if (-not $script:traced.Contains($Scenario)) {
            [void]$script:traced.Add($Scenario)
            Note "  - $Scenario, $($shots.Count) frames at $($rec.Rate().ToString('0')) fps: $($trace -join ' | ')"
        }
    } finally { $rec.Dispose() }
}

function Send-Keys([byte[]]$Down) {
    foreach ($k in $Down) { [KaleoCi.Keys]::keybd_event($k, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 30 }
    [array]::Reverse($Down)
    foreach ($k in $Down) { [KaleoCi.Keys]::keybd_event($k, 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 30 }
}

$animationWas = Get-AnimationEffects
Set-AnimationEffects $true
$backdrop = $null
$apps = @()
$script:rates = [Collections.Generic.List[double]]::new()
$script:traced = [Collections.Generic.HashSet[string]]::new()
try {
    Note "## $Name"
    Start-Process -FilePath $Installer -ArgumentList '/S' -Wait
    Remove-Item (Join-Path $script:DataDir 'settings.json') -ErrorAction SilentlyContinue
    $backdrop = Start-Backdrop '#D8D4CC'
    $env:KALEO_TRAY_SAMPLE = (@{
            battery = @{ percent = 18; charging = $true; plugged = $true }
            wifi = @{ state = 'connected'; name = 'Home'; bars = 4 }
            sound = @{ volume = 64; muted = $false; headphones = $false }
            clock = @{ locale = 'en-GB'; hour12 = $false; seconds = $false }
        } | ConvertTo-Json -Compress -Depth 4)
    $env:KALEO_CONTROL_SAMPLE = (@{
            wifi = 'on'; bluetooth = 'on'; brightness = 70; batterySaver = $false; minutesLeft = $null; minutesToFull = 21; micMuted = $false
            outputs = @(@{ id = 'speakers'; name = 'Realtek Speakers'; headphones = $false; default = $true })
        } | ConvertTo-Json -Compress -Depth 4)
    $env:KALEO_BLUR = 'off'
    $env:KALEO_LOG = 'debug'
    $at = Get-LogLength
    $run = Start-Dock (Join-Path $BenchDir 'kaleo-dock-bench.exe') 'renderer-limit'
    Remove-Item Env:\KALEO_TRAY_SAMPLE, Env:\KALEO_CONTROL_SAMPLE, Env:\KALEO_BLUR, Env:\KALEO_LOG -ErrorAction SilentlyContinue
    Wait-Until -TimeoutMs 15000 -What 'panels ready' -Condition { (Read-LogSince $at) -match 'panels ready' } | Out-Null
    Move-Pointer 5 5
    Start-Sleep -Milliseconds 800

    $script:screenW = [KaleoCi.Native]::GetSystemMetrics(0)
    $script:screenH = [KaleoCi.Native]::GetSystemMetrics(1)
    $scale = Get-DisplayScale
    $script:frame = Get-DockWindowFrame
    $script:band = Get-DockWindowRect
    $script:areaTop = [Math]::Max(0, $frame.Top - [int](80 * $scale))
    $script:captionDepth = [int](48 * $scale)
    $script:sideDepth = [int](10 * $scale)
    $icon = Get-DockButton '^File Explorer'
    $tiles = [ordered]@{
        battery = Get-DockButton '^Battery '
        wifi = Get-DockButton '^Wi-Fi'
        clock = Get-DockButton '^\d{1,2}:\d{2}, '
    }
    $empty = [int](($icon.X + $tiles.battery.X) / 2)
    Note "Screen $($screenW)x$($screenH) at $([int]($scale * 100))%; dock window $($frame.Left),$($frame.Top)-$($frame.Right),$($frame.Bottom); glass from $($band.Top)"

    try {
        # 1. Hover: 20 crossings of the top edge.
        Note ''
        Note "### $Name, hover"
        $xs = @($icon.X, $empty, $tiles.battery.X, $tiles.clock.X, ($frame.Left + 4), ($frame.Right - 5), $tiles.wifi.X)
        for ($n = 0; $n -lt 20; $n++) {
            $x = $xs[$n % $xs.Count]
            $fast = ($n % 2) -eq 1
            Send-PointerTo $x ($frame.Top - [int](60 * $scale))
            Start-Sleep -Milliseconds 300
            [void](Watch-Dock "hover $(if ($fast) { 'fast' } else { 'slow' })" {
                    $stepPx = if ($fast) { [int](8 * $scale) } else { 1 }
                    for ($y = $frame.Top - [int](30 * $scale); $y -le $band.Top + [int](12 * $scale); $y += $stepPx) {
                        Send-PointerTo $x $y
                        if (-not $fast) { [Threading.Thread]::Sleep(6) }
                    }
                    Start-Sleep -Milliseconds 200
                    for ($y = $band.Top + [int](12 * $scale); $y -ge $frame.Top - [int](30 * $scale); $y -= $stepPx) {
                        Send-PointerTo $x $y
                        if (-not $fast) { [Threading.Thread]::Sleep(6) }
                    }
                })
        }
        Move-Pointer 5 5
        Start-Sleep -Milliseconds 600
    } catch { Stopped 'hover' $_ }

    try {
        # 2. Switching between two apps: Notepad well clear of the dock,
        # Character Map over its room and glass.
        Note ''
        Note "### $Name, switching apps"
        $apps = @((Start-Process notepad.exe -PassThru), (Start-Process charmap.exe -PassThru))
        $hwnds = @()
        foreach ($p in $apps) {
            Wait-Until -TimeoutMs 10000 -What "$($p.ProcessName) window" -Condition { $p.Refresh(); $p.MainWindowHandle -ne [IntPtr]::Zero } | Out-Null
            $hwnds += $p.MainWindowHandle
        }
        [void][KaleoCi.Keys]::MoveWindow($hwnds[0], [int](60 * $scale), [int](40 * $scale), [int](420 * $scale), [int](300 * $scale), $true)
        $cm = Get-WindowRect $hwnds[1]
        [void][KaleoCi.Keys]::MoveWindow($hwnds[1], [int](300 * $scale), ($band.Top - ($cm.Bottom - $cm.Top) + [int](30 * $scale)), ($cm.Right - $cm.Left), ($cm.Bottom - $cm.Top), $true)
        Start-Sleep -Milliseconds 800
        $buttons = @((Get-DockButton '^Notepad'), (Get-DockButton '^Character Map'))
        $hold = Get-DockButton '^File Explorer'
        for ($n = 0; $n -lt 20; $n++) {
            $front = [KaleoCi.Keys]::GetForegroundWindow()
            $other = if ($front -eq $hwnds[0]) { 1 } else { 0 }
            $how = @('dock icon', 'window click', 'Alt+Tab', 'dock icon, pointer stays')[$n % 4]
            [void](Watch-Dock "switching ($how)" {
                    switch ($how) {
                        'window click' {
                            $w = Get-WindowRect $hwnds[$other]
                            Send-Click ([int](($w.Left + $w.Right) / 2)) ($w.Top + [int](12 * $scale))
                            Send-PointerTo $hold.X $hold.Y
                        }
                        'Alt+Tab' { Send-PointerTo $hold.X $hold.Y; Send-Keys ([byte[]]@(0x12, 0x09)) }
                        default { Send-Click $buttons[$other].X $buttons[$other].Y }
                    }
                    Start-Sleep -Milliseconds 500
                } 300)
        }

        # 3. Minimising and restoring the window over the dock, from its dock
        # icon (the taskbar's way) and by Windows.
        Note ''
        Note "### $Name, minimise and restore"
        for ($n = 0; $n -lt 6; $n++) {
            if ([KaleoCi.Keys]::GetForegroundWindow() -ne $hwnds[1]) { Send-Click $buttons[1].X $buttons[1].Y; Start-Sleep -Milliseconds 600 }
            $byDock = ($n % 2) -eq 0
            [void](Watch-Dock "minimise ($(if ($byDock) { 'dock icon' } else { 'Windows' }))" {
                    if ($byDock) { Send-Click $buttons[1].X $buttons[1].Y } else { [void][KaleoCi.Keys]::ShowWindow($hwnds[1], 6) }
                    Start-Sleep -Milliseconds 700
                    if ($byDock) { Send-Click $buttons[1].X $buttons[1].Y } else { [void][KaleoCi.Keys]::ShowWindow($hwnds[1], 9) }
                    Start-Sleep -Milliseconds 500
                })
        }
        $apps | Stop-Process -Force -ErrorAction SilentlyContinue
        $apps = @()
        Move-Pointer 5 5
        Start-Sleep -Milliseconds 800
    } catch { Stopped 'switching' $_ }

    try {
        # 4. A notification arriving (Windows PowerShell has the WinRT types).
        Note ''
        Note "### $Name, toast"
        $toast = @'
    [void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]
    $xml = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02)
    $text = $xml.GetElementsByTagName('text')
    [void]$text.Item(0).AppendChild($xml.CreateTextNode('Kaleo CI'))
    [void]$text.Item(1).AppendChild($xml.CreateTextNode('A notification over the dock'))
    $toast = [Windows.UI.Notifications.ToastNotification]::new($xml)
    [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe').Show($toast)
'@
        foreach ($pointerOnDock in @($false, $true)) {
            if ($pointerOnDock) { Send-PointerTo $icon.X $icon.Y; Start-Sleep -Milliseconds 500 }
            [void](Watch-Dock "toast$(if ($pointerOnDock) { ', pointer on the dock' })" {
                    Start-Process powershell.exe -ArgumentList @('-NoProfile', '-Command', $toast) -WindowStyle Hidden -Wait
                    Start-Sleep -Milliseconds 1500
                })
        }
        Move-Pointer 5 5
        Start-Sleep -Milliseconds 800
    } catch { Stopped 'toast' $_ }

    try {
        # 4b. The dock's tone flipping: the wallpaper (what the tone reads)
        # turns dark and back, with the pointer away from the dock and on it.
        Note ''
        Note "### $Name, tone"
        Add-Type -Namespace KaleoCi -Name Paper -MemberDefinition '[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfoW(uint action, uint param, string value, uint flags);'
        $paperWas = (Get-ItemProperty 'HKCU:\Control Panel\Desktop' -Name WallPaper -ErrorAction SilentlyContinue).WallPaper
        $flips = @(@{ Colour = '#15171C'; Hover = $false }, @{ Colour = '#ECE8E0'; Hover = $true }, @{ Colour = '#15171C'; Hover = $true }, @{ Colour = '#ECE8E0'; Hover = $false })
        foreach ($flip in $flips) {
            $paper = Join-Path $OutDir "paper-$($flip.Colour.TrimStart('#')).bmp"
            $bitmap = New-Object Drawing.Bitmap 64, 64
            $g = [Drawing.Graphics]::FromImage($bitmap)
            $g.Clear([Drawing.ColorTranslator]::FromHtml($flip.Colour))
            $g.Dispose()
            $bitmap.Save($paper, [Drawing.Imaging.ImageFormat]::Bmp)
            $bitmap.Dispose()
            if ($flip.Hover) { Send-PointerTo $icon.X $icon.Y } else { Move-Pointer 5 5 }
            Start-Sleep -Milliseconds 500
            $since = Get-LogLength
            [void](Watch-Dock "tone to $($flip.Colour)$(if ($flip.Hover) { ', pointer on the dock' })" {
                    [void][KaleoCi.Paper]::SystemParametersInfoW(0x14, 0, $paper, 3) # SPI_SETDESKWALLPAPER, saved and broadcast
                    Start-Sleep -Milliseconds 2000
                })
            $line = if ((Read-LogSince $since) -match 'tone: (picked|unchanged)[^\r\n]*') { $Matches[0] } else { 'no tone line' }
            Note "  - wallpaper $($flip.Colour): $line"
        }
        if ($paperWas) { [void][KaleoCi.Paper]::SystemParametersInfoW(0x14, 0, $paperWas, 3) }
        Move-Pointer 5 5
        Start-Sleep -Milliseconds 800
    } catch { Stopped 'tone' $_ }

    try {
        # 5. Panels. First each one's settled look (opened, given 1.5 s).
        Note ''
        Note "### $Name, panels"
        $script:panelRec = New-Recorder 0 0 $screenW $screenH 1
        $script:emptyShot = $panelRec.Take()
        $panels = [ordered]@{}
        foreach ($key in $tiles.Keys) {
            $tile = $tiles[$key]
            $closedInk = Get-Ink $panelRec $emptyShot $tile
            Send-Click $tile.X $tile.Y
            Move-Pointer 5 5
            Start-Sleep -Milliseconds 1500
            $shot = $panelRec.Take()
            $box = Get-PanelBox $shot
            if (-not $box) { throw "the $key panel did not open" }
            $panels[$key] = [pscustomobject]@{ Label = $key; Tile = $tile; Shot = $shot; Box = $box; ClosedInk = $closedInk }
            Note "- $key panel at $($box -join ','); tile ink closed $($closedInk.ToString('0.000')), open $((Get-Ink $panelRec $shot $tile).ToString('0.000'))"
            Write-Crop $panelRec $shot ($box[0] - 8) ($box[1] - 8) ($box[2] + 8) $frame.Bottom "settled-$key"
            Send-Click $tile.X $tile.Y
            Move-Pointer 5 5
            Start-Sleep -Milliseconds 900
        }
        for ($rep = 0; $rep -lt 10; $rep++) {
            foreach ($key in $panels.Keys) {
                $p = $panels[$key]
                Watch-Panel "open $key" $null $p { Send-Click $p.Tile.X $p.Tile.Y; Move-Pointer 5 5 }
                Watch-Panel "close $key" $p $null { Send-Click $p.Tile.X $p.Tile.Y; Move-Pointer 5 5 } 700
            }
        }
        foreach ($pair in @(@('battery', 'clock'), @('clock', 'wifi'), @('wifi', 'battery'), @('battery', 'wifi'), @('clock', 'battery'))) {
            $from = $panels[$pair[0]]; $to = $panels[$pair[1]]
            Send-Click $from.Tile.X $from.Tile.Y
            Move-Pointer 5 5
            Start-Sleep -Milliseconds 1200
            Watch-Panel "switch $($pair[0]) to $($pair[1])" $from $to { Send-Click $to.Tile.X $to.Tile.Y; Move-Pointer 5 5 } 1100
            Send-Click $to.Tile.X $to.Tile.Y
            Move-Pointer 5 5
            Start-Sleep -Milliseconds 900
        }
    } catch { Stopped 'panels' $_ }
} catch {
    Note "watcher stopped: $($_.Exception.Message) at line $($_.InvocationInfo.ScriptLineNumber)"
    $found.Add([pscustomobject]@{ Kind = 'watcher stopped'; Scenario = 'setup'; What = $_.Exception.Message })
} finally {
    $apps | Stop-Process -Force -ErrorAction SilentlyContinue
    $dockExe = Get-Process kaleo-dock-bench -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($dockExe) { Start-Process -FilePath $dockExe.Path -ArgumentList '--quit' -Wait }
    if ($backdrop) { $backdrop | Stop-Process -Force -ErrorAction SilentlyContinue }
    Set-AnimationEffects $animationWas
}

# The verdict, by the owner's four glitches.
$rates = @($script:rates | Sort-Object)
$median = if ($rates.Count) { $rates[[int]($rates.Count / 2)] } else { 0 }
Note ''
Note "### $Name, verdict"
Note ''
Note "Frames grabbed at a median $($median.ToString('0')) a second (lowest $(if ($rates.Count) { $rates[0].ToString('0') } else { 0 }))."
Note ''
Note '| Glitch | Frames | Where |'
Note '|---|---|---|'
$groups = [ordered]@{
    '1. frame or resize cursor on hover' = { $_.Scenario -like 'hover*' }
    '2. caption on switching, minimising, a toast or a tone flip' = { $_.Kind -eq 'caption or frame' -and $_.Scenario -notlike 'hover*' }
    '3. panel content, pop or late change' = { $_.Kind -like 'panel*' }
    '4. open tile with no glyph' = { $_.Kind -eq 'tile glyph' }
    'other' = { $_.Kind -eq 'watcher stopped' -or ($_.Kind -eq 'resize cursor' -and $_.Scenario -notlike 'hover*') }
}
$seen = @{}
foreach ($g in $groups.Keys) {
    $hits = @($found | Where-Object $groups[$g])
    $seen[$g] = $hits.Count
    $where = ($hits | Group-Object Scenario | ForEach-Object { "$($_.Name) x$($_.Count)" }) -join ', '
    Note "| $g | $($hits.Count) | $where |"
}
$summary -join "`n" | Out-File -Append $env:GITHUB_STEP_SUMMARY
$summary -join "`n" | Out-File (Join-Path $OutDir 'report.md')
if ($Expect -eq 'clean' -and $found.Count) {
    Write-Host "::error::$Name shows $($found.Count) glitch frames"
    exit 1
}
if ($Expect -eq 'caught') {
    $missed = @($groups.Keys | Where-Object { $_ -ne 'other' -and $seen[$_] -eq 0 })
    if ($missed.Count -or $seen['other']) {
        Write-Host "::error::the watcher did not see on $Name`: $($missed -join '; ')$(if ($seen['other']) { ' (and it stopped early)' })"
        exit 1
    }
}
