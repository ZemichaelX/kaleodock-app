# Screenshots of every part of the dock for the design check against Figma:
# at 100% and 125% display scale, over a busy light wallpaper (Windows in
# light mode) and a busy dark one (dark mode). Parts: the dock at rest, an
# app in front, magnify, window previews (a tile hovered, its close button
# showing, and Peek), attention, the focus ring right
# after the shortcut, the app menu, the window menu, the dock's menu, the
# tooltips (an app, an app with windows, Start) and an app dragged off the
# dock, and 20 crossings of the dock's edge (light, both scales) watched
# frame by frame: nothing may move or dim; and clicks just above a
# magnified icon, which must reach the window behind. Then the popups' tone,
# the dock's: from a Light dock and a Dark one a menu over a white window, a
# black one and one half of each, and an app dragged off the dock. Then
# Windows' transparency effects switched off and on again while the dock
# runs, with a menu open, over both wallpapers: every surface solid, then
# glass again, with no restart. Then the tray tiles (bench build, sample
# states, as CI has no battery or Wi-Fi), solid too, and the clock's
# seconds switched on and off from its menu; Control Center; and the
# Hidden icons flyout holding a test app's tray icon, at both scales over
# both wallpapers; Start search (empty, typing, keyboard selection, several
# windows, no results, a calculation) likewise; Kaleo's Alt+Tab switcher
# (default, filtering, no match) likewise, its texts over a white and a black
# window and the live pictures in its boxes; more apps than fit at 150%; the
# desktop widgets; and the dock on the top, left and right edges with what
# opens from it, at both scales over both wallpapers, then moved round
# every edge while it runs. And Windows' text size at 150% and 200%, at a
# start and changed while the dock runs: the dock keeps its size, the
# license window and Settings grow with nothing cut.
# Each shot goes into the log as KALEO_SHOT lines, named
# <scale>-<tone>-<part>. Also checks what a screenshot can: menus and
# previews are fully on screen and clear of the dock, every popup has the
# shared glass shadow, the dragged icon paints nothing outside its tile, and
# the focus ring is drawn straight after the shortcut.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$OutDir,
    [string]$BenchDir = '',
    # The scale shot beside 100%. 125 in every landing's run; the run on
    # Windows 10's kind of shell asks for 150.
    [ValidateSet(125, 150)] [int]$Zoom = 125,
    # For a machine where the app goes solid by its own rule (only
    # Microsoft's basic graphics adapters, KD-071) although Windows draws
    # the blur there, as Windows 10's kind of shell does on a CI runner:
    # every dock here is the test build, asked for glass anyway, so the
    # glass is still what these shots measure. Needs -BenchDir.
    [switch]$GlassAnyway
)
. $PSScriptRoot/Kaleo.ps1
. $PSScriptRoot/Win32.ps1
if ($GlassAnyway) {
    if (-not $BenchDir) { throw '-GlassAnyway needs -BenchDir: the switch belongs to the test build' }
    $script:glassDock = Join-Path $BenchDir 'kaleo-dock-bench.exe'
    $script:plainStart = ${function:Start-Dock}
    $script:plainStop = ${function:Stop-Dock}
    # The installed dock's place is taken by the test build, which gets
    # the shipped renderer switch with it; a test build asked for by a
    # section keeps its own words and gains this one.
    function Start-Dock([string]$Exe, [string]$Bench = '') {
        $words = @(if ($Bench) { $Bench -split ',' } else { 'renderer-limit' }) + 'glass-anyway' | Select-Object -Unique
        & $script:plainStart $script:glassDock ($words -join ',')
    }
    function Stop-Dock([string]$Exe, $Process) { & $script:plainStop $script:glassDock $Process }
    Write-Host "glass anyway: every dock in this run is the test build ($script:glassDock)"
}
Add-Type -AssemblyName System.Drawing
Add-Type -Namespace KaleoCi -Name Design -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfoW(uint action, uint param, string value, uint flags);
[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, System.UIntPtr extra);
[DllImport("user32.dll")] public static extern System.IntPtr GetForegroundWindow();
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(System.IntPtr hwnd);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowTextW(System.IntPtr hwnd, System.Text.StringBuilder text, int max);
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(System.IntPtr hwnd, out uint pid);
public struct Box { public int Left, Top, Right, Bottom; }
[DllImport("user32.dll")] public static extern int GetWindowRgnBox(System.IntPtr hwnd, out Box box);
[DllImport("user32.dll")] public static extern int GetWindowLongW(System.IntPtr hwnd, int index);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern System.IntPtr SendMessageTimeoutW(System.IntPtr hwnd, uint msg, System.UIntPtr w, string l, uint flags, uint timeout, out System.UIntPtr result);
'@

Add-Type -Path (Join-Path $PSScriptRoot 'Frames.cs')
Add-Type -Path (Join-Path $PSScriptRoot 'Quiet.cs')
Add-Type -Path (Join-Path $PSScriptRoot 'Letters.cs'), (Join-Path $PSScriptRoot 'IslandLooks.cs')

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$work = Join-Path ([IO.Path]::GetTempPath()) 'kaleo-design'
New-Item -ItemType Directory -Force -Path $work | Out-Null
$script:failures = 0
function Assert([bool]$Condition, [string]$What) {
    if ($Condition) { Write-Host "  ok   $What" } else { Write-Host "  FAIL $What"; $script:failures++ }
}
# A case with nothing to judge: never an ok. The last lines count them.
$script:notJudged = [System.Collections.Generic.List[string]]::new()
function Write-NotJudged([string]$What) {
    Write-Host "  NOT JUDGED: $What"
    $script:notJudged.Add($What)
}
# Surfaces whose glass could not be judged, for one reason each: there are
# many of a kind, so the last line counts each group and names the reason
# and the place where a real PC judges it (KD-378).
$script:glassNotJudged = [ordered]@{}
function Write-GlassNotJudged([string]$What, [string]$Why, [string]$Detail) {
    Write-Host "  NOT JUDGED: $script:prefix $What drawn: $Why ($Detail)"
    $script:glassNotJudged[$Why] = 1 + [int]$script:glassNotJudged[$Why]
}

# Keep awake's power request, as Windows lists it.
function Test-AwakeRequest { ((powercfg /requests) -join "`n") -match 'Keep awake is on' }

# The request ends with the dock, however it ends. $WasOn: Windows listed it
# just before the dock was quit. In job 160004081235 Keep awake had never
# been turned on, and "the request ends" said ok all the same. One that stays
# is red; how long it stays, and which processes are still there, says why.
#
# Asked only once the process is over for Windows, which is when its handles
# are closed and the request with them. HasExited, which Stop-Dock waits for,
# is true as soon as there is an exit code, while Windows may still be
# clearing up: in job 160090839817 one look of four was still told of it.
function Assert-AwakeRequestEnds([bool]$WasOn, $Process) {
    if (-not $WasOn) { Write-NotJudged "$script:prefix the power request ends with the dock: there was none before Quit"; return }
    $over = [Diagnostics.Stopwatch]::StartNew()
    if (-not $Process.WaitForExit(5000)) { Assert $false "$script:prefix the dock's process is over within 5 s of its exit code"; return }
    Write-Host "    the dock's process was over $($over.ElapsedMilliseconds) ms after Quit had returned"
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $stays = Test-AwakeRequest
    Assert (-not $stays) "$script:prefix the power request ends with the dock"
    if (-not $stays) { return }
    $left = @(Get-Process -Name 'kaleo-*', 'WerFault*' -ErrorAction SilentlyContinue | ForEach-Object { "$($_.Name) $($_.Id)" })
    Write-Host "    still running: $(if ($left.Count) { $left -join ', ' } else { 'no process of Kaleo Dock, no WerFault' })"
    while ($clock.Elapsed.TotalSeconds -lt 30 -and (Test-AwakeRequest)) { Start-Sleep -Milliseconds 250 }
    $gone = -not (Test-AwakeRequest)
    Write-Host "    the request $(if ($gone) { 'was gone' } else { 'was still there' }) $([math]::Round($clock.Elapsed.TotalSeconds, 1)) s after the dock had ended"
}

$Uia = [Windows.Automation.AutomationElement]
$Tree = [Windows.Automation.TreeScope]
function Get-DockHwnd { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock') }
function Get-PreviewHwnd { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock previews') }
# Figma 683:69688: 12 px off the glass, centred on the icon (as drawn, so
# the centre the core logs: UI Automation can't see magnify's shift), 32 px
# tall, 8 px inside the screen, and the text the dock shows.
function Assert-Tooltip([string]$Name, [int]$GlassTop, [double]$Scale, [long]$Since, [string]$Text) {
    $t = Get-WindowRect (Get-FlyoutHwnd)
    $gap = Get-FlyoutGap $Scale
    $screen = Get-MonitorRect (Get-DockHwnd)
    $line = (Read-LogSince $Since) -split "`n" | Where-Object { $_ -match 'tooltip: shown' } | Select-Object -Last 1
    Write-Host "  $script:prefix $Name`: $($t.Left),$($t.Top)-$($t.Right),$($t.Bottom); glass top $GlassTop; log | $("$line".Trim())"
    Assert ([math]::Abs($t.Bottom - ($GlassTop - $gap)) -le 1) "$script:prefix $Name ends $gap px above the glass"
    Assert ([math]::Abs(($t.Bottom - $t.Top) - [math]::Round(32 * $Scale)) -le 1) "$script:prefix $Name is 32 px tall"
    $side = [int][math]::Round(8 * $Scale)
    Assert ($t.Left -ge $screen.Left + $side -and $t.Right -le $screen.Right - $side) "$script:prefix $Name stays $side px inside the screen"
    if ("$line" -match 'center_x=(-?\d+)') {
        Assert ([math]::Abs(($t.Left + $t.Right) / 2 - [int]$Matches[1]) -le 1) "$script:prefix $Name centred on its icon"
    } else {
        Assert $false "$script:prefix $Name logged where it shows"
    }
    $tip = [Windows.Automation.AutomationElement]::FromHandle((Get-FlyoutHwnd)).FindFirst(
        [Windows.Automation.TreeScope]::Descendants,
        (New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::ToolTip)))
    $said = if ($tip) { $tip.Current.Name } else { '' }
    Assert ($said -match $Text) "$script:prefix $Name reads '$said' (wanted /$Text/)"
}
function Get-DockButtons {
    $hwnd = Get-DockHwnd
    if ($hwnd -eq [IntPtr]::Zero) { return @() }
    $button = New-Object Windows.Automation.PropertyCondition($Uia::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
    return @($Uia::FromHandle($hwnd).FindAll($Tree::Descendants, $button) | Where-Object { $_.Current.Name -ne '' })
}
function Wait-Button([string]$Pattern, [int]$TimeoutMs = 10000) {
    $script:found = $null
    Wait-Until -TimeoutMs $TimeoutMs -What "dock button $Pattern" -Condition {
        $script:found = Get-DockButtons | Where-Object { $_.Current.Name -match $Pattern } | Select-Object -First 1
        $null -ne $script:found
    } | Out-Null
    return $script:found
}
# What Windows has in front, for a failure's log.
function Get-FrontDescription {
    $hwnd = [KaleoCi.Design]::GetForegroundWindow()
    $title = New-Object System.Text.StringBuilder 256
    [void][KaleoCi.Design]::GetWindowTextW($hwnd, $title, 256)
    $id = [uint32]0
    [void][KaleoCi.Design]::GetWindowThreadProcessId($hwnd, [ref]$id)
    $name = (Get-Process -Id $id -ErrorAction SilentlyContinue).ProcessName
    return "'$title' ($name, $hwnd)"
}
# Puts a window in front the way a person's click would: input first, so
# Windows lets the foreground move, then waits for Windows to agree.
function Set-Front([IntPtr]$Hwnd) {
    [KaleoCi.Native]::mouse_event(0x0001, 0, 0, 0, [UIntPtr]::Zero)
    [void][KaleoCi.Design]::SetForegroundWindow($Hwnd)
    Wait-Until -TimeoutMs 3000 -What "set up: window $Hwnd in front" -Condition {
        [KaleoCi.Design]::GetForegroundWindow() -eq $Hwnd
    } | Out-Null
}
function Get-Centre($Element) {
    $r = $Element.Current.BoundingRectangle
    return [pscustomobject]@{ X = [int]($r.X + $r.Width / 2); Y = [int]($r.Y + $r.Height / 2) }
}
function Send-Keys([byte[]]$Keys) {
    $extended = { param($key) if ($key -eq 0x5B -or ($key -ge 0x25 -and $key -le 0x28)) { 1 } else { 0 } }
    foreach ($key in $Keys) { [KaleoCi.Design]::keybd_event($key, 0, (& $extended $key), [UIntPtr]::Zero) }
    # A copy: Reverse turns the caller's own array round, and its next press with it.
    $up = [byte[]]$Keys.Clone()
    [array]::Reverse($up)
    foreach ($key in $up) { [KaleoCi.Design]::keybd_event($key, 0, ((& $extended $key) -bor 2), [UIntPtr]::Zero) }
}

# Types letters and spaces into whatever has the keyboard.
function Send-Text([string]$Text) {
    foreach ($ch in $Text.ToUpperInvariant().ToCharArray()) {
        Send-Keys @([byte][char]$ch)
        Start-Sleep -Milliseconds 40
    }
}

function Save-Region([int]$Left, [int]$Top, [int]$Right, [int]$Bottom, [string]$Name) {
    $screen = Get-MonitorRect (Get-DockHwnd)
    $Left = [Math]::Max($screen.Left, $Left); $Top = [Math]::Max($screen.Top, $Top)
    $Right = [Math]::Min($screen.Right, $Right); $Bottom = [Math]::Min($screen.Bottom, $Bottom)
    $bitmap = New-Object Drawing.Bitmap ($Right - $Left), ($Bottom - $Top)
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    $graphics.CopyFromScreen($Left, $Top, 0, 0, $bitmap.Size)
    $graphics.Dispose()
    $bitmap.Save((Join-Path $OutDir "$Name.png"), [Drawing.Imaging.ImageFormat]::Png)
    $bitmap.Dispose()
    Write-Host "  shot $Name ($($Right - $Left) x $($Bottom - $Top))"
}

# The dock and $Above px over it, $Side px either side of $X (or all of it).
function Save-Dock([string]$Name, [int]$Above = 24, [int]$X = -1, [int]$Side = 0) {
    $d = Get-DockWindowRect
    $left, $right = if ($X -ge 0) { ($X - $Side), ($X + $Side) } else { ($d.Left - 16), ($d.Right + 16) }
    Save-Region $left ($d.Top - $Above) $right $d.Bottom "$script:prefix-$Name"
}

function Save-Popup([IntPtr]$Hwnd, [string]$Name) {
    $p = Get-WindowRect $Hwnd
    # The card is clipped to its rounded edge (COMPLEXREGION, 3, as big as
    # the window), so nothing of the blur shows past its corners.
    $box = New-Object KaleoCi.Design+Box
    $kind = [KaleoCi.Design]::GetWindowRgnBox($Hwnd, [ref]$box)
    $size = "$($p.Right - $p.Left) x $($p.Bottom - $p.Top)"
    $clip = "$($box.Right - $box.Left) x $($box.Bottom - $box.Top)"
    Assert ($kind -eq 3 -and $clip -eq $size) "$script:prefix $Name clipped to its rounded card (region kind $kind, $clip; window $size)"
    # The shared shadow, drawn by a window of its own round the glass.
    Assert (Test-GlassShadowUnder $Hwnd) "$script:prefix $Name has the shared glass shadow round it"
    Assert-CardDrawn $p $Name
    # Out to the dock it opened from, whichever edge that is on.
    $d = Get-DockWindowRect
    $left, $top, $right, $bottom = ($p.Left - 32), ($p.Top - 24), ($p.Right + 32), ($p.Bottom + 24)
    switch (Get-DockEdge) {
        'top' { $top = $d.Top }
        'left' { $left = $d.Left }
        'right' { $right = $d.Right }
        default { $bottom = $d.Bottom }
    }
    Save-Region $left $top $right $bottom "$script:prefix-$Name"
}

# One grabbed frame (KaleoCi.Frames: 4 bytes a pixel, B G R unused, top
# row first) as a shot.
function Save-Frame([byte[]]$Bytes, [int]$Width, [int]$Height, [string]$Name) {
    $format = [Drawing.Imaging.PixelFormat]::Format32bppRgb
    $bitmap = New-Object Drawing.Bitmap $Width, $Height, $format
    $data = $bitmap.LockBits((New-Object Drawing.Rectangle 0, 0, $Width, $Height), [Drawing.Imaging.ImageLockMode]::WriteOnly, $format)
    for ($row = 0; $row -lt $Height; $row++) {
        [Runtime.InteropServices.Marshal]::Copy($Bytes, $row * $Width * 4, [IntPtr]($data.Scan0.ToInt64() + $row * $data.Stride), $Width * 4)
    }
    $bitmap.UnlockBits($data)
    $bitmap.Save((Join-Path $OutDir "$script:prefix-$Name.png"), [Drawing.Imaging.ImageFormat]::Png)
    $bitmap.Dispose()
    Write-Host "  shot $script:prefix-$Name ($Width x $Height)"
}

# The pointer on the previews' first tile: its close button shows (Figma
# "Previews - close on hover" 830:36479), shot before Peek's 500 ms. Then,
# resting there, Peek (Figma "Previews - Peek" 830:36987): the window full
# size, every other window faded to 15% over the wallpaper as it is, with
# the dock and the previews above it, shot across the whole screen once
# the fade is done. Then what the shot must show (Assert-PeekLook).
# Chat opens right under Mail (both at 60,60): it is moved aside for this,
# so a point in a faded window has that one window under it, not two.
function Save-PreviewHoverAndPeek([string]$Wallpaper) {
    $button = New-Object Windows.Automation.PropertyCondition($Uia::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
    $first = $Uia::FromHandle((Get-PreviewHwnd)).FindAll($Tree::Descendants, $button) | Where-Object { $_.Current.Name -match '^Show ' } | Select-Object -First 1
    Assert ($null -ne $first) "$script:prefix the previews have a tile to rest on"
    if ($null -eq $first) { return }
    $screen = Get-MonitorRect (Get-DockHwnd)
    $chat = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Chat')
    $chatWas = Get-WindowRect $chat
    $chatWidth = $chatWas.Right - $chatWas.Left
    $chatHeight = $chatWas.Bottom - $chatWas.Top
    [void][KaleoCi.Native]::MoveWindow($chat, $screen.Right - $chatWidth - 24, $screen.Top + 24, $chatWidth, $chatHeight, $true)
    Start-Sleep -Milliseconds 300
    $width = $screen.Right - $screen.Left
    $height = $screen.Bottom - $screen.Top
    $points = Get-PeekPoints (Get-WindowRect (Get-PreviewHwnd))
    $before = Get-ScreenBitmap $screen.Left $screen.Top $width $height
    $during = $null
    try {
        $t = Get-Centre $first
        Move-Pointer $t.X $t.Y
        Start-Sleep -Milliseconds 200
        $card = Get-WindowRect (Get-PreviewHwnd)
        $d = Get-DockWindowRect
        Save-Region ($card.Left - 32) ($card.Top - 24) ($card.Right + 32) $d.Bottom "$script:prefix-c-previews-close-hover"
        $close = $Uia::FromHandle((Get-PreviewHwnd)).FindAll($Tree::Descendants, $button) | Where-Object { $_.Current.Name -match '^Close ' } | Select-Object -First 1
        Assert ($null -ne $close) "$script:prefix each tile has a close button named for Narrator"
        Start-Sleep -Milliseconds 700
        $peek = [KaleoCi.Native]::FindWindowW('KaleoPeek', [NullString]::Value)
        Assert ($peek -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($peek)) "$script:prefix Peek shows after resting 500 ms on a tile"
        Save-Region $screen.Left $screen.Top $screen.Right $screen.Bottom "$script:prefix-c-peek"
        $during = Get-ScreenBitmap $screen.Left $screen.Top $width $height
        Assert-PeekLook $points $before $during $screen $Wallpaper
    } finally {
        $before.Dispose()
        if ($during) { $during.Dispose() }
        [void][KaleoCi.Native]::MoveWindow($chat, $chatWas.Left, $chatWas.Top, $chatWidth, $chatHeight, $true)
    }
}

function Get-ClassOf([IntPtr]$Hwnd) {
    $name = New-Object Text.StringBuilder 128
    [void][KaleoCi.Layers]::GetClassNameW($Hwnd, $name, 128)
    return $name.ToString()
}

# The visible frames of the test's windows: Mail, Chat and every Notepad.
function Get-SceneFrames {
    $frames = @()
    foreach ($title in 'Mail', 'Chat') {
        $h = [KaleoCi.Native]::FindWindowW([NullString]::Value, $title)
        if ($h -ne [IntPtr]::Zero) { $frames += [pscustomobject]@{ Hwnd = $h; Name = $title; Frame = (Get-FrameBounds $h) } }
    }
    $h = [IntPtr]::Zero
    while (($h = [KaleoCi.Native]::FindWindowExW([IntPtr]::Zero, $h, 'Notepad', [NullString]::Value)) -ne [IntPtr]::Zero) {
        if ([KaleoCi.Native]::IsWindowVisible($h)) { $frames += [pscustomobject]@{ Hwnd = $h; Name = 'Notepad'; Frame = (Get-FrameBounds $h) } }
    }
    return $frames
}

function Test-InRect($Rect, [int]$X, [int]$Y, [int]$Margin) {
    return $X -ge $Rect.Left - $Margin -and $X -lt $Rect.Right + $Margin -and $Y -ge $Rect.Top - $Margin -and $Y -lt $Rect.Bottom + $Margin
}

# Where Peek's look is judged, read before Peek (Peek's own windows are
# transparent to the pointer, but nothing is left to chance). Bare: on the
# desktop, 48 px clear of every test window (their shadows show outside
# Peek, not in it) and right of the desktop icons. Inside: in Mail or
# Chat, with no other test window there or under it. All above the
# previews and the dock, which stay above Peek.
function Get-PeekPoints($Card) {
    $screen = Get-MonitorRect (Get-DockHwnd)
    $frames = Get-SceneFrames
    $limit = $Card.Top - 48
    $bare = [Collections.Generic.List[object]]::new()
    for ($y = $screen.Top + 40; $y -lt $limit; $y += 61) {
        for ($x = $screen.Left + 400; $x -lt $screen.Right - 40; $x += 89) {
            if (@($frames | Where-Object { Test-InRect $_.Frame $x $y 48 }).Count -gt 0) { continue }
            if ((Get-ClassOf (Get-WindowAtPoint $x $y)) -notin 'Progman', 'WorkerW') { continue }
            $bare.Add([pscustomobject]@{ X = $x; Y = $y })
        }
    }
    $inside = [Collections.Generic.List[object]]::new()
    foreach ($window in @($frames | Where-Object { $_.Name -in 'Mail', 'Chat' })) {
        $f = $window.Frame
        for ($y = $f.Top + 12; $y -lt [math]::Min($f.Bottom - 12, $limit); $y += 16) {
            for ($x = $f.Left + 12; $x -lt $f.Right - 12; $x += 16) {
                if (@($frames | Where-Object { $_.Hwnd -ne $window.Hwnd -and (Test-InRect $_.Frame $x $y 8) }).Count -gt 0) { continue }
                if ((Get-WindowAtPoint $x $y) -ne $window.Hwnd) { continue }
                $inside.Add([pscustomobject]@{ X = $x; Y = $y; Name = $window.Name })
            }
        }
    }
    return [pscustomobject]@{ Bare = $bare; Inside = $inside }
}

# A 3 x 3 average of a bitmap around (x, y), in its own pixels.
function Get-BitmapColour($Bitmap, [int]$X, [int]$Y) {
    $r = 0; $g = 0; $b = 0
    for ($i = -1; $i -le 1; $i++) { for ($j = -1; $j -le 1; $j++) { $p = $Bitmap.GetPixel($X + $i, $Y + $j); $r += $p.R; $g += $p.G; $b += $p.B } }
    return [Drawing.Color]::FromArgb([int]($r / 9), [int]($g / 9), [int]($b / 9))
}

# Peek has no dark layer: the wallpaper away from every window is as it
# was before Peek (within 12 of 255 a channel). A faded window shows at
# 15%: at a point in Mail or Chat, the colour during Peek is the
# wallpaper there (read from the picture, which the screen shows 1:1) with
# a share of the window's own colour (read before Peek) of at most 20%,
# and at least 5%, so the window still shows. Judged at the point where
# window and wallpaper differ most.
function Assert-PeekLook($Points, $Before, $During, $Screen, [string]$Wallpaper) {
    $bare = @($Points.Bare)
    Assert ($bare.Count -ge 3) "$script:prefix Peek: at least 3 points of bare wallpaper to judge (found $($bare.Count))"
    $worst = 0; $at = ''
    foreach ($p in $bare) {
        $x = $p.X - $Screen.Left; $y = $p.Y - $Screen.Top
        $was = Get-BitmapColour $Before $x $y
        $now = Get-BitmapColour $During $x $y
        $diff = Get-ColourDistance $was $now
        if ($diff -ge $worst) { $worst = $diff; $at = "$($p.X),$($p.Y) $(Format-Colour $was) then $(Format-Colour $now)" }
    }
    Assert ($worst -le 12) "$script:prefix Peek leaves the wallpaper as it is, no dark layer: off by $worst at most over $($bare.Count) points (worst at $at)"
    $picture = New-Object Drawing.Bitmap $Wallpaper
    try {
        $best = $null; $spread = 0
        foreach ($p in @($Points.Inside)) {
            $x = $p.X - $Screen.Left; $y = $p.Y - $Screen.Top
            if ($x -lt 1 -or $y -lt 1 -or $x -ge $picture.Width - 1 -or $y -ge $picture.Height - 1) { continue }
            $window = Get-BitmapColour $Before $x $y
            $paper = Get-BitmapColour $picture $x $y
            $d = Get-ColourDistance $window $paper
            if ($d -gt $spread) { $spread = $d; $best = [pscustomobject]@{ P = $p; Window = $window; Paper = $paper } }
        }
        Assert ($null -ne $best -and $spread -ge 40) "$script:prefix Peek: a point in Mail or Chat, alone there, where window and wallpaper differ by 40 or more ($(@($Points.Inside).Count) points, best $spread)"
        if ($null -eq $best -or $spread -lt 40) { return }
        $now = Get-BitmapColour $During ($best.P.X - $Screen.Left) ($best.P.Y - $Screen.Top)
        $dot = 0.0; $norm = 0.0
        foreach ($c in 'R', 'G', 'B') {
            $w = [double]$best.Window.$c - $best.Paper.$c
            $dot += ([double]$now.$c - $best.Paper.$c) * $w
            $norm += $w * $w
        }
        $share = [math]::Round($dot / $norm, 3)
        $detail = "at $($best.P.X),$($best.P.Y) in $($best.P.Name): window $(Format-Colour $best.Window), wallpaper $(Format-Colour $best.Paper), Peek $(Format-Colour $now)"
        Write-Host "  $script:prefix Peek: a faded window shows at $([math]::Round($share * 100, 1))% $detail"
        Assert ($share -le 0.20) "$script:prefix Peek fades other windows: at most 20% window, at least 80% wallpaper (window share $share $detail)"
        Assert ($share -ge 0.05) "$script:prefix Peek fades other windows, not away: at least 5% window (window share $share $detail)"
    } finally {
        $picture.Dispose()
    }
}

# The pointer crossing the dock's edge must change nothing on screen but
# what hover itself draws: the owner's recording showed one frame at every
# crossing with the whole dock a room's height too high, wallpaper under
# it and every icon dimmed (the window was resized for hover). 20 crossings,
# in and out over the middle of the glass, clear of every icon; every
# fifth starts after 11 s away, so the dock wakes from its idle memory
# level. Every frame the screen composes is grabbed and scored against
# the dock at rest: the share of the dock's middle (its room and its band)
# that changed, and the brightness of the apps' icons.
function Test-EdgeCrossings([double]$Scale) {
    try { Watch-EdgeCrossings $Scale } catch { Assert $false "$script:prefix edge crossings: $($_.Exception.Message)" }
}
function Watch-EdgeCrossings([double]$Scale) {
    $band = Get-DockWindowRect
    $frame = Get-DockWindowFrame
    $room = $band.Top - $frame.Top
    Assert ($room -gt 0) "$script:prefix at rest the dock's room for magnified icons is clipped away ($room px above the glass)"
    if ($room -le 0) { return }
    $width = $frame.Right - $frame.Left
    $height = $frame.Bottom - $frame.Top
    # The pointer crosses at the clock, which doesn't magnify; the first
    # icons are watched, far beyond the reach of the magnify, so any change
    # there is the dock itself moving or dimming. Their full height is
    # watched, room included.
    $clock = Wait-Button '^\d{1,2}:\d{2}\b'
    $first = @(Get-DockButtons | Where-Object { $_.Current.Name -match '^(Start|File Explorer|Microsoft Edge|Terminal)' })
    Assert (($null -ne $clock) -and ($first.Count -ge 4)) "$script:prefix the crossing check finds the clock and the first four icons ($(($first | ForEach-Object { $_.Current.Name }) -join " | "))"
    if (($null -eq $clock) -or ($first.Count -lt 4)) { return }
    # Only their columns are grabbed: a smaller grab is a faster one, so
    # fewer frames go unseen.
    $left = [int]($first | ForEach-Object { $_.Current.BoundingRectangle.Left } | Measure-Object -Minimum).Minimum
    $right = [int]($first | ForEach-Object { $_.Current.BoundingRectangle.Right } | Measure-Object -Maximum).Maximum
    $width = $right - $left
    $watched = [int[]]@(0, 0, $width, $height)
    $boxes = [Collections.Generic.List[int]]::new()
    foreach ($button in $first) {
        $c = Get-Centre $button
        $x = $c.X - $left
        $y = $c.Y - $frame.Top
        $boxes.AddRange([int[]]@(($x - 3), ($y - 3), ($x + 3), ($y + 3)))
    }
    $across = (Get-Centre $clock).X
    $in = [int](($band.Top + $band.Bottom) / 2)
    $out = $frame.Top - [int](48 * $Scale)
    $result = [KaleoCi.Frames]::Watch($left, $frame.Top, $width, $height, $watched, $boxes.ToArray(), $across, $in, $across, $out, 20, 400, 5, 11000, $room)
    $perSecond = [math]::Round($result.Grabs / ($result.WatchedMilliseconds / 1000), 0)
    Write-Host "  $script:prefix crossings: $($result.Crossings) ($($result.FromIdle) from idle), $($result.Grabs) frames grabbed ($perSecond a second), worst moved $([math]::Round($result.WorstMoved * 100, 2))% of the first four icons' columns ($width x $height px), worst dimmed $([math]::Round($result.WorstDimmed * 100, 2))% (frame $($result.WorstGrab)); the dock $room px higher would read $([math]::Round($result.ShiftSeen * 100, 1))% moved"
    Save-Frame $result.Rest $width $height 'm-crossing-rest'
    Save-Frame $result.Worst $width $height 'm-crossing-worst'
    Assert ($result.ShiftSeen -ge 0.05) "$script:prefix the crossing check would see the dock $room px higher ($([math]::Round($result.ShiftSeen * 100, 1))% of the first icons' columns change)"
    # Each grab lands on a 60 Hz frame with odds of about rate/60. A jump
    # shown for one frame at each of the 2 x 20 edge crossings goes wholly
    # unseen only if every one of those 40 frames is missed.
    $seen = [math]::Min(1.0, $perSecond / 60.0)
    $missed = [math]::Pow(1.0 - $seen, 2 * $result.Crossings)
    Assert (($result.Crossings -ge 20) -and ($missed -lt 1e-6)) "$script:prefix the crossing check would catch a one-frame jump at every crossing ($perSecond grabs a second, $($result.Crossings) crossings in and out; missed with odds $($missed.ToString('0.0e0')))"
    Assert ($result.WorstMoved -le 0.005) "$script:prefix no frame across 20 crossings moves the dock (worst: $([math]::Round($result.WorstMoved * 100, 2))% of the first icons' columns changed)"
    Assert ($result.WorstDimmed -le 0.05) "$script:prefix no frame across 20 crossings dims the icons (worst: $([math]::Round($result.WorstDimmed * 100, 2))% darker)"
}

# The clear room above the dock takes no clicks, an icon magnified or not:
# the window takes the pointer on the glass and the magnified icons only
# (dock.rs, Clip), as the taskbar never takes clicks above itself. The
# pointer rests on File Explorer until the window's shape reaches the
# magnified icon's top, then jumps straight up and clicks at once: a
# window behind the dock gets the click. Twice: in the room between the
# window's top and that icon (inside the dock's window, so the check
# bites), and 10 px above the icon as drawn, which at 100% is just past
# the window's top (the room is 16 px; the icon reaches 6 px into it).
function Test-ClickAbove([double]$Scale) {
    try { Watch-ClickAbove $Scale } catch { Assert $false "$script:prefix clicks above the magnified icons: $($_.Exception.Message)" }
}
function Watch-ClickAbove([double]$Scale) {
    $hwnd = Get-DockHwnd
    $log = Join-Path $work "clicks-$script:prefix.txt"
    Remove-Item $log -Force -ErrorAction SilentlyContinue
    Move-Pointer 0 0
    $backdrop = Start-Backdrop '#D8D4CC' -ClickLog $log
    try {
        Start-Sleep -Milliseconds 600
        $frame = Get-DockWindowFrame
        $band = Get-DockWindowRect
        $icon = Wait-Button '^File Explorer'
        # At rest: magnify grows the icon to 1.35 from its bottom
        # (magnify.ts, Apps.css).
        $box = $icon.Current.BoundingRectangle
        $c = Get-Centre $icon
        $drawnTop = [int][math]::Floor($box.Bottom - 1.35 * $box.Height)
        $slack = [int][math]::Ceiling(4 * $Scale)
        foreach ($where in 'room', 'above') {
            Move-Pointer $c.X $c.Y
            $script:reach = $null
            try {
                Wait-Until -TimeoutMs 2000 -What "the window's shape up to the magnified icon" -Condition {
                    $script:reach = Get-DockWindowRect
                    $script:reach.Top -le $drawnTop
                } | Out-Null
            } catch { }
            $top = $script:reach.Top
            Assert (($top -le $drawnTop) -and ($top -ge $drawnTop - $slack)) "$script:prefix File Explorer magnified: the dock takes the pointer up to its top and no further (shape from $top, icon drawn from $drawnTop, glass $($band.Top), window $($frame.Top))"
            if ($where -eq 'room') {
                $y = [int][math]::Floor(($frame.Top + $top) / 2)
                $what = "in the room above it ($y, window from $($frame.Top))"
                Assert (($y -ge $frame.Top) -and ($y -lt $top)) "$script:prefix the click $what is inside the dock's window, above the magnified icon"
            } else {
                $y = $drawnTop - [int][math]::Round(10 * $Scale)
                $what = "10 px above it ($y)"
            }
            $under = Get-WindowAtPoint $c.X $y
            Assert ($under -ne $hwnd) "$script:prefix while File Explorer is magnified, the point $what belongs to the window behind, not the dock"
            $before = @(Get-Content $log -ErrorAction SilentlyContinue).Count
            Send-PointerTo $c.X $y
            [KaleoCi.Native]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero) # LEFTDOWN
            [KaleoCi.Native]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero) # LEFTUP
            $script:clicks = @()
            try {
                Wait-Until -TimeoutMs 3000 -What 'the click in the window behind' -Condition {
                    $script:clicks = @(Get-Content $log -ErrorAction SilentlyContinue)
                    $script:clicks.Count -gt $before
                } | Out-Null
            } catch { }
            $new = @($script:clicks | Select-Object -Skip $before)
            $hit = @($new | Where-Object {
                    $p = $_ -split ','
                    ($p.Count -eq 2) -and ([math]::Abs([int]$p[0] - $c.X) -le 1) -and ([math]::Abs([int]$p[1] - $y) -le 1)
                })
            Assert ($hit.Count -eq 1) "$script:prefix a click $what, straight off the magnified icon, reaches the window behind the dock (it got: $($new -join '; '))"
        }
    } finally {
        Stop-Backdrop $backdrop
        Move-Pointer 0 0
    }
}

# Whether this machine draws Windows' blur behind a window at all
# (blur-check.ps1). Where it draws it black, every popup card is its fill
# over black, so a black card can't be told from a fault.
$script:blurCheck = "$(& (Get-Process -Id $PID).Path -NoProfile -File (Join-Path $PSScriptRoot 'blur-check.ps1'))".Trim()
Write-Host "blur behind a plain window on this machine: $script:blurCheck"

# Where this machine draws no blur, the dock starts solid whatever the
# switch (KD-071), and every shot here would be of solid surfaces, with
# nothing for transparency effects off to change. The shots are of the
# glass, so on such a machine they ask for it without the blur
# (KALEO_BLUR=off), as Test-TransparencyOff does. That the dock is solid
# here is KD-071's own case (Test-NoBlurSolid), started without it.
function Restore-Blur {
    if ($script:blurCheck -notlike 'blur*') { $env:KALEO_BLUR = 'off' }
    else { Remove-Item Env:\KALEO_BLUR -ErrorAction SilentlyContinue }
}
Restore-Blur

# The card shows its glass over what is behind it. The fill is
# translucent, so over a backdrop that isn't dark the card can't be much
# darker than that backdrop: a card drawn without its blur shows the fill
# over black. Compared with the backdrop just above and beside the window
# (the shadow falls mostly below), as medians of the brightest channel.
# Not judged with transparency effects off (the fill is opaque), over a
# dark backdrop (black is then what correct glass looks like), or where
# this machine draws the blur black.
function Assert-CardDrawn($Rect, [string]$Name) {
    if ($script:prefix -like '*-solid') { return }
    $inset = 6
    $w = $Rect.Right - $Rect.Left - 2 * $inset; $h = $Rect.Bottom - $Rect.Top - 2 * $inset
    if ($w -le 0 -or $h -le 0) { return }
    $card = Get-ScreenBitmap ($Rect.Left + $inset) ($Rect.Top + $inset) $w $h
    $inside = for ($y = 0; $y -lt $h; $y += 3) { for ($x = 0; $x -lt $w; $x += 3) { $c = $card.GetPixel($x, $y); [math]::Max($c.R, [math]::Max($c.G, $c.B)) } }
    $card.Dispose()
    $ring = Get-ScreenBitmap ($Rect.Left - 8) ($Rect.Top - 8) ($Rect.Right - $Rect.Left + 16) ($Rect.Bottom - $Rect.Top + 8)
    $rw = $ring.Width; $rh = $ring.Height
    $around = @(
        for ($x = 8; $x -lt $rw - 8; $x += 3) { for ($y = 1; $y -lt 5; $y += 2) { $ring.GetPixel($x, $y) } }
        for ($y = 12; $y -lt $rh - 4; $y += 3) { foreach ($x in 1, 3, ($rw - 4), ($rw - 2)) { $ring.GetPixel($x, $y) } }
    ) | ForEach-Object { [math]::Max($_.R, [math]::Max($_.G, $_.B)) }
    $ring.Dispose()
    $cardMid = ($inside | Sort-Object)[[int]($inside.Count / 2)]
    $aroundMid = ($around | Sort-Object)[[int]($around.Count / 2)]
    $detail = "card $cardMid, around it $aroundMid"
    if ($script:blurCheck -notlike 'blur*') {
        Write-GlassNotJudged $Name 'this machine draws the blur black' $detail
    } elseif ($aroundMid -lt 48) {
        Write-GlassNotJudged $Name 'over a dark backdrop black glass looks the same' $detail
    } else {
        Assert ($cardMid * 10 -ge $aroundMid * 3) "$script:prefix $Name is drawn, not black ($detail)"
    }
}

# Figma 682:56984: an app dragged off the dock is its rounded glass tile at
# 55%, "Let go to cancel" under it, and nothing else. Shot while held, then
# the same place once it has gone: outside the tile's rounded shape, above
# the label, the screen must be what was there anyway (no box, no blur);
# the icon itself must show.
function Test-Ghost([string]$App, [double]$Scale) {
    $c = Get-Centre (Wait-Button "^$App, ")
    $up = [int](200 * $Scale)
    Move-Pointer $c.X $c.Y
    Send-PointerTo $c.X $c.Y
    Start-Sleep -Milliseconds 100
    [KaleoCi.Native]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
    $held = $true
    try {
        for ($i = 1; $i -le 10; $i++) {
            Send-PointerTo $c.X ($c.Y - [int]($up * $i / 10))
            Start-Sleep -Milliseconds 16
        }
        Wait-Until -TimeoutMs 2000 -What 'the dragged icon by the pointer' -Condition { Test-FlyoutShown } | Out-Null
        Start-Sleep -Milliseconds 400
        $g = Get-WindowRect (Get-FlyoutHwnd)
        $d = Get-DockWindowRect
        Save-Region ($g.Left - 32) ($g.Top - 24) ($g.Right + 32) $d.Bottom "$script:prefix-k-dragged-off"
        $w = $g.Right - $g.Left
        $h = $g.Bottom - $g.Top
        $with = Get-ScreenBitmap $g.Left $g.Top $w $h
        # Let go off the dock, in the screen's corner: a cancel, and the
        # window hides. Then the background alone, same place.
        Send-PointerTo 0 0
        Start-Sleep -Milliseconds 50
        [KaleoCi.Native]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
        $held = $false
        Wait-Until -TimeoutMs 2000 -What 'the dragged icon gone' -Condition { -not [KaleoCi.Native]::IsWindowVisible((Get-FlyoutHwnd)) } | Out-Null
        Start-Sleep -Milliseconds 300
        $without = Get-ScreenBitmap $g.Left $g.Top $w $h
        $tile = [int][math]::Round(48 * $Scale)
        $tileLeft = [int](($w - $tile) / 2)
        $inset = [int][math]::Round(2 * $Scale)
        $points = @(
            @{ What = 'the window corner'; X = 1; Y = 1 },
            @{ What = 'beside the tile'; X = [math]::Max(1, $tileLeft - [int](12 * $Scale)); Y = [int]($tile / 2) },
            @{ What = "the tile's top-left, outside its rounded corner"; X = $tileLeft + $inset; Y = $inset },
            @{ What = "the tile's top-right, outside its rounded corner"; X = $tileLeft + $tile - 1 - $inset; Y = $inset }
        )
        foreach ($p in $points) {
            $diff = Get-ColourDistance $with.GetPixel($p.X, $p.Y) $without.GetPixel($p.X, $p.Y)
            Assert ($diff -le 6) "$script:prefix dragged-off: nothing painted at $($p.What) ($($p.X),$($p.Y) differs by $diff)"
        }
        $mid = [int]($tile / 2)
        $diff = Get-ColourDistance $with.GetPixel($tileLeft + $mid, $mid) $without.GetPixel($tileLeft + $mid, $mid)
        Assert ($diff -gt 6) "$script:prefix dragged-off: the icon shows in its tile (differs by $diff)"
        $with.Dispose()
        $without.Dispose()
    } finally {
        if ($held) { [KaleoCi.Native]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero) }
    }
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

# A busy wallpaper: a soft gradient with bright and dark shapes, so glass,
# glow and ink are seen over detail, not over a flat colour.
# The plain ones (a soft gradient, or one flat mid-grey) are for the tone
# check, where the picture alone must decide.
function New-Wallpaper([string]$Tone, [switch]$Plain) {
    $kind = if ($Plain) { "plain-$Tone" } else { $Tone }
    $path = Join-Path $work "wallpaper-$kind.bmp"
    $bitmap = New-Object Drawing.Bitmap 1920, 1080
    $g = [Drawing.Graphics]::FromImage($bitmap)
    $from, $to = switch ($Tone) { 'light' { '#EDE6DA', '#B9D3E8' } 'dark' { '#141820', '#3A2C4A' } default { '#767676', '#767676' } }
    $rect = New-Object Drawing.Rectangle 0, 0, 1920, 1080
    $brush = New-Object Drawing.Drawing2D.LinearGradientBrush($rect, [Drawing.ColorTranslator]::FromHtml($from), [Drawing.ColorTranslator]::FromHtml($to), 30.0)
    $g.FillRectangle($brush, $rect)
    if ($Plain) {
        $g.Dispose()
        $bitmap.Save($path, [Drawing.Imaging.ImageFormat]::Bmp)
        $bitmap.Dispose()
        return $path
    }
    $random = New-Object Random 7
    $colours = if ($Tone -eq 'light') { '#F2B134', '#E5604B', '#5FA8D3', '#F7F5F0', '#2E4057', '#8BC34A' } else { '#F2B134', '#E5604B', '#5FA8D3', '#0B0D11', '#C9D6DF', '#7E57C2' }
    for ($i = 0; $i -lt 90; $i++) {
        $c = [Drawing.ColorTranslator]::FromHtml($colours[$i % $colours.Count])
        $fill = New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb(150, $c))
        $size = $random.Next(40, 320)
        $g.FillEllipse($fill, $random.Next(-100, 1920), $random.Next(-100, 1080), $size, [int]($size * (0.5 + $random.NextDouble())))
        $fill.Dispose()
    }
    $g.Dispose()
    $bitmap.Save($path, [Drawing.Imaging.ImageFormat]::Bmp)
    $bitmap.Dispose()
    return $path
}

function Set-AppTheme([string]$Tone) {
    $light = if ($Tone -eq 'light') { 1 } else { 0 }
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
    Set-ItemProperty -Path $key -Name AppsUseLightTheme -Value $light -Type DWord
    Set-ItemProperty -Path $key -Name SystemUsesLightTheme -Value $light -Type DWord
}

# SPI_SETDESKWALLPAPER, saved and broadcast to every window, as Settings does.
function Set-Wallpaper([string]$Path) {
    [void][KaleoCi.Design]::SystemParametersInfoW(0x0014, 0, $Path, 3)
}

function Set-Tone([string]$Tone) {
    Set-AppTheme $Tone
    Set-Wallpaper (New-Wallpaper $Tone)
}

# Auto tone: the wallpaper behind the dock picks the ink, whatever Windows'
# app theme says, and a new wallpaper is picked up while the dock runs.
# Where the picture is mid-grey, Windows' app theme decides.
function Test-WallpaperTone {
    Set-DisplayScale 100
    $script:prefix = '100-tone'
    Write-Host '== Auto tone follows the wallpaper'
    Set-AppTheme 'dark'
    Set-Wallpaper (New-Wallpaper 'light' -Plain)
    $at = Get-LogLength
    $run = Start-Dock $dock
    try {
        $steps = @(
            @{ Theme = 'dark'; Wallpaper = $null; Expect = 'tone=Light reason=Wallpaper'; Shot = 'i-light-wallpaper-windows-dark' }
            @{ Theme = 'dark'; Wallpaper = (New-Wallpaper 'dark' -Plain); Expect = 'tone=Dark reason=Wallpaper'; Shot = 'j-dark-wallpaper-while-running' }
            @{ Theme = 'light'; Wallpaper = (New-Wallpaper 'grey' -Plain); Expect = 'tone=Light reason=MidToneFollowsWindows'; Shot = 'k-grey-wallpaper-windows-light' }
        )
        foreach ($step in $steps) {
            Set-AppTheme $step.Theme
            if ($step.Wallpaper) { Set-Wallpaper $step.Wallpaper }
            $found = $false
            try {
                Wait-Until -TimeoutMs 8000 -What $step.Expect -Condition { (Read-LogSince $at) -match "tone: picked $($step.Expect)" } | Out-Null
                $found = $true
            } catch {
                (Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'tone:' } | Select-Object -Last 6 | ForEach-Object { Write-Host "  log | $($_.Trim())" }
            }
            Assert $found "the dock picks $($step.Expect) ($($step.Shot))"
            $at = Get-LogLength
            Start-Sleep -Milliseconds 600
            Save-Dock $step.Shot
        }
    } finally {
        Stop-Dock $dock $run.Process
    }
}

# --- Test apps: one window, and one that flashes on request ----------------

$csc = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
foreach ($name in 'Mail', 'Chat') {
    $source = Join-Path $work "$name.cs"
    Set-Content -Path $source -Value @"
using System; using System.IO; using System.Reflection; using System.Runtime.InteropServices; using System.Windows.Forms;
[assembly: AssemblyTitle("$name")]
[assembly: AssemblyProduct("$name")]
static class App {
    [StructLayout(LayoutKind.Sequential)] struct FLASHWINFO { public uint cbSize; public IntPtr hwnd; public uint dwFlags; public uint uCount; public uint dwTimeout; }
    [DllImport("user32.dll")] static extern bool FlashWindowEx(ref FLASHWINFO info);
    [STAThread] static void Main(string[] args) {
        var form = new Form { Text = "$name", Width = 420, Height = 300, StartPosition = FormStartPosition.Manual, Left = 60, Top = 60 };
        var timer = new Timer { Interval = 100 };
        string trigger = Path.Combine(args[0], "$name.flash");
        timer.Tick += (s, e) => {
            if (!File.Exists(trigger)) return;
            File.Delete(trigger);
            var info = new FLASHWINFO(); info.cbSize = (uint)Marshal.SizeOf(info); info.hwnd = form.Handle; info.dwFlags = 0x0E;
            FlashWindowEx(ref info);
        };
        timer.Start();
        Application.Run(form);
    }
}
"@
    & $csc /nologo /target:winexe "/out:$(Join-Path $work "$name.exe")" /r:System.Windows.Forms.dll $source | Out-Host
}

# A window in one colour, for the pictures in Kaleo's Alt+Tab: 640 x 400, of
# another size ("300x620") or minimised ("min"); its icon is all magenta.
$swatchIcon = Join-Path $work 'Swatch.ico'
$bitmap = New-Object Drawing.Bitmap 256, 256
$graphics = [Drawing.Graphics]::FromImage($bitmap)
$graphics.Clear([Drawing.Color]::FromArgb(255, 0, 255))
$graphics.Dispose()
$png = New-Object IO.MemoryStream
$bitmap.Save($png, [Drawing.Imaging.ImageFormat]::Png)
$bitmap.Dispose()
# One picture of 256 x 256 (0 stands for it), a PNG, right after the header.
$head = [byte[]](0, 0, 1, 0, 1, 0, 0, 0, 0, 0, 1, 0, 32, 0) + [BitConverter]::GetBytes([int]$png.Length) + [BitConverter]::GetBytes(22)
[IO.File]::WriteAllBytes($swatchIcon, [byte[]]($head + $png.ToArray()))
$source = Join-Path $work 'Swatch.cs'
Set-Content -Path $source -Value @'
using System; using System.Drawing; using System.Reflection; using System.Windows.Forms;
[assembly: AssemblyTitle("Swatch")]
[assembly: AssemblyProduct("Swatch")]
static class App {
    [STAThread] static void Main(string[] args) {
        string how = args.Length > 2 ? args[2] : "640x400";
        bool min = how == "min";
        string[] size = (min ? "640x400" : how).Split('x');
        Application.Run(new Form {
            Text = args[0], BackColor = ColorTranslator.FromHtml(args[1]), Width = int.Parse(size[0]), Height = int.Parse(size[1]),
            StartPosition = FormStartPosition.Manual, Left = 40, Top = 40,
            WindowState = min ? FormWindowState.Minimized : FormWindowState.Normal
        });
    }
}
'@
& $csc /nologo /target:winexe "/out:$(Join-Path $work 'Swatch.exe')" "/win32icon:$swatchIcon" /r:System.Windows.Forms.dll /r:System.Drawing.dll $source | Out-Host

# --- Popup tone ------------------------------------------------------------

# WCAG contrast of two opaque colours.
function Get-Luminance([Drawing.Color]$C) {
    $l = foreach ($v in $C.R, $C.G, $C.B) {
        $s = $v / 255
        if ($s -le 0.04045) { $s / 12.92 } else { [math]::Pow(($s + 0.055) / 1.055, 2.4) }
    }
    0.2126 * $l[0] + 0.7152 * $l[1] + 0.0722 * $l[2]
}
function Get-Contrast([Drawing.Color]$A, [Drawing.Color]$B) {
    $x = Get-Luminance $A
    $y = Get-Luminance $B
    ([math]::Max($x, $y) + 0.05) / ([math]::Min($x, $y) + 0.05)
}

# The ink each tone draws text in, from the tokens the app is built with.
$tokens = Get-Content (Join-Path $PSScriptRoot '../../src/styles/tokens.css') -Raw
$inks = [regex]::Matches($tokens, '--kd-ink-primary:\s*(#[0-9A-Fa-f]{6})') | Select-Object -First 2 | ForEach-Object { [Drawing.ColorTranslator]::FromHtml($_.Groups[1].Value) }
$script:ink = @{ Light = $inks[0]; Dark = $inks[1] }
# The faintest one a small text is drawn in: what reads in it reads in all.
$faint = [regex]::Matches($tokens, '--kd-ink-tertiary:\s*(#[0-9A-Fa-f]{6})') | Select-Object -First 2 | ForEach-Object { [Drawing.ColorTranslator]::FromHtml($_.Groups[1].Value) }
$script:faintInk = @{ Light = $faint[0]; Dark = $faint[1] }
$second = [regex]::Matches($tokens, '--kd-ink-secondary:\s*(#[0-9A-Fa-f]{6})') | Select-Object -First 2 | ForEach-Object { [Drawing.ColorTranslator]::FromHtml($_.Groups[1].Value) }
$script:secondInk = @{ Light = $second[0]; Dark = $second[1] }

# A card's faintest ink at 4.5:1 on its bare glass as it is on screen: in its
# padding, left, right and at the top. Judged on every machine, also where it
# draws the blur black: that is what a buyer may have (KD-343).
function Assert-CardReads($Rect, [string]$Tone, [string]$Name) {
    $look = if ($Tone -eq 'dark') { 'Dark' } else { 'Light' }
    $y = [int](($Rect.Top + $Rect.Bottom) / 2)
    $points = @(@{ X = $Rect.Left + 5; Y = $y }, @{ X = $Rect.Right - 6; Y = $y }, @{ X = [int](($Rect.Left + $Rect.Right) / 2); Y = $Rect.Top + 5 })
    $seen = foreach ($p in $points) { Get-ScreenColour $p.X $p.Y }
    $least = ($seen | ForEach-Object { Get-Contrast $script:faintInk[$look] $_ } | Measure-Object -Minimum).Minimum
    Assert ($least -ge 4.5) "$script:prefix $Name reads: its faintest $look ink at $([math]::Round($least, 2)):1 or more ($(($seen | ForEach-Object { Format-Colour $_ }) -join ', '))"
}

# The look the core logged for the popup `$What` since `$Since`.
function Get-PopupLook([long]$Since, [string]$What) {
    $line = (Read-LogSince $Since) -split "`n" | Where-Object { $_ -match 'popup tone: picked' -and $_ -match "what=`"?$What" } | Select-Object -Last 1
    Write-Host "  log | $("$line".Trim())"
    if ("$line" -notmatch 'tone=(\w+) guard=(\w+) worst=([\d.]+)') { return $null }
    @{ Tone = $Matches[1]; Guard = $Matches[2] -eq 'true'; Worst = [double]$Matches[3] }
}

# The ink of `$Tone` over the glass at each point (screen pixels), as drawn:
# a 3 x 3 average, clear of text and the rim.
function Assert-InkContrast([string]$Tone, [object[]]$Points, [string]$What) {
    foreach ($p in $Points) {
        $bitmap = Get-ScreenBitmap ($p.X - 1) ($p.Y - 1) 3 3
        $r = 0; $g = 0; $b = 0
        for ($x = 0; $x -lt 3; $x++) { for ($y = 0; $y -lt 3; $y++) { $c = $bitmap.GetPixel($x, $y); $r += $c.R; $g += $c.G; $b += $c.B } }
        $bitmap.Dispose()
        $glass = [Drawing.Color]::FromArgb([int]($r / 9), [int]($g / 9), [int]($b / 9))
        $ratio = [math]::Round((Get-Contrast $script:ink[$Tone] $glass), 2)
        Assert ($ratio -ge 4.5) "$script:prefix $What`: $Tone ink at $ratio`:1 over the glass at $($p.X),$($p.Y) (#$($glass.R.ToString('X2'))$($glass.G.ToString('X2'))$($glass.B.ToString('X2')))"
    }
}

# What the closed Island's letters read in a picture of the screen
# (Letters.cs): 4.5:1 against the pixels right around them, and what lies
# behind them there standing out by no more than 1.3, KD Tester's limit: a
# word of a widget under them has good contrast and still runs through them
# (KD-497).
function Assert-Letters([double]$Contrast, [double]$Clutter, [string]$What) {
    Assert ($Contrast -ge 4.5) "$What`: its letters at $([math]::Round($Contrast, 2)):1 on the screen"
    Assert ($Clutter -le 1.3) "$What`: what lies behind its letters stands out by $([math]::Round($Clutter, 2)) (1.3 at most)"
}
function Assert-IslandLetters([string]$What) {
    $now = [KaleoCi.IslandLooks]::Now()
    if ($now.Letters -gt 0) { Assert-Letters $now.Letters $now.Clutter "$script:prefix $What" }
    else { Assert $false "$script:prefix $What`: its letters could not be read, $($now.Why)" }
}

# The Island's looks that help their letters, each kind once: what the log
# counts there is the glass alone, so a picture judges them (IslandLooks.cs).
# One that no picture caught is NOT JUDGED, and that is red.
function Assert-IslandLooks([string[]]$Lines, [object[]]$Seen, [string]$Failed) {
    Assert (-not $Failed) "the Island's looks were followed to the end$(if ($Failed) { ": $Failed" })"
    $by = @{}
    foreach ($look in $Seen) { $by[$look.Line] = $look }
    $kinds = [ordered]@{}
    foreach ($line in ($Lines | ForEach-Object { $_.Trim() } | Select-Object -Unique)) {
        if ($line -notmatch 'tone=(\w+) guard=\w+ worst=([\d.]+) percent=(\d+) help=(\d+)') { continue }
        $look = $by[$line]
        $kind = "the Island, $($Matches[1]), $($Matches[3]) % glass, help $($Matches[4]) (the glass alone $([math]::Round([double]$Matches[2], 2)):1), over $(if ($look) { "$($look.Behind), at $($look.Scale)%" } else { 'what is not known' })"
        if (-not $kinds.Contains($kind)) { $kinds[$kind] = [Collections.Generic.List[object]]::new() }
        $kinds[$kind].Add($look)
    }
    Write-Host "The Island's looks with help for their letters: $($kinds.Count) kinds"
    $number = 0
    foreach ($kind in $kinds.Keys) {
        $number++
        $looks = $kinds[$kind]
        $read = @($looks | Where-Object { $_ -and $_.Letters -gt 0 } | Sort-Object Letters)
        $what = "$number. $kind, seen $($looks.Count) x, read $($read.Count) x"
        if ($read.Count) {
            Assert-Letters $read[0].Letters ($read | Measure-Object Clutter -Maximum).Maximum $what
        } else {
            $why = @($looks | ForEach-Object { if ($_) { $_.Why } else { 'the log had it, the watch did not' } } | Group-Object | Sort-Object Count -Descending | ForEach-Object { "$($_.Count) x $($_.Name)" }) -join '; '
            Write-NotJudged "KD-443, lane 4, the next Design run: $what ($why)"
            Assert $false "$what`: NOT JUDGED is red"
        }
        $shown = @($read) + @($looks | Where-Object { $_ -and $_.Picture }) | Select-Object -First 1
        if ($shown) { Save-Look $shown ('island-look-{0:d2}' -f $number) }
    }
}
# A look's picture as a shot of this run.
function Save-Look($Look, [string]$Name) {
    $bitmap = New-Object Drawing.Bitmap $Look.Width, $Look.Height, ([Drawing.Imaging.PixelFormat]::Format32bppRgb)
    $data = $bitmap.LockBits((New-Object Drawing.Rectangle 0, 0, $Look.Width, $Look.Height), [Drawing.Imaging.ImageLockMode]::WriteOnly, $bitmap.PixelFormat)
    [Runtime.InteropServices.Marshal]::Copy($Look.Picture, 0, $data.Scan0, $Look.Picture.Length)
    $bitmap.UnlockBits($data)
    $bitmap.Save((Join-Path $OutDir "$Name.png"), [Drawing.Imaging.ImageFormat]::Png)
    $bitmap.Dispose()
    Write-Host "  shot $Name ($($Look.Width) x $($Look.Height))"
}

# Stopped and gone, so the next backdrop's window is the one found.
function Stop-Backdrop($Process) {
    $Process | Stop-Process -Force -ErrorAction SilentlyContinue
    [void]$Process.WaitForExit(5000)
}

# What opens from the dock has the dock's tone, whatever is behind it, and
# takes glass/guard where that can't be read there (KD-448). For a Light dock
# and then a Dark one: Mail's menu over a white window, one white left of the
# menu's centre and black right of it, and a black one; and Mail dragged off
# the dock over black and over white. The core logs the
# least contrast its ink has over what it read; the shots are measured
# too. Windows' blur is off for these (KALEO_BLUR): on this runner it draws
# black, and over one flat colour it changes nothing. Then, with the blur
# on, Start's tooltip over a white window must still read white.
function Test-PopupTone {
    Set-DisplayScale 100
    $script:prefix = '100-popup'
    Write-Host "== What opens from the dock has the dock's tone"
    $env:KALEO_BLUR = 'off'
    $at = Get-LogLength
    $run = Start-Dock $dock
    $mail = $null
    $backdrop = $null
    try {
        Wait-Until -TimeoutMs 10000 -What 'menus and tooltips ready' -Condition { (Read-LogSince $at) -match 'tooltips ready' } | Out-Null
        $mail = Start-Process (Join-Path $work 'Mail.exe') -ArgumentList "`"$work`"" -PassThru
        $c = Get-Centre (Wait-Button '^Mail, 1 window')
        foreach ($desk in 'Light', 'Dark') {
            Set-Wallpaper (New-Wallpaper $desk.ToLower() -Plain)
            Wait-Until -TimeoutMs 8000 -What "a $desk dock" -Condition { (Get-DockTone $at) -eq $desk } | Out-Null
            Start-Sleep -Milliseconds 600
            $steps = @(
                @{ Kind = 'white'; Guard = $desk -eq 'Dark'; Shot = 'a-menu-over-white' }
                @{ Kind = 'split'; Guard = $true; Shot = 'b-menu-over-white-and-black' }
                @{ Kind = 'black'; Guard = $desk -eq 'Light'; Shot = 'c-menu-over-black' }
            )
            foreach ($step in $steps) {
                $shot = "$($desk.ToLower())-dock-$($step.Shot)"
                $backdrop = switch ($step.Kind) {
                    'white' { Start-Backdrop '#FFFFFF' }
                    'black' { Start-Backdrop '#000000' }
                    'split' { Start-Backdrop '#FFFFFF' $c.X '#000000' }
                }
                Set-Front ([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI backdrop'))
                Move-Pointer 0 0
                Start-Sleep -Milliseconds 300
                $since = Get-LogLength
                [void](Open-ContextMenu $c.X $c.Y)
                Start-Sleep -Milliseconds 300
                $look = Get-PopupLook $since 'menu'
                Assert ($null -ne $look) "$script:prefix $shot`: the menu logged its look"
                if ($look) {
                    Assert ($look.Tone -eq $desk) "$script:prefix $shot`: the menu is $($look.Tone), as the dock ($desk)"
                    Assert ($look.Guard -eq $step.Guard) "$script:prefix $shot`: glass/guard $($look.Guard) (wanted $($step.Guard))"
                    Assert ($look.Worst -ge 4.5) "$script:prefix $shot`: its ink keeps $($look.Worst):1 over what is behind it"
                    $m = Get-WindowRect (Get-MenuWindow)
                    $y = [int](($m.Top + $m.Bottom) / 2)
                    Assert-InkContrast $look.Tone @(@{ X = $m.Left + 5; Y = $y }, @{ X = $m.Right - 6; Y = $y }) $shot
                }
                Save-Popup (Get-MenuWindow) $shot
                Send-Keys ([byte[]](0x1B))
                Start-Sleep -Milliseconds 400
                Stop-Backdrop $backdrop
                $backdrop = $null
            }
        }

        # Mail dragged off the dock, then carried on over a window of the
        # other tone. The label has the dock's tone from the moment the icon
        # leaves the dock, so what counts is its ink as drawn wherever it is taken, not
        # which tone it got (KD-377). Off the dock both ways: slowly, where
        # part of the dock is still in the patch the tone is read from, and
        # straight up, clear of it. The first step stays on the dock, where
        # the drag begins and takes the pointer.
        $wide = [KaleoCi.Native]::GetSystemMetrics(0)
        $split = [int](($c.X + $wide) / 2)
        $across = [int](($split + $wide) / 2)
        foreach ($over in @(
                @{ Shot = 'd-dragged-off-over-black'; Near = '#000000'; Far = '#FFFFFF'; From = 'black'; To = 'white' }
                @{ Shot = 'e-dragged-off-over-white'; Near = '#FFFFFF'; Far = '#000000'; From = 'white'; To = 'black' }
            )) {
            $backdrop = Start-Backdrop $over.Near $split $over.Far
            Set-Front ([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI backdrop'))
            foreach ($pull in @(
                    @{ Shot = 'slowly'; Steps = @(1..15 | ForEach-Object { 20 * $_ }); Rest = 16 }
                    @{ Shot = 'straight-up'; Steps = @(10, 300); Rest = 100 }
                )) {
                Move-Pointer $c.X $c.Y
                Send-PointerTo $c.X $c.Y
                Start-Sleep -Milliseconds 100
                $since = Get-LogLength
                [KaleoCi.Native]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
                try {
                    foreach ($up in $pull.Steps) {
                        Send-PointerTo $c.X ($c.Y - $up)
                        Start-Sleep -Milliseconds $pull.Rest
                    }
                    Wait-Until -TimeoutMs 2000 -What "the dragged icon by the pointer, over $($over.From), $($pull.Shot)" -Condition { Test-FlyoutShown } | Out-Null
                    foreach ($place in @(
                            @{ X = $c.X; Name = "over $($over.From)"; Shot = '1' }
                            @{ X = $across; Name = "picked over $($over.From), carried over $($over.To)"; Shot = "2-carried-over-$($over.To)" }
                        )) {
                        Send-PointerTo $place.X ($c.Y - 300)
                        Start-Sleep -Milliseconds 400
                        $look = Get-PopupLook $since 'dragged icon'
                        $label = [Windows.Automation.AutomationElement]::FromHandle((Get-FlyoutHwnd)).FindFirst(
                            [Windows.Automation.TreeScope]::Descendants,
                            (New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::ToolTip)))
                        if ($label -and $look) {
                            $box = $label.Current.BoundingRectangle
                            $y = [int]($box.Top + $box.Height / 2)
                            Assert ([math]::Abs($box.Left + $box.Width / 2 - $place.X) -lt 60) "$script:prefix the dragged icon's label is by the pointer, $($place.Name)"
                            Assert-InkContrast $look.Tone @(@{ X = [int]$box.Left + 5; Y = $y }, @{ X = [int]$box.Right - 6; Y = $y }) "dragged icon's label, $($place.Name), $($pull.Shot)"
                        } else {
                            Assert $false "$script:prefix the dragged icon's label found, $($place.Name), $($pull.Shot)"
                        }
                        $g = Get-WindowRect (Get-FlyoutHwnd)
                        Save-Region ($g.Left - 32) ($g.Top - 24) ($g.Right + 32) ($g.Bottom + 24) "$script:prefix-$($over.Shot)-$($pull.Shot)-$($place.Shot)"
                    }
                    Send-PointerTo 0 0
                    Start-Sleep -Milliseconds 50
                } finally {
                    [KaleoCi.Native]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
                }
                # Let go off the dock: the icon springs back to its place.
                Wait-Until -TimeoutMs 2000 -What 'the dragged icon gone' -Condition { -not (Test-FlyoutShown) } | Out-Null
                Start-Sleep -Milliseconds 400
            }
            Stop-Backdrop $backdrop
            $backdrop = $null
        }

        # Windows' blur on again: the tooltip waits for its layout in a
        # window whose blur covers its whole rectangle, so it must read what
        # is behind with its window off the screen. Over a white window it
        # has the dock's tone, with guard only on a Dark dock. Start's (an app's would give way to its previews). Only
        # where this machine draws the blur: elsewhere the dock never uses
        # it, and KD-071's case runs instead.
        Stop-Dock $dock $run.Process
        Remove-Item Env:\KALEO_BLUR -ErrorAction SilentlyContinue
        if ($script:blurCheck -notlike 'blur*') {
            $run = $null
            Test-NoBlurSolid $mail
            return
        }
        $at = Get-LogLength
        $run = Start-Dock $dock
        Wait-Until -TimeoutMs 10000 -What 'menus and tooltips ready' -Condition { (Read-LogSince $at) -match 'tooltips ready' } | Out-Null
        $c = Get-Centre (Wait-Button '^Start$')
        $backdrop = Start-Backdrop '#FFFFFF'
        Set-Front ([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI backdrop'))
        Move-Pointer 0 0
        Start-Sleep -Milliseconds 300
        $since = Get-LogLength
        Move-Pointer $c.X $c.Y
        Wait-Until -TimeoutMs 4000 -What 'the tooltip' -Condition { Test-FlyoutShown } | Out-Null
        $look = Get-PopupLook $since 'tooltip'
        $desk = Get-DockTone $at
        Assert ($null -ne $look -and $null -ne $desk -and $look.Tone -eq $desk -and $look.Guard -eq ($desk -eq 'Dark') -and $look.Worst -ge 4.5) "$script:prefix the tooltip over a white window, with Windows' blur on, is $($look.Tone) as the dock ($desk), guard $($look.Guard), its ink at $($look.Worst):1"
        Move-Pointer 0 0
        Start-Sleep -Milliseconds 400
    } catch {
        Assert $false "$script:prefix`: $($_.Exception.Message)"
        # Everything the dock logged in this run, and what is on screen.
        (Read-LogSince $at) -split "`n" | Where-Object { $_.Trim() } | ForEach-Object { Write-Host "  log | $($_.Trim())" }
        $previews = Get-PreviewHwnd
        Write-Host "  previews visible: $($previews -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($previews)); menu shown: $(Test-MenuShown); flyout shown: $(Test-FlyoutShown); in front: $(Get-FrontDescription)"
    } finally {
        if ($backdrop) { Stop-Backdrop $backdrop }
        if ($mail) { $mail | Stop-Process -Force -ErrorAction SilentlyContinue }
        Restore-Blur
        Move-Pointer 0 0
        if ($run) { Stop-Dock $dock $run.Process }
    }
}

# KD-071: where this machine draws Windows' blur black (blur-check.ps1; no
# GPU, as on these runners), the dock finds out at start that no adapter
# draws it and every surface is solid, as with transparency effects off.
# Before, a Light menu here was dark text on #1A1919. With transparency
# effects on and nothing set (no KALEO_BLUR), over the light wallpaper: the
# start says why, the dock and its app menu are solid in the dock's tone,
# and a tooltip over a white window takes that tone with no guard.
function Test-NoBlurSolid($Mail) {
    $script:prefix = '100-no-blur'
    Write-Host '== No blur drawn here: surfaces solid at start (KD-071)'
    Set-Tone 'light'
    Set-Transparency $true
    $at = Get-LogLength
    $run = Start-Dock $dock
    $backdrop = $null
    try {
        Wait-Until -TimeoutMs 10000 -What 'menus and tooltips ready' -Condition { (Read-LogSince $at) -match 'tooltips ready' } | Out-Null
        $log = Read-LogSince $at
        Assert ($log -match 'graphics: no adapter here draws the blur') "$script:prefix the start finds that no adapter here draws the blur"
        Assert ($log -match 'transparency effects: surfaces solid, as no adapter here draws the blur') "$script:prefix the dock starts solid"
        Move-Pointer 0 0
        Start-Sleep -Milliseconds 600
        $dockTone = Get-DockTone $at
        Assert ($null -ne $dockTone) "$script:prefix the dock logged its tone"
        if (-not $dockTone) { $dockTone = 'Light' }
        Assert-Solid 'dock' $dockTone 'no blur drawn here'
        Save-Dock 'a-dock'
        $c = Get-Centre (Wait-Button '^Mail, 1 window')
        [void](Open-ContextMenu $c.X $c.Y)
        Start-Sleep -Milliseconds 300
        Assert-Solid 'menu' $dockTone 'no blur drawn here, the app menu'
        Save-Popup (Get-MenuWindow) 'b-menu'
        Send-Keys ([byte[]](0x1B))
        Start-Sleep -Milliseconds 400

        $start = Get-Centre (Wait-Button '^Start$')
        $backdrop = Start-Backdrop '#FFFFFF'
        Set-Front ([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI backdrop'))
        Move-Pointer 0 0
        Start-Sleep -Milliseconds 300
        $since = Get-LogLength
        Move-Pointer $start.X $start.Y
        Wait-Until -TimeoutMs 4000 -What 'the tooltip' -Condition { Test-FlyoutShown } | Out-Null
        $look = Get-PopupLook $since 'tooltip'
        if ($look) { Write-Host "  tooltip look: $($look.Tone), guard $($look.Guard)" }
        Assert ($null -eq $look -or ($look.Tone -eq $dockTone -and -not $look.Guard)) "$script:prefix the tooltip over a white window takes the dock's tone, $dockTone, with no guard"
        Move-Pointer 0 0
        Start-Sleep -Milliseconds 400
    } catch {
        Assert $false "$script:prefix`: $($_.Exception.Message)"
        (Read-LogSince $at) -split "`n" | Where-Object { $_.Trim() } | ForEach-Object { Write-Host "  log | $($_.Trim())" }
    } finally {
        if ($backdrop) { Stop-Backdrop $backdrop }
        Move-Pointer 0 0
        Stop-Dock $dock $run.Process
    }
}

# KD-343: on some PCs Windows draws the blur black although an adapter there
# can draw one, so nothing is solid at start and a Light popup is dark text
# on near-black. This runner draws it black too: the test build, told to take
# the adapters for good ones (glass-anyway), is such a PC. Over a white
# window the dock's menu is black at first; the dock has to find that out,
# make the glass anew, find it black again and go solid, the open menu with
# it. From then on every popup and the license window must read.
function Test-BlackBlur {
    Write-Host '== The blur stays black: every popup goes solid (KD-343)'
    if ($GlassAnyway) { Write-Host "  skipped: Windows draws the blur on this kind of machine, the run on Windows 11 has this case"; return }
    Set-DisplayScale 100
    Set-Tone 'light'
    $script:prefix = '100-black-blur'
    if (-not $BenchDir) { Write-NotJudged "$script:prefix no bench build given"; return }
    if ($script:blurCheck -like 'blur*') { Write-NotJudged "$script:prefix this machine draws the blur, so none is black"; return }
    $bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
    $file = Join-Path $script:DataDir 'settings.json'
    $was = Get-Content $file -Raw
    $settings = $was | ConvertFrom-Json
    $settings | Add-Member -NotePropertyName shortcuts -NotePropertyValue ([pscustomobject]@{ altTab = $true }) -Force
    Set-Content -Path $file -Value ($settings | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM
    # What an earlier start found out about the blur (KD-351).
    $found = Join-Path $script:DataDir 'blur.json'
    $doubt = Join-Path $script:DataDir 'blur-doubt'
    Remove-Item $found, $doubt -ErrorAction SilentlyContinue
    Remove-Item Env:\KALEO_BLUR -ErrorAction SilentlyContinue
    $env:KALEO_TRAY_SAMPLE = New-TraySample 82 $false $false @{ state = 'connected'; name = 'Home'; bars = 4 } 64 $false $false 'en-GB' $false
    $env:KALEO_CONTROL_SAMPLE = New-ControlSample 'on' 'on' 90 $false $false
    $at = Get-LogLength
    $run = Start-Dock $bench 'renderer-limit,glass-anyway'
    Remove-Item Env:\KALEO_TRAY_SAMPLE, Env:\KALEO_CONTROL_SAMPLE -ErrorAction SilentlyContinue
    $mail = $null
    $backdrop = $null
    try {
        Wait-Until -TimeoutMs 10000 -What 'panels ready' -Condition { (Read-LogSince $at) -match 'panels ready' } | Out-Null
        Assert ((Read-LogSince $at) -match 'transparency effects: on, surfaces glass') "$script:prefix the dock starts as glass"
        $mail = Start-Process (Join-Path $work 'Mail.exe') -ArgumentList "`"$work`"" -PassThru
        [void](Wait-Button '^Mail, 1 window')
        $empty = Get-DockEmptyPoint
        $backdrop = Start-Backdrop '#FFFFFF'
        Set-Front ([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI backdrop'))
        Move-Pointer 0 0
        Start-Sleep -Milliseconds 300

        $since = Get-LogLength
        [void](Open-ContextMenu $empty.X $empty.Y)
        $first = Get-ScreenColour ((Get-WindowRect (Get-MenuWindow)).Left + 5) ([int](((Get-WindowRect (Get-MenuWindow)).Top + (Get-WindowRect (Get-MenuWindow)).Bottom) / 2))
        Assert ([math]::Max($first.R, [math]::Max($first.G, $first.B)) -lt 60) "$script:prefix the menu over a white window is black at first ($(Format-Colour $first)), as on such a PC"
        Wait-Until -TimeoutMs 6000 -What 'the dock finds the blur black' -Condition { (Read-LogSince $since) -match 'popups: blur is black, so its glass is made anew' } | Out-Null
        Assert $true "$script:prefix the blur is found black, the glass is made anew"
        Wait-Until -TimeoutMs 6000 -What 'the dock finds the new glass black' -Condition { (Read-LogSince $since) -match 'popups: blur stays black so popups are solid' } | Out-Null
        Assert $true "$script:prefix the new glass is black too, the popups go solid"
        Start-Sleep -Milliseconds 400
        Assert (Test-MenuShown) "$script:prefix the menu is still open"
        Assert-CardReads (Get-WindowRect (Get-MenuWindow)) 'light' 'the menu that was open'
        Save-Popup (Get-MenuWindow) 'a-open-menu'
        Send-Keys ([byte[]](0x1B))
        Start-Sleep -Milliseconds 400

        $c = Get-Centre (Wait-Button '^Mail, 1 window')
        [void](Open-ContextMenu $c.X $c.Y)
        Start-Sleep -Milliseconds 300
        Assert-CardReads (Get-WindowRect (Get-MenuWindow)) 'light' 'an app menu'
        Save-Popup (Get-MenuWindow) 'b-app-menu'
        Send-Keys ([byte[]](0x1B))
        Move-Pointer 0 0
        Start-Sleep -Milliseconds 400

        $c = Get-Centre (Wait-Button '^Mail, 1 window')
        Move-Pointer $c.X $c.Y
        Wait-Until -TimeoutMs 4000 -What 'the previews' -Condition { $p = Get-PreviewHwnd; $p -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($p) } | Out-Null
        Start-Sleep -Milliseconds 500
        Assert-CardReads (Get-WindowRect (Get-PreviewHwnd)) 'light' 'the previews'
        Save-Popup (Get-PreviewHwnd) 'c-previews'
        Move-Pointer 0 0
        Start-Sleep -Milliseconds 700

        $c = Get-Centre (Wait-Button '^Start$')
        Move-Pointer $c.X $c.Y
        Wait-Until -TimeoutMs 4000 -What 'the tooltip' -Condition { Test-FlyoutShown } | Out-Null
        Start-Sleep -Milliseconds 300
        Assert-CardReads (Get-WindowRect (Get-FlyoutHwnd)) 'light' 'a tooltip'
        Save-Popup (Get-FlyoutHwnd) 'd-tooltip'
        Move-Pointer 0 0
        Start-Sleep -Milliseconds 400

        foreach ($panel in @(@{ Tile = '^Wi-Fi, '; Shot = 'e-control-center' }, @{ Tile = '^\d{1,2}:\d{2}, '; Shot = 'f-clock' })) {
            $c = Get-Centre (Wait-Button $panel.Tile 5000)
            Send-Click $c.X $c.Y
            Wait-Until -TimeoutMs 5000 -What $panel.Shot -Condition { Test-PanelShown } | Out-Null
            Move-Pointer 0 0
            Start-Sleep -Milliseconds 500
            Assert-CardReads (Get-WindowRect (Get-PanelHwnd)) 'light' $panel.Shot
            Save-Popup (Get-PanelHwnd) $panel.Shot
            Send-Keys ([byte[]](0x1B))
            Start-Sleep -Milliseconds 500
        }

        try {
            Open-Switcher 'the black blur'
            Start-Sleep -Milliseconds 600
            Assert-CardReads (Get-WindowRect (Get-SwitcherHwnd)) 'light' "Kaleo's Alt+Tab"
            Save-Popup (Get-SwitcherHwnd) 'g-switcher'
        } finally { Close-Switcher }

        # Settings and the license window have the same blur behind them: over
        # black their glass was grey (KD-371), so they are solid too.
        Open-FromDock 'Settings' 'Kaleo Dock settings'
        $settings = Get-WindowRect ([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock settings'))
        Assert-CardReads $settings 'light' 'Settings'
        Assert-WindowSolid $settings 'Light' 'Settings'
        Save-Region ($settings.Left - 8) ($settings.Top - 8) ($settings.Right + 8) ($settings.Bottom + 8) "$script:prefix-i-settings"
        Send-Keys ([byte[]](0x1B))
        Start-Sleep -Milliseconds 400

        [void](Open-ContextMenu $empty.X $empty.Y)
        Invoke-MenuItem 'Enter license key'
        Wait-Until -TimeoutMs 10000 -What 'the license window' -Condition {
            $w = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock license')
            $w -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($w)
        } | Out-Null
        Move-Pointer 0 0
        Start-Sleep -Milliseconds 700
        $script:licenseScale = 1
        $script:licenseTone = 'light'
        Save-LicenseCard 'h-license'
        Assert-WindowSolid (Get-WindowRect (Get-LicenseHwnd)) 'Light' 'the license window'
        Send-Keys ([byte[]](0x1B))

        # KD-351: written down, so the next start is solid from its very
        # first popup, here the previews, which are never judged themselves.
        Assert (Test-Path $found) "$script:prefix the finding is written down"
        Write-Host "  blur.json: $((Get-Content $found -Raw) -replace '\s+', ' ')"
        $script:prefix = '100-black-blur-again'
        Stop-Dock $bench $run.Process
        $at = Get-LogLength
        $run = Start-Dock $bench 'renderer-limit,glass-anyway'
        Assert ((Read-LogSince $at) -match 'popups: blur stayed black at an earlier start so popups are solid') "$script:prefix the next start knows it"
        $c = Get-Centre (Wait-Button '^Mail, 1 window')
        Set-Front ([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI backdrop'))
        # This case is about the glass of the first popup, not about how soon
        # one can open, so it lets the popups' window come first (KD-376).
        Wait-Until -TimeoutMs 15000 -What 'panels ready' -Condition { (Read-LogSince $at) -match 'panels ready' } | Out-Null
        Move-Pointer $c.X $c.Y
        Wait-Until -TimeoutMs 6000 -What 'the previews, first popup of this start' -Condition { $p = Get-PreviewHwnd; $p -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($p) } | Out-Null
        Start-Sleep -Milliseconds 500
        Assert-CardReads (Get-WindowRect (Get-PreviewHwnd)) 'light' 'the first popup, the previews'
        Save-Popup (Get-PreviewHwnd) 'a-first-previews'
        Assert ((Read-LogSince $at) -notmatch 'its glass is made anew') "$script:prefix nothing is judged again"
        Move-Pointer 0 0
        Start-Sleep -Milliseconds 700

        # Found with another version of the app: judged anew, and found again.
        $script:prefix = '100-black-blur-new-version'
        Stop-Dock $bench $run.Process
        $then = Get-Content $found -Raw | ConvertFrom-Json
        $then.app = '0.0.1 (another)'
        Set-Content -Path $found -Value ($then | ConvertTo-Json) -Encoding utf8NoBOM
        $at = Get-LogLength
        $run = Start-Dock $bench 'renderer-limit,glass-anyway'
        Assert ((Read-LogSince $at) -match 'so it is judged anew') "$script:prefix the old finding is dropped"
        Assert (-not (Test-Path $found)) "$script:prefix and its file is gone"
        $empty = Get-DockEmptyPoint
        Set-Front ([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI backdrop'))
        Wait-Until -TimeoutMs 15000 -What 'panels ready' -Condition { (Read-LogSince $at) -match 'panels ready' } | Out-Null
        Move-Pointer 0 0
        Start-Sleep -Milliseconds 300
        [void](Open-ContextMenu $empty.X $empty.Y)
        Wait-Until -TimeoutMs 10000 -What 'the dock judging the blur anew' -Condition { (Read-LogSince $at) -match 'popups: blur stays black so popups are solid' } | Out-Null
        Wait-Until -TimeoutMs 5000 -What 'the new finding written down' -Condition { Test-Path $found } | Out-Null
        Assert ((Get-Content $found -Raw) -notmatch '0\.0\.1 \(another\)') "$script:prefix judged anew and written down with this version"
        Send-Keys ([byte[]](0x1B))

        # KD-690: the blur was seen to be real here with this Windows and
        # driver, and is black now, as on a laptop after a night. Solid for
        # now, not written down, and judged once more when the PC wakes.
        $script:prefix = '100-black-blur-was-real'
        Stop-Dock $bench $run.Process
        $real = Join-Path $script:DataDir 'blur-real.json'
        Move-Item $found $real -Force
        Remove-Item $doubt -ErrorAction SilentlyContinue
        $at = Get-LogLength
        $run = Start-Dock $bench 'renderer-limit,glass-anyway'
        $empty = Get-DockEmptyPoint
        Set-Front ([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI backdrop'))
        Wait-Until -TimeoutMs 15000 -What 'panels ready' -Condition { (Read-LogSince $at) -match 'panels ready' } | Out-Null
        foreach ($round in 'found black', 'black still after the PC woke') {
            $since = Get-LogLength
            Move-Pointer 0 0
            Start-Sleep -Milliseconds 300
            [void](Open-ContextMenu $empty.X $empty.Y)
            Wait-Until -TimeoutMs 10000 -What "$round, solid for now" -Condition { (Read-LogSince $since) -match 'popups: the blur was real here before, so they are solid for now' } | Out-Null
            Assert ((Read-LogSince $since) -match 'its glass is made anew') "$script:prefix $round`: judged by a menu with its glass"
            Start-Sleep -Milliseconds 400
            Assert-CardReads (Get-WindowRect (Get-MenuWindow)) 'light' "the open menu, $round"
            Assert (-not (Test-Path $found)) "$script:prefix $round`: not written down for good"
            Send-Keys ([byte[]](0x1B))
            Start-Sleep -Milliseconds 400
            if ($round -ne 'found black') { break }
            # Every window hears that the PC woke (WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC).
            $since = Get-LogLength
            $answer = [UIntPtr]::Zero
            [void][KaleoCi.Design]::SendMessageTimeoutW([IntPtr]0xFFFF, 0x0218, [UIntPtr]0x12, [NullString]::Value, 2, 5000, [ref]$answer)
            Wait-Until -TimeoutMs 45000 -What 'the blur looked at again after the wake' -Condition { (Read-LogSince $since) -match 'popups: the blur was real here before, so it is looked at again' } | Out-Null
            Assert $true "$script:prefix the glass is back to be judged after the PC woke"
        }
    } catch {
        Assert $false "$script:prefix`: $($_.Exception.Message)"
        (Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'popup|blur|backdrop|graphics|WARN' } | Select-Object -Last 25 | ForEach-Object { Write-Host "  log | $($_.Trim())" }
    } finally {
        if ($backdrop) { Stop-Backdrop $backdrop }
        if ($mail) { $mail | Stop-Process -Force -ErrorAction SilentlyContinue }
        Move-Pointer 0 0
        Stop-Dock $bench $run.Process
        Remove-Item $found, $doubt, (Join-Path $script:DataDir 'blur-real.json') -ErrorAction SilentlyContinue
        Set-Content -Path $file -Value $was -Encoding utf8NoBOM -NoNewline
        Restore-Blur
    }
}

# KD-371: Settings and the license window look at their own blur, and what
# they find holds for all. Settings opened first in a start, before any menu
# was looked at; then the license window alone, with the trial over and no
# dock, where nothing else could find it.
function Test-BlackBlurWindows {
    Write-Host '== The blur stays black: found by Settings, and by the license window alone (KD-371)'
    if ($GlassAnyway) { Write-Host "  skipped: Windows draws the blur on this kind of machine, the run on Windows 11 has this case"; return }
    Set-DisplayScale 100
    Set-Tone 'light'
    $script:prefix = '100-black-blur-by-settings'
    if (-not $BenchDir) { Write-NotJudged "$script:prefix no bench build given"; return }
    if ($script:blurCheck -like 'blur*') { Write-NotJudged "$script:prefix this machine draws the blur, so none is black"; return }
    $bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
    $found = Join-Path $script:DataDir 'blur.json'
    $doubt = Join-Path $script:DataDir 'blur-doubt'
    $licenseFile = Join-Path $script:DataDir 'license.json'
    $black = 'popups: blur stays black so popups are solid'
    Remove-Item $found, $doubt, $licenseFile -ErrorAction SilentlyContinue
    Remove-Item Env:\KALEO_BLUR -ErrorAction SilentlyContinue
    $backdrop = $null
    $exe = $bench
    $process = $null
    $at = Get-LogLength
    try {
        $process = (Start-Dock $bench 'renderer-limit,glass-anyway').Process
        Wait-Until -TimeoutMs 10000 -What 'panels ready' -Condition { (Read-LogSince $at) -match 'panels ready' } | Out-Null
        $backdrop = Start-Backdrop '#FFFFFF'
        Set-Front ([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI backdrop'))
        Start-Sleep -Milliseconds 300
        Open-FromDock 'Settings' 'Kaleo Dock settings'
        Wait-Until -TimeoutMs 8000 -What 'the black blur being found' -Condition { (Read-LogSince $at) -match $black } | Out-Null
        $line = (Read-LogSince $at) -split "`n" | Where-Object { $_ -match $black } | Select-Object -First 1
        # The menu it was opened from is looked at too, if it stood long enough.
        if ($line -match 'what="?settings') { Assert $true "$script:prefix Settings finds its own blur black, twice" }
        else { Write-NotJudged "$script:prefix something else found it before Settings could ($("$line".Trim()))" }
        Start-Sleep -Milliseconds 500
        $settings = Get-WindowRect ([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock settings'))
        Assert-WindowSolid $settings 'Light' 'Settings, open all the while,'
        Save-Region ($settings.Left - 8) ($settings.Top - 8) ($settings.Right + 8) ($settings.Bottom + 8) "$script:prefix-a-settings"
        Wait-Until -TimeoutMs 5000 -What 'the finding written down' -Condition { Test-Path $found } | Out-Null
        Send-Keys ([byte[]](0x1B))
        Start-Sleep -Milliseconds 400
        $empty = Get-DockEmptyPoint
        [void](Open-ContextMenu $empty.X $empty.Y)
        Start-Sleep -Milliseconds 300
        Assert-CardReads (Get-WindowRect (Get-MenuWindow)) 'light' 'the first menu after it'
        Assert-WindowSolid (Get-WindowRect (Get-MenuWindow)) 'Light' 'the first menu after it' -Popup
        Save-Popup (Get-MenuWindow) 'b-menu'
        Send-Keys ([byte[]](0x1B))
        Stop-Dock $exe $process
        $process = $null

        $script:prefix = '100-black-blur-by-license'
        Remove-Item $found -ErrorAction SilentlyContinue
        $started = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() - 8 * 86400000
        Set-Content -Path $licenseFile -Value "{`"trialStartedMs`": $started}"
        Set-Front ([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI backdrop'))
        $at = Get-LogLength
        $exe = $dock
        $process = Start-Process -FilePath $dock -PassThru
        Wait-Until -TimeoutMs 30000 -What 'the license window, trial over' -Condition {
            $w = Get-LicenseHwnd
            $w -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($w)
        } | Out-Null
        Wait-Until -TimeoutMs 8000 -What 'the black blur being found' -Condition { (Read-LogSince $at) -match $black } | Out-Null
        Assert ((Read-LogSince $at) -match "$black.*what=`"?license") "$script:prefix the license window finds its own blur black, twice"
        Start-Sleep -Milliseconds 500
        Assert-WindowSolid (Get-WindowRect (Get-LicenseHwnd)) 'Light' 'the license window, open all the while,'
        $script:licenseScale = 1
        $script:licenseTone = 'light'
        Save-LicenseCard 'a-trial-over'
        Wait-Until -TimeoutMs 5000 -What 'the finding written down' -Condition { Test-Path $found } | Out-Null
        Stop-Dock $exe $process
        $process = $null

        # The next start of that window knows it.
        $script:prefix = '100-black-blur-by-license-again'
        $at = Get-LogLength
        $process = Start-Process -FilePath $dock -PassThru
        Wait-Until -TimeoutMs 30000 -What 'the license window once more' -Condition {
            $w = Get-LicenseHwnd
            $w -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($w)
        } | Out-Null
        Start-Sleep -Milliseconds 500
        Assert ((Read-LogSince $at) -match 'popups: blur stayed black at an earlier start') "$script:prefix the next start knows it"
        Assert-WindowSolid (Get-WindowRect (Get-LicenseHwnd)) 'Light' 'the license window'
        Assert ((Read-LogSince $at) -notmatch 'its glass is made anew') "$script:prefix nothing is judged again"
    } catch {
        Assert $false "$script:prefix`: $($_.Exception.Message)"
        (Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'popup|blur|settings window|license|WARN' } | Select-Object -Last 25 | ForEach-Object { Write-Host "  log | $($_.Trim())" }
    } finally {
        if ($backdrop) { Stop-Backdrop $backdrop }
        Move-Pointer 0 0
        if ($process) { Stop-Dock $exe $process }
        Remove-Item $found, $doubt, $licenseFile -ErrorAction SilentlyContinue
        Restore-Blur
    }
}

# KD-398: Kaleo's Alt+Tab as the first popup of a start on such a PC. Its
# glass over black was dark titles on near-black, and only a menu, a panel or
# a tooltip ever looked. Over a white window, in Light (as Auto picks it) and
# in Dark: it has to turn solid while it is open, soon after it shows, and be
# solid from its first frame in the next start, before anything else was
# opened. Where a machine draws the blur, it has to stay glass.
function Test-BlackBlurSwitcher {
    Write-Host "== The blur is black: Kaleo's Alt+Tab as the first popup (KD-398)"
    Set-DisplayScale 100
    $script:prefix = '100-black-blur-switcher'
    if (-not $BenchDir) { Write-NotJudged "$script:prefix no bench build given"; return }
    $real = $script:blurCheck -like 'blur*'
    if ($real) { Write-NotJudged "$script:prefix this machine draws the blur, so none is black; only that Alt+Tab stays glass is looked at" }
    $bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
    $file = Join-Path $script:DataDir 'settings.json'
    $was = Get-Content $file -Raw
    $found = Join-Path $script:DataDir 'blur.json'
    $doubt = Join-Path $script:DataDir 'blur-doubt'
    $solidNow = 'popups: blur is black behind Alt\+Tab so it turns solid'
    $backdrop = $null
    $run = $null
    Remove-Item Env:\KALEO_BLUR -ErrorAction SilentlyContinue
    try {
        $settings = $was | ConvertFrom-Json
        $settings | Add-Member -NotePropertyName shortcuts -NotePropertyValue ([pscustomobject]@{ altTab = $true }) -Force
        Set-Content -Path $file -Value ($settings | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM
        foreach ($tone in 'light', 'dark') {
            $script:prefix = "100-$tone-black-blur-switcher"
            Remove-Item $found, $doubt -ErrorAction SilentlyContinue
            Set-Tone $tone
            Set-KaleoTone $(if ($tone -eq 'dark') { 'dark' } else { 'auto' })
            $at = Get-LogLength
            $run = Start-Dock $bench 'renderer-limit,glass-anyway'
            Wait-Until -TimeoutMs 15000 -What 'panels ready' -Condition { (Read-LogSince $at) -match 'panels ready' } | Out-Null
            $backdrop = Start-Backdrop '#FFFFFF'
            Set-Front ([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI backdrop'))
            Move-Pointer 0 0
            Start-Sleep -Milliseconds 300
            try {
                Open-Switcher 'the first popup'
                $clock = [Diagnostics.Stopwatch]::StartNew()
                if ($real) {
                    Start-Sleep -Milliseconds 1500
                    Assert ((Read-LogSince $at) -notmatch $solidNow) "$script:prefix a real blur is not taken for a black one"
                    Assert (-not (Test-Path $doubt)) "$script:prefix and nothing is written down"
                } else {
                    Wait-Until -TimeoutMs 3000 -What 'Alt+Tab finding its blur black' -Condition { (Read-LogSince $at) -match $solidNow } | Out-Null
                    Write-Host "  found $($clock.ElapsedMilliseconds) ms after it showed"
                    Assert ((Read-LogSince $at) -notmatch 'its glass is made anew') "$script:prefix it was found by Alt+Tab alone"
                    Start-Sleep -Milliseconds 400
                    Assert-CardReads (Get-WindowRect (Get-SwitcherHwnd)) $tone "Kaleo's Alt+Tab, still open"
                }
                Save-Popup (Get-SwitcherHwnd) 'a-first'
            } finally { Close-Switcher }
            Stop-Dock $bench $run.Process
            $run = $null
            if (-not $real) {
                # The next start, and nothing opened before it either.
                Assert (Test-Path $doubt) "$script:prefix the doubt is written down"
                Assert (-not (Test-Path $found)) "$script:prefix but not that the blur stays black: no new glass was tried"
                $at = Get-LogLength
                $run = Start-Dock $bench 'renderer-limit,glass-anyway'
                Wait-Until -TimeoutMs 15000 -What 'panels ready' -Condition { (Read-LogSince $at) -match 'panels ready' } | Out-Null
                Set-Front ([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI backdrop'))
                try {
                    Open-Switcher 'the first popup of the next start'
                    Assert-CardReads (Get-WindowRect (Get-SwitcherHwnd)) $tone "Kaleo's Alt+Tab, as it shows,"
                    Start-Sleep -Milliseconds 400
                    Assert ((Read-LogSince $at) -notmatch $solidNow) "$script:prefix it was solid from the start"
                    Save-Popup (Get-SwitcherHwnd) 'b-next-start'
                } finally { Close-Switcher }

                # A menu still looks: here a new glass doesn't help.
                $empty = Get-DockEmptyPoint
                [void](Open-ContextMenu $empty.X $empty.Y)
                Wait-Until -TimeoutMs 10000 -What 'a menu judging the blur' -Condition { (Read-LogSince $at) -match 'popups: blur stays black so popups are solid' } | Out-Null
                Assert $true "$script:prefix a menu is still glass and finds out whether a new glass helps"
                Send-Keys ([byte[]](0x1B))
                Move-Pointer 0 0
                Stop-Dock $bench $run.Process
                $run = $null
            }
            Stop-Backdrop $backdrop
            $backdrop = $null
        }
    } catch {
        Assert $false "$script:prefix`: $($_.Exception.Message)"
        (Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'popup|blur|Alt\+Tab|WARN' } | Select-Object -Last 25 | ForEach-Object { Write-Host "  log | $($_.Trim())" }
    } finally {
        if ($backdrop) { Stop-Backdrop $backdrop }
        Move-Pointer 0 0
        if ($run) { Stop-Dock $bench $run.Process }
        Remove-Item $found, $doubt -ErrorAction SilentlyContinue
        Set-Content -Path $file -Value $was -Encoding utf8NoBOM -NoNewline
        Restore-Blur
    }
}

# The Island takes its tone from what is behind it, not from the dock. The
# dock reads the wallpaper behind it; the Island sits at the top of the
# screen over other programs' windows. The owner's case: Windows in Light
# mode, a dark wallpaper (so the dock is Dark), and the Island over a
# light window came out light grey with white text. Here, in Windows
# Light with a dark wallpaper and in Windows Dark with a light one, the
# Island shows Do Not Disturb over a white window and then over a black
# one. Each time the core's log says which tone it picked and the least
# contrast its ink keeps, and the shot is measured too: the glass, and the
# letters on it. Windows' blur is off for these (KALEO_BLUR), as for the
# popups.
#
# Twice: over a window without a taskbar button (backdrop.ps1), as an Open
# or a Save dialog is, and over an ordinary one with a button
# (ColourWindow.ps1). The app looks for what lies behind it among windows
# with a button, so the two are not the same to it (KD-496).
function Test-IslandTone {
    if (-not $BenchDir) { Write-Host '== Island tone: no bench build given, skipped'; return }
    $bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
    Set-DisplayScale 100
    Write-Host '== The Island picks its tone from what is behind it'
    $themeKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
    $appsWere = (Get-ItemProperty -Path $themeKey -Name AppsUseLightTheme -ErrorAction SilentlyContinue).AppsUseLightTheme
    $wallWas = (Get-ItemProperty -Path 'HKCU:\Control Panel\Desktop' -Name WallPaper -ErrorAction SilentlyContinue).WallPaper
    $env:KALEO_BLUR = 'off'
    $cue = {
        param([string]$Name)
        $handle = $null
        Wait-Until -TimeoutMs 5000 -What "the bench cue $Name" -Condition {
            try { $script:islandCue = [Threading.EventWaitHandle]::OpenExisting("Local\$Name"); $true } catch { $false }
        } | Out-Null
        try { [void]$script:islandCue.Set() } finally { $script:islandCue.Dispose() }
    }
    $kinds = @(
        @{ Title = 'Kaleo CI backdrop'; Words = 'a {0} window'; Shot = '' }
        @{ Title = 'Kaleo CI window'; Words = 'an ordinary {0} window'; Shot = '-ordinary' }
    )
    # The ordinary one keeps its title bar above the screen's edge, so one
    # colour lies under the whole Island, and ends above the dock.
    $open = {
        param([string]$Colour, $Under)
        if ($Under.Title -eq 'Kaleo CI backdrop') {
            $process = Start-Backdrop $Colour
        } else {
            $area = Get-MonitorRect (Get-DockHwnd)
            $box = "$($area.Left),$($area.Top - 60),$($area.Right - $area.Left),$([int](($area.Bottom - $area.Top) * 0.7) + 60)"
            $process = Start-Process pwsh -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-File', (Join-Path $PSScriptRoot 'ColourWindow.ps1'), '-Color', $Colour, '-Box', $box
            Wait-Until -TimeoutMs 20000 -What "the ordinary window $Colour" -Condition {
                $there = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI window')
                $there -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($there)
            } | Out-Null
        }
        Set-Front ([KaleoCi.Native]::FindWindowW([NullString]::Value, $Under.Title))
        $process
    }
    # The Island says which app was opened, for 2.5 s: over before a case
    # asks for Do Not Disturb. A window without a button is no app to it.
    $quiet = {
        param($Under)
        if ($Under.Title -eq 'Kaleo CI backdrop') { return }
        Start-Sleep -Milliseconds 4500
        Wait-Until -TimeoutMs 10000 -What 'the Island done with the opened app' -Condition {
            $there = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock Island')
            $there -eq [IntPtr]::Zero -or -not [KaleoCi.Native]::IsWindowVisible($there)
        } | Out-Null
    }
    $modes = @(
        @{ Windows = 'light'; Wallpaper = 'dark'; Letter = 'a' }
        @{ Windows = 'dark'; Wallpaper = 'light'; Letter = 'b' }
    )
    foreach ($mode in $modes) {
        $script:prefix = "100-island-$($mode.Letter)-windows-$($mode.Windows)"
        Set-AppTheme $mode.Windows
        Set-Wallpaper (New-Wallpaper $mode.Wallpaper)
        Start-Sleep -Seconds 2
        $at = Get-LogLength
        $run = Start-Dock $bench 'renderer-limit,quiet-auto,quiet-here'
        $backdrop = $null
        try {
            # Kaleo's own quiet, without Windows' (`quiet-here`): this is
            # about the Island's tone, and the runner's service can leave a
            # switch unanswered for minutes.
            Wait-Until -TimeoutMs 120000 -What "Kaleo's own quiet ready" -Condition { (Read-LogSince $at) -match 'quiet: ready' } | Out-Null
            foreach ($under in $kinds) {
                foreach ($step in @(@{ Colour = '#FFFFFF'; Kind = 'white'; Tone = 'Light' }, @{ Colour = '#000000'; Kind = 'black'; Tone = 'Dark' })) {
                    $backdrop = & $open $step.Colour $under
                    & $quiet $under
                    Move-Pointer 5 ([int]([KaleoCi.Native]::GetSystemMetrics(1) / 2))
                    Start-Sleep -Milliseconds 800
                    # Shown with the window already there: read before it shows.
                    $since = Get-LogLength
                    & $cue 'KaleoBench.QuietAuto.On'
                    $islandHwnd = [IntPtr]::Zero
                    Wait-Until -TimeoutMs 30000 -What 'the Island showing Do Not Disturb' -Condition {
                        $script:islandHwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock Island')
                        $script:islandHwnd -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($script:islandHwnd)
                    } | Out-Null
                    Wait-Until -TimeoutMs 10000 -What 'the Island at rest' -Condition { (Read-LogSince $since) -match 'island: surface spans=' } | Out-Null
                    Start-Sleep -Milliseconds 900
                    $what = "over $($under.Words -f $step.Kind)"
                    $look = Get-PopupLook $since 'island'
                    Assert ($null -ne $look) "$script:prefix $what`: the Island logged its look"
                    $line = @((Read-LogSince $since) -split "`n" | Where-Object { $_ -match 'island: surface spans=' })[-1]
                    if ($look -and "$line" -match 'spans=\[\((-?\d+), (-?\d+)\)\] top=(-?\d+) bottom=(-?\d+)') {
                        $left = [int]$Matches[1]; $right = [int]$Matches[2]; $top = [int]$Matches[3]; $bottom = [int]$Matches[4]
                        Assert ($look.Tone -eq $step.Tone) "$script:prefix $what`: the Island is $($look.Tone) (wanted $($step.Tone)), Windows in $($mode.Windows) mode and the dock over a $($mode.Wallpaper) wallpaper"
                        Assert (-not $look.Guard) "$script:prefix $what`: Clear glass, no guard"
                        Assert ($look.Worst -ge 4.5) "$script:prefix $what`: its ink keeps $($look.Worst):1 over what is behind it"
                        # On the glass, clear of the icon and the words: just
                        # inside the left end at mid-height, and just above the
                        # bottom edge at the middle.
                        $midY = [int](($top + $bottom) / 2)
                        Assert-InkContrast $look.Tone @(@{ X = $left + 6; Y = $midY }, @{ X = [int](($left + $right) / 2); Y = $bottom - 5 }) "the Island $what"
                        Assert-IslandLetters "the Island $what"
                        Save-Region ($left - 40) ([math]::Max(0, $top - 16)) ($right + 40) ($bottom + 40) "$script:prefix-over-$($step.Kind)$($under.Shot)"
                    } else {
                        Assert $false "$script:prefix $what`: the Island's surface in the log"
                    }
                    # Away again, so the next window is there before it shows.
                    & $cue 'KaleoBench.QuietAuto.Off'
                    Wait-Until -TimeoutMs 15000 -What 'the Island hidden' -Condition { -not [KaleoCi.Native]::IsWindowVisible($script:islandHwnd) } | Out-Null
                    Stop-Backdrop $backdrop
                    $backdrop = $null
                }
                # And while it shows: the white window under it goes and a
                # black one comes, and the Island turns Dark without being
                # hidden and shown again.
                $backdrop = & $open '#FFFFFF' $under
                & $quiet $under
                Start-Sleep -Milliseconds 800
                & $cue 'KaleoBench.QuietAuto.On'
                Wait-Until -TimeoutMs 30000 -What 'the Island showing Do Not Disturb' -Condition { [KaleoCi.Native]::IsWindowVisible($script:islandHwnd) } | Out-Null
                Start-Sleep -Milliseconds 1500
                $since = Get-LogLength
                Stop-Backdrop $backdrop
                $backdrop = & $open '#000000' $under
                try {
                    Wait-Until -TimeoutMs 8000 -What 'the Island told of a new look' -Condition { (Read-LogSince $since) -match 'island: look dark=true' } | Out-Null
                } catch { Write-Host "  $($_.Exception.Message)" }
                Start-Sleep -Milliseconds 1200
                $told = @((Read-LogSince $since) -split "`n" | Where-Object { $_ -match 'island: look' })
                Assert ($told.Count -gt 0 -and "$($told[-1])" -match 'dark=true') "$script:prefix $($under.Words -f 'black') came under the Island while it showed, and it turned Dark ($(if ($told.Count) { "$($told[-1])".Trim() } else { 'no look was told' }))"
                Assert ([KaleoCi.Native]::IsWindowVisible($script:islandHwnd) -and (Read-LogSince $since) -notmatch 'island: hidden') "$script:prefix the Island stayed on screen while its tone changed ($($under.Words -f 'black'))"
                $island = Get-WindowRect $script:islandHwnd
                Save-Region $island.Left $island.Top $island.Right ($island.Top + 140) "$script:prefix-a-black-window-came-under$($under.Shot)"
                # Away again, for the next kind of window.
                & $cue 'KaleoBench.QuietAuto.Off'
                Wait-Until -TimeoutMs 15000 -What 'the Island hidden' -Condition { -not [KaleoCi.Native]::IsWindowVisible($script:islandHwnd) } | Out-Null
                Stop-Backdrop $backdrop
                $backdrop = $null
            }
        } catch {
            Assert $false "$script:prefix`: $($_.Exception.Message)"
            (Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'island|quiet|popup tone|WARN|ERROR' } | Select-Object -Last 60 | ForEach-Object { Write-Host "  log | $($_.Trim())" }
        } finally {
            try { & $cue 'KaleoBench.QuietAuto.Off' } catch { Write-Host '  Do Not Disturb was not switched back by cue; the exit puts it back.' }
            if ($backdrop) { Stop-Backdrop $backdrop }
            Move-Pointer 0 0
            Start-Sleep -Seconds 1
            Stop-Dock $bench $run.Process
        }
    }
    Restore-Blur
    # As it was found.
    if ($null -ne $appsWere) { Set-AppTheme $(if ($appsWere -eq 1) { 'light' } else { 'dark' }) }
    if ($wallWas) { Set-Wallpaper $wallWas }
}

# The toast lies over other programs' windows too (KD-070): over a light
# window with a dark wallpaper it had bare Dark glass, white words on pale
# glass. On Auto it has the desk's tone, whatever is behind it (KD-569), and
# glass/guard over a window of the other tone, with its ink at 4.5:1 on the
# glass and on its two buttons; and when the window under it changes while it
# shows, its glass follows and its tone stays.
function Test-ToastTone {
    if (-not $BenchDir) { Write-Host '== Toast tone: no bench build given, skipped'; return }
    $bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
    Set-DisplayScale 100
    Write-Host "== The toast has the desk's tone, whatever is behind it"
    $themeKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
    $appsWere = (Get-ItemProperty -Path $themeKey -Name AppsUseLightTheme -ErrorAction SilentlyContinue).AppsUseLightTheme
    $wallWas = (Get-ItemProperty -Path 'HKCU:\Control Panel\Desktop' -Name WallPaper -ErrorAction SilentlyContinue).WallPaper
    $env:KALEO_BLUR = 'off'
    $cue = {
        Wait-Until -TimeoutMs 5000 -What 'the bench cue KaleoBench.Toast' -Condition {
            try { $script:toastCue = [Threading.EventWaitHandle]::OpenExisting('Local\KaleoBench.Toast'); $true } catch { $false }
        } | Out-Null
        try { [void]$script:toastCue.Set() } finally { $script:toastCue.Dispose() }
    }
    $toastShown = {
        $script:toastHwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock toast')
        $script:toastHwnd -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($script:toastHwnd)
    }
    $modes = @(
        @{ Windows = 'light'; Wallpaper = 'dark'; Letter = 'a' }
        @{ Windows = 'dark'; Wallpaper = 'light'; Letter = 'b' }
    )
    foreach ($mode in $modes) {
        $script:prefix = "100-toast-$($mode.Letter)-windows-$($mode.Windows)"
        $desk = if ($mode.Wallpaper -eq 'dark') { 'Dark' } else { 'Light' }
        Set-AppTheme $mode.Windows
        Set-Wallpaper (New-Wallpaper $mode.Wallpaper)
        Start-Sleep -Seconds 2
        $at = Get-LogLength
        $run = Start-Dock $bench 'renderer-limit,toast-cue'
        $backdrop = $null
        $under = $null
        $script:toastHwnd = [IntPtr]::Zero
        try {
            Wait-Until -TimeoutMs 120000 -What 'the bench waiting for toast cues' -Condition { (Read-LogSince $at) -match 'bench: waiting for toast cues' } | Out-Null
            foreach ($step in @(@{ Colour = '#FFFFFF'; Kind = 'white'; Tone = 'Light' }, @{ Colour = '#000000'; Kind = 'black'; Tone = 'Dark' })) {
                $backdrop = Start-Backdrop $step.Colour
                Set-Front ([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI backdrop'))
                Move-Pointer 5 ([int]([KaleoCi.Native]::GetSystemMetrics(1) / 2))
                Start-Sleep -Milliseconds 800
                # Shown with the window already there: read before it shows.
                $since = Get-LogLength
                & $cue
                Wait-Until -TimeoutMs 30000 -What 'the toast on screen' -Condition $toastShown | Out-Null
                Wait-Until -TimeoutMs 10000 -What "the toast's box in the log" -Condition { (Read-LogSince $since) -match 'toast: box' } | Out-Null
                Start-Sleep -Milliseconds 700
                $what = "over a $($step.Kind) window"
                $look = Get-PopupLook $since 'toast'
                Assert ($null -ne $look) "$script:prefix $what`: the toast logged its look"
                $line = @((Read-LogSince $since) -split "`n" | Where-Object { $_ -match 'toast: box' })[-1]
                if ($look -and "$line" -match 'left=(-?\d+) top=(-?\d+) right=(-?\d+) bottom=(-?\d+)') {
                    $left = [int]$Matches[1]; $top = [int]$Matches[2]; $right = [int]$Matches[3]; $bottom = [int]$Matches[4]
                    Assert ($look.Tone -eq $desk) "$script:prefix $what`: the toast is $($look.Tone) (wanted $desk, the desk's), Windows in $($mode.Windows) mode and the dock over a $($mode.Wallpaper) wallpaper"
                    $other = $step.Tone -ne $desk
                    Assert ($look.Guard -eq $other) "$script:prefix $what`: $(if ($other) { 'glass/guard' } else { 'Clear glass, no guard' })"
                    Assert ($look.Worst -ge 4.5) "$script:prefix $what`: its ink keeps $($look.Worst):1 over what is behind it"
                    # On the glass, clear of the icon and the words: just
                    # inside the left edge at mid-height, and just under the
                    # top edge at the middle. Its lines are drawn there.
                    $midY = [int](($top + $bottom) / 2)
                    Assert-InkContrast $look.Tone @(@{ X = $left + 6; Y = $midY }, @{ X = [int](($left + $right) / 2); Y = $top + 5 }) "the toast's glass $what"
                    # On each of its two buttons (16 in from the box, 8
                    # apart, in the bottom row), near its left end and
                    # under its word.
                    $half = [int](($right - $left - 32 - 8) / 2)
                    $buttonY = $bottom - 16 - 5
                    Assert-InkContrast $look.Tone @(@{ X = $left + 16 + 8; Y = $buttonY }, @{ X = $left + 16 + $half + 8 + 8; Y = $buttonY }) "the toast's buttons $what"
                    Save-Region ($left - 24) ($top - 24) ($right + 24) ($bottom + 24) "$script:prefix-over-$($step.Kind)"
                } else {
                    Assert $false "$script:prefix $what`: the toast's box in the log"
                }
                # Gone again (its time runs out), so the next window is
                # there before it shows.
                Wait-Until -TimeoutMs 20000 -What 'the toast gone' -Condition { -not [KaleoCi.Native]::IsWindowVisible($script:toastHwnd) } | Out-Null
                Stop-Backdrop $backdrop
                $backdrop = $null
            }
            # And while it shows: the white window under it goes and a
            # black one is there, and the toast's glass follows, in the
            # desk's tone still (a Dark one needs no guard any more, a Light
            # one needs it now), without being hidden and shown again. The
            # toast stays 6 s, so the black
            # window waits under the white one from the start: the white
            # one only has to go.
            $under = Start-Backdrop '#000000'
            $backdrop = Start-Backdrop '#FFFFFF'
            # The one made last is in front, and the first one found.
            Set-Front ([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI backdrop'))
            Start-Sleep -Milliseconds 800
            & $cue
            Wait-Until -TimeoutMs 30000 -What 'the toast on screen' -Condition $toastShown | Out-Null
            Start-Sleep -Milliseconds 800
            $since = Get-LogLength
            Stop-Backdrop $backdrop
            $backdrop = $null
            $follows = if ($desk -eq 'Dark') { 'toast: look dark=true guard=0\b' } else { 'toast: look dark=false guard=[1-9]' }
            try {
                Wait-Until -TimeoutMs 4000 -What 'the toast told of a new look' -Condition { (Read-LogSince $since) -match $follows } | Out-Null
            } catch { Write-Host "  $($_.Exception.Message)" }
            Start-Sleep -Milliseconds 600
            $told = @((Read-LogSince $since) -split "`n" | Where-Object { $_ -match 'toast: look' })
            Assert ($told.Count -gt 0 -and "$($told[-1])" -match $follows) "$script:prefix a black window came under the toast while it showed, its glass followed and it stayed $desk ($(if ($told.Count) { "$($told[-1])".Trim() } else { 'no new look in the log' }))"
            Assert ((Read-LogSince $since) -notmatch 'toast: hidden') "$script:prefix the toast stayed on screen while its glass changed"
            $toast = Get-WindowRect $script:toastHwnd
            Save-Region $toast.Left $toast.Top $toast.Right $toast.Bottom "$script:prefix-a-black-window-came-under"
        } catch {
            Assert $false "$script:prefix`: $($_.Exception.Message)"
            (Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'toast|popup tone|WARN|ERROR' } | Select-Object -Last 60 | ForEach-Object { Write-Host "  log | $($_.Trim())" }
        } finally {
            if ($backdrop) { Stop-Backdrop $backdrop }
            if ($under) { Stop-Backdrop $under }
            Move-Pointer 0 0
            Start-Sleep -Seconds 1
            Stop-Dock $bench $run.Process
        }
    }
    Restore-Blur
    # As it was found.
    if ($null -ne $appsWere) { Set-AppTheme $(if ($appsWere -eq 1) { 'light' } else { 'dark' }) }
    if ($wallWas) { Set-Wallpaper $wallWas }
}

# --- Transparency effects off ----------------------------------------------

# Windows' "Transparency effects" switch, as Settings does it: the value,
# then WM_SETTINGCHANGE "ImmersiveColorSet" to every window.
function Set-Transparency([bool]$On) {
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
    Set-ItemProperty -Path $key -Name EnableTransparency -Value ([int]$On) -Type DWord
    $result = [UIntPtr]::Zero
    [void][KaleoCi.Design]::SendMessageTimeoutW([IntPtr]0xFFFF, 0x001A, [UIntPtr]::Zero, 'ImmersiveColorSet', 2, 5000, [ref]$result)
}

# surface/cover, Light and Dark, from the tokens the app is built with:
# with transparency effects off (Surface mode Solid) it is page/raised in
# the surface's tone, so the Light and Dark page/raised.
$covers = [regex]::Matches($tokens, '--kd-page-raised:\s*(#[0-9A-Fa-f]{6})') | Select-Object -First 2 | ForEach-Object { [Drawing.ColorTranslator]::FromHtml($_.Groups[1].Value) }
$script:cover = @{ Light = $covers[0]; Dark = $covers[1] }
# A popup whose blur stays black is drawn in glass/guard's colour, all of it
# (popup_blur::look), not in surface/cover.
$guards = [regex]::Matches($tokens, '--kd-glass-guard:\s*(#[0-9A-Fa-f]{6})[0-9A-Fa-f]{2}') | Select-Object -First 2 | ForEach-Object { [Drawing.ColorTranslator]::FromHtml($_.Groups[1].Value) }
$script:fullGuard = @{ Light = $guards[0]; Dark = $guards[1] }

# A 3 x 3 average of the screen at (x, y).
function Get-ScreenColour([int]$X, [int]$Y) {
    $bitmap = Get-ScreenBitmap ($X - 1) ($Y - 1) 3 3
    $r = 0; $g = 0; $b = 0
    for ($i = 0; $i -lt 3; $i++) { for ($j = 0; $j -lt 3; $j++) { $p = $bitmap.GetPixel($i, $j); $r += $p.R; $g += $p.G; $b += $p.B } }
    $bitmap.Dispose()
    return [Drawing.Color]::FromArgb([int]($r / 9), [int]($g / 9), [int]($b / 9))
}


# Where each surface shows its fill and nothing else: in its padding, at
# half its height, clear of the rim (the dock: left of Start).
function Get-FillPoint([string]$Surface) {
    switch ($Surface) {
        'dock' {
            $start = (Wait-Button '^Start$').Current.BoundingRectangle
            return @{ X = [int]$start.Left - 5; Y = [int](($start.Top + $start.Bottom) / 2) }
        }
        default {
            $hwnd = switch ($Surface) { 'menu' { Get-MenuWindow } 'previews' { Get-PreviewHwnd } 'tooltip' { Get-FlyoutHwnd } }
            $r = Get-WindowRect $hwnd
            return @{ X = $r.Left + 5; Y = [int](($r.Top + $r.Bottom) / 2) }
        }
    }
}

# The surface's fill is surface/cover in $Tone (solid), to a few levels.
function Assert-Solid([string]$Surface, [string]$Tone, [string]$What) {
    $p = Get-FillPoint $Surface
    $seen = Get-ScreenColour $p.X $p.Y
    $diff = Get-ColourDistance $seen $script:cover[$Tone]
    Assert ($diff -le 4) "$script:prefix $What`: the $Surface is solid $Tone surface/cover $(Format-Colour $script:cover[$Tone]) (drawn $(Format-Colour $seen), off by $diff)"
}

# The same for a window with a blur of its own: at its left edge, half way
# down, where neither Settings nor the license window has anything drawn.
function Assert-WindowSolid($Rect, [string]$Tone, [string]$Name, [switch]$Popup) {
    $seen = Get-ScreenColour ($Rect.Left + 8) ([int](($Rect.Top + $Rect.Bottom) / 2))
    $wanted = if ($Popup) { $script:fullGuard[$Tone] } else { $script:cover[$Tone] }
    $called = if ($Popup) { 'glass/guard' } else { 'surface/cover' }
    $diff = Get-ColourDistance $seen $wanted
    Assert ($diff -le 4) "$script:prefix $Name is solid $Tone $called $(Format-Colour $wanted) (drawn $(Format-Colour $seen), off by $diff)"
}

# The dock's tone, as the core last logged it.
function Get-DockTone([long]$Since) {
    $line = (Read-LogSince $Since) -split "`n" | Where-Object { $_ -match 'tone: picked tone=(Light|Dark)' } | Select-Object -Last 1
    if ($line -match 'tone=(Light|Dark)') { return $Matches[1] }
    return $null
}

# Transparency effects switched off and back on while the dock runs:
# every surface (the dock, a menu that stays open through the switch, the
# previews, the tooltip, an app dragged off the dock) turns solid
# surface/cover, live, and then glass again, as it was. Over the busy light
# wallpaper (Light) and the dark one (Dark), at 100%. The popups take the
# dock's tone while solid (nothing shows through to pick another).
function Test-TransparencyOff {
    Set-DisplayScale 100
    # Where this machine draws no blur the dock would start solid whatever
    # the switch (KD-071): KALEO_BLUR=off keeps the glass, without the blur.
    if ($script:blurCheck -notlike 'blur*') { $env:KALEO_BLUR = 'off' }
    foreach ($tone in 'light', 'dark') {
        $script:prefix = "100-$tone-solid"
        Write-Host "== Transparency effects off and on again, over a $tone wallpaper"
        Set-Tone $tone
        Set-Transparency $true
        $at = Get-LogLength
        $run = Start-Dock $dock
        $apps = @()
        try {
            Wait-Until -TimeoutMs 10000 -What 'menus and tooltips ready' -Condition { (Read-LogSince $at) -match 'tooltips ready' } | Out-Null
            Assert ((Read-LogSince $at) -match 'transparency effects: on, surfaces glass') "$script:prefix the dock starts as glass with transparency effects on"
            $apps = @(
                Start-Process (Join-Path $work 'Mail.exe') -ArgumentList "`"$work`"" -PassThru
                Start-Process notepad -PassThru
                Start-Process notepad -PassThru
            )
            [void](Wait-Button '^Notepad, 2 windows')
            $mail = Get-Centre (Wait-Button '^Mail, 1 window')
            Move-Pointer 0 0
            Start-Sleep -Milliseconds 600
            $dockTone = Get-DockTone $at
            Assert ($null -ne $dockTone) "$script:prefix the dock logged its tone"
            if (-not $dockTone) { $dockTone = if ($tone -eq 'light') { 'Light' } else { 'Dark' } }
            $p = Get-FillPoint 'dock'
            $glass = Get-ScreenColour $p.X $p.Y
            Write-Host "  dock fill as glass: $(Format-Colour $glass) at $($p.X),$($p.Y); tone $dockTone"
            Save-Dock 'a-glass'

            # Off, with the app menu open: the menu stays and turns solid too.
            [void](Open-ContextMenu $mail.X $mail.Y)
            Start-Sleep -Milliseconds 300
            $since = Get-LogLength
            Set-Transparency $false
            Wait-Until -TimeoutMs 5000 -What 'transparency effects off' -Condition { (Read-LogSince $since) -match 'transparency effects changed: off, surfaces solid' } | Out-Null
            Start-Sleep -Milliseconds 400
            Assert ([KaleoCi.Native]::IsWindowVisible((Get-MenuWindow))) "$script:prefix the menu stays open through the switch"
            Assert-Solid 'dock' $dockTone 'switched off'
            Assert-Solid 'menu' $dockTone 'switched off with the menu open'
            Save-Popup (Get-MenuWindow) 'b-menu-switched-off'
            Send-Keys ([byte[]](0x1B))
            Start-Sleep -Milliseconds 400
            Save-Dock 'c-dock'

            # Previews, the tooltip and a dragged app, opened while solid.
            $c = Get-Centre (Wait-Button '^Notepad, 2 windows')
            Move-Pointer $c.X $c.Y
            Wait-Until -TimeoutMs 4000 -What 'previews' -Condition {
                $h = Get-PreviewHwnd
                $h -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($h)
            } | Out-Null
            Start-Sleep -Milliseconds 500
            Assert-Solid 'previews' $dockTone 'opened while off'
            Save-Popup (Get-PreviewHwnd) 'd-previews'
            Move-Pointer 0 0
            Start-Sleep -Milliseconds 700
            $c = Get-Centre (Wait-Button '^Start$')
            Move-Pointer $c.X $c.Y
            Wait-Until -TimeoutMs 4000 -What 'the Start tooltip' -Condition { Test-FlyoutShown } | Out-Null
            Start-Sleep -Milliseconds 300
            Assert-Solid 'tooltip' $dockTone 'opened while off'
            Save-Popup (Get-FlyoutHwnd) 'e-tooltip-start'
            Move-Pointer 0 0
            Start-Sleep -Milliseconds 400
            Test-Ghost 'Mail' 1
            Start-Sleep -Milliseconds 400

            # On again: glass, as it was before the switch.
            $since = Get-LogLength
            Set-Transparency $true
            Wait-Until -TimeoutMs 5000 -What 'transparency effects on' -Condition { (Read-LogSince $since) -match 'transparency effects changed: on, surfaces glass' } | Out-Null
            Start-Sleep -Milliseconds 400
            $p = Get-FillPoint 'dock'
            $again = Get-ScreenColour $p.X $p.Y
            $diff = Get-ColourDistance $again $glass
            Assert ($diff -le 4) "$script:prefix switched on again: the dock is glass as before ($(Format-Colour $again), was $(Format-Colour $glass), off by $diff)"
            Save-Dock 'f-glass-again'
        } catch {
            Assert $false "$script:prefix`: $($_.Exception.Message)"
            (Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'transparency|tone:' } | Select-Object -Last 10 | ForEach-Object { Write-Host "  log | $($_.Trim())" }
        } finally {
            Set-Transparency $true
            $apps | Stop-Process -Force -ErrorAction SilentlyContinue
            Move-Pointer 0 0
            Stop-Dock $dock $run.Process
        }

        # Started with the setting already off: solid from the first frame,
        # with no switch to hear.
        Set-Transparency $false
        $at = Get-LogLength
        $run = Start-Dock $dock
        try {
            Wait-Until -TimeoutMs 10000 -What 'menus and tooltips ready' -Condition { (Read-LogSince $at) -match 'tooltips ready' } | Out-Null
            Assert ((Read-LogSince $at) -match 'transparency effects: off, surfaces solid') "$script:prefix the dock starts solid with transparency effects off"
            Move-Pointer 0 0
            Start-Sleep -Milliseconds 600
            Assert-Solid 'dock' $dockTone 'started with them off'
            Save-Dock 'g-started-off'
        } catch {
            Assert $false "$script:prefix started off: $($_.Exception.Message)"
        } finally {
            Set-Transparency $true
            Stop-Dock $dock $run.Process
        }
    }
    Restore-Blur
}

# Tells the test build's `saver-cue` what Windows would say of energy saver.
function Send-SaverCue([string]$Name) {
    Wait-Until -TimeoutMs 5000 -What "the bench cue $Name" -Condition {
        try { $script:saverCue = [Threading.EventWaitHandle]::OpenExisting("Local\$Name"); $true } catch { $false }
    } | Out-Null
    try { [void]$script:saverCue.Set() } finally { $script:saverCue.Dispose() }
}

# Energy saver on and off while the dock runs (KD-214): solid with a menu
# open, then glass as it was. No runner has a battery, so the test build's
# `saver-cue` says what Windows would; the rest is the shipped path.
function Test-EnergySaver {
    if (-not $BenchDir) { Write-Host '== Energy saver: no bench build given, skipped'; return }
    Set-DisplayScale 100
    if ($script:blurCheck -notlike 'blur*') { $env:KALEO_BLUR = 'off' }
    $script:prefix = '100-light-energy-saver'
    Write-Host '== Energy saver on and off again'
    $bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
    Set-Tone 'light'
    Set-Transparency $true
    $at = Get-LogLength
    $run = Start-Dock $bench 'renderer-limit,saver-cue'
    $app = $null
    try {
        Wait-Until -TimeoutMs 10000 -What 'menus and tooltips ready' -Condition { (Read-LogSince $at) -match 'tooltips ready' } | Out-Null
        Assert ((Read-LogSince $at) -match 'transparency effects: on, surfaces glass') "$script:prefix the dock starts as glass with energy saver off"
        $app = Start-Process (Join-Path $work 'Mail.exe') -ArgumentList "`"$work`"" -PassThru
        $mail = Get-Centre (Wait-Button '^Mail, 1 window')
        Move-Pointer 0 0
        Start-Sleep -Milliseconds 600
        $dockTone = Get-DockTone $at
        Assert ($null -ne $dockTone) "$script:prefix the dock logged its tone"
        if (-not $dockTone) { $dockTone = 'Light' }
        $p = Get-FillPoint 'dock'
        $glass = Get-ScreenColour $p.X $p.Y
        # Glass and solid must differ, or the rest says nothing.
        Assert ((Get-ColourDistance $glass $script:cover[$dockTone]) -gt 4) "$script:prefix the dock is glass to start with ($(Format-Colour $glass))"

        [void](Open-ContextMenu $mail.X $mail.Y)
        Start-Sleep -Milliseconds 300
        $since = Get-LogLength
        Send-SaverCue 'KaleoBench.Saver.On'
        Wait-Until -TimeoutMs 5000 -What 'energy saver heard' -Condition { (Read-LogSince $since) -match 'transparency effects changed: energy saver on, surfaces solid' } | Out-Null
        Start-Sleep -Milliseconds 400
        Assert ([KaleoCi.Native]::IsWindowVisible((Get-MenuWindow))) "$script:prefix the menu stays open through the switch"
        Assert-Solid 'dock' $dockTone 'energy saver on'
        Assert-Solid 'menu' $dockTone 'energy saver on, with the menu open'
        Save-Popup (Get-MenuWindow) 'a-menu-energy-saver'
        Send-Keys ([byte[]](0x1B))
        Start-Sleep -Milliseconds 400
        [void](Open-ContextMenu $mail.X $mail.Y)
        Start-Sleep -Milliseconds 300
        Assert-Solid 'menu' $dockTone 'opened while energy saver is on'

        # Off with that menu open: its look was picked for a solid surface, so
        # it stays one until it closes (KD-660), in glass/guard's full colour.
        $since = Get-LogLength
        Send-SaverCue 'KaleoBench.Saver.Off'
        Wait-Until -TimeoutMs 5000 -What 'energy saver off' -Condition { (Read-LogSince $since) -match 'transparency effects changed: on, surfaces glass' } | Out-Null
        Start-Sleep -Milliseconds 400
        Assert ([KaleoCi.Native]::IsWindowVisible((Get-MenuWindow))) "$script:prefix the menu stays open as energy saver goes off"
        $p = Get-FillPoint 'menu'
        $kept = Get-ScreenColour $p.X $p.Y
        $diff = Get-ColourDistance $kept $script:fullGuard[$dockTone]
        Assert ($diff -le 4) "$script:prefix energy saver off with a menu open: it stays solid $dockTone glass/guard $(Format-Colour $script:fullGuard[$dockTone]) (drawn $(Format-Colour $kept), off by $diff)"
        Save-Popup (Get-MenuWindow) 'b-menu-energy-saver-off'
        Send-Keys ([byte[]](0x1B))
        Move-Pointer 0 0
        Start-Sleep -Milliseconds 400
        $p = Get-FillPoint 'dock'
        $again = Get-ScreenColour $p.X $p.Y
        $diff = Get-ColourDistance $again $glass
        Assert ($diff -le 4) "$script:prefix off again: the dock is glass as before ($(Format-Colour $again), was $(Format-Colour $glass), off by $diff)"
    } catch {
        Assert $false "$script:prefix`: $($_.Exception.Message)"
        (Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'transparency|saver|tone:' } | Select-Object -Last 10 | ForEach-Object { Write-Host "  log | $($_.Trim())" }
    } finally {
        if ($app) { $app | Stop-Process -Force -ErrorAction SilentlyContinue }
        Move-Pointer 0 0
        Stop-Dock $bench $run.Process
    }
    Restore-Blur
}

# Kaleo's own tone in settings.json, for a dock not yet started. With `auto`,
# as shipped, Settings has the wallpaper's tone, whatever Windows' theme and
# whatever window is behind it (KD-449).
function Set-KaleoTone([ValidateSet('auto', 'light', 'dark')][string]$Tone) {
    $file = Join-Path $script:DataDir 'settings.json'
    $settings = Get-Content $file -Raw | ConvertFrom-Json
    $style = if ($settings.glass.style) { $settings.glass.style } else { 'clear' }
    $settings | Add-Member -NotePropertyName glass -NotePropertyValue ([pscustomobject]@{ style = $style; tone = $Tone }) -Force
    Set-Content -Path $file -Value ($settings | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM
}

# Settings opened in $Tone, or what is measured and drawn after it isn't
# what its name says.
function Assert-SettingsTone([long]$Since, [string]$Tone) {
    $line = (Read-LogSince $Since) -split "`n" | Where-Object { $_ -match 'popup tone: picked' -and $_ -match 'what="?settings' } | Select-Object -Last 1
    Assert ($line -match "tone=$Tone\b") "$script:prefix Settings opens in $Tone$(if ($line -notmatch "tone=$Tone\b") { " ($("$line".Trim()))" })"
}

# KD-372: Settings, open all the while, turns solid with Windows' transparency
# effects off and with energy saver on, and is glass again after each. Its
# own stylesheet once kept it see-through. In Light it stands over black and
# in Dark over white, so glass and solid are far apart; Kaleo's tone is set
# for that.
function Test-SettingsSolid {
    Write-Host '== Settings while transparency effects are off, and with energy saver on (KD-372)'
    Set-DisplayScale 100
    if (-not $BenchDir) {
        $script:prefix = '100-settings-solid'
        Write-NotJudged "$script:prefix no bench build given"
        return
    }
    if ($script:blurCheck -notlike 'blur*') { $env:KALEO_BLUR = 'off' }
    $bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
    $title = 'Kaleo Dock settings'
    foreach ($tone in 'Light', 'Dark') {
        $script:prefix = "100-$($tone.ToLowerInvariant())-settings-solid"
        Set-Tone $tone.ToLowerInvariant()
        Set-KaleoTone $tone.ToLowerInvariant()
        Set-Transparency $true
        $at = Get-LogLength
        $run = Start-Dock $bench 'renderer-limit,saver-cue'
        $backdrop = $null
        try {
            Wait-Until -TimeoutMs 10000 -What 'menus and tooltips ready' -Condition { (Read-LogSince $at) -match 'tooltips ready' } | Out-Null
            $backdrop = Start-Backdrop $(if ($tone -eq 'Light') { '#000000' } else { '#FFFFFF' })
            Set-Front ([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI backdrop'))
            Start-Sleep -Milliseconds 300
            Open-FromDock 'Settings' $title
            Assert-SettingsTone $at $tone
            $rect = Get-WindowRect ([KaleoCi.Native]::FindWindowW([NullString]::Value, $title))
            $x = $rect.Left + 8
            $y = [int](($rect.Top + $rect.Bottom) / 2)
            $glass = Get-ScreenColour $x $y
            # Glass and solid must differ, or the rest says nothing.
            Assert ((Get-ColourDistance $glass $script:cover[$tone]) -gt 4) "$script:prefix Settings is glass to start with ($(Format-Colour $glass))"
            foreach ($step in @(
                    @{ Name = 'transparency effects off'; Heard = 'transparency effects changed: off, surfaces solid'; Shot = 'a-transparency-off'
                        On = { Set-Transparency $false }; Off = { Set-Transparency $true } },
                    @{ Name = 'energy saver on'; Heard = 'transparency effects changed: energy saver on, surfaces solid'; Shot = 'b-energy-saver'
                        On = { Send-SaverCue 'KaleoBench.Saver.On' }; Off = { Send-SaverCue 'KaleoBench.Saver.Off' } })) {
                $since = Get-LogLength
                & $step.On
                Wait-Until -TimeoutMs 5000 -What $step.Name -Condition { (Read-LogSince $since) -match $step.Heard } | Out-Null
                Start-Sleep -Milliseconds 500
                Assert-WindowSolid $rect $tone "Settings, open through '$($step.Name)',"
                Save-Region ($rect.Left - 8) ($rect.Top - 8) ($rect.Right + 8) ($rect.Bottom + 8) "$script:prefix-$($step.Shot)"
                $since = Get-LogLength
                & $step.Off
                Wait-Until -TimeoutMs 5000 -What "$($step.Name), undone" -Condition { (Read-LogSince $since) -match 'transparency effects changed: on, surfaces glass' } | Out-Null
                Start-Sleep -Milliseconds 500
                $again = Get-ScreenColour $x $y
                $diff = Get-ColourDistance $again $glass
                Assert ($diff -le 4) "$script:prefix after '$($step.Name)' Settings is glass as before ($(Format-Colour $again), was $(Format-Colour $glass), off by $diff)"
            }
            Send-Keys ([byte[]](0x1B))
        } catch {
            Assert $false "$script:prefix`: $($_.Exception.Message)"
            (Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'transparency|saver|settings window|WARN' } | Select-Object -Last 10 | ForEach-Object { Write-Host "  log | $($_.Trim())" }
        } finally {
            Set-Transparency $true
            if ($backdrop) { Stop-Backdrop $backdrop }
            Move-Pointer 0 0
            Stop-Dock $bench $run.Process
        }
    }
    Set-Tone 'light'
    Set-KaleoTone 'auto'
    Restore-Blur
}

# --- Tray tiles --------------------------------------------------------------

function New-TraySample([int]$Battery, [bool]$Charging, [bool]$Plugged, [hashtable]$Wifi, [int]$Volume, [bool]$Muted, [bool]$Headphones, [string]$Locale, [bool]$Hour12) {
    @{
        battery = @{ percent = $Battery; charging = $Charging; plugged = $Plugged }
        wifi = $Wifi
        sound = @{ volume = $Volume; muted = $Muted; headphones = $Headphones }
        clock = @{ locale = $Locale; hour12 = $Hour12; seconds = $false }
    } | ConvertTo-Json -Compress -Depth 4
}

# The right-hand end of the dock, where the tiles are.
function Save-Tray([string]$Name, [double]$Scale) {
    $d = Get-DockWindowRect
    Save-Region ($d.Right - [int](560 * $Scale)) ($d.Top - 24) ($d.Right + 16) $d.Bottom "$script:prefix-$Name"
}

function Get-ClockSecondsSaved {
    $settings = Get-Content (Join-Path $script:DataDir 'settings.json') -Raw | ConvertFrom-Json
    return [bool]$settings.dock.clockSeconds
}

# How bright the dock's glass is, 0 to 255, all along its lower edge, where
# nothing is drawn on it. $null while there is no dock.
function Get-GlassBrightness([double]$Scale) {
    $d = Get-DockWindowRect
    if ($null -eq $d) { return $null }
    $left = $d.Left + [int](24 * $Scale); $width = $d.Right - [int](24 * $Scale) - $left
    if ($width -lt 100) { return $null }
    $strip = Get-ScreenBitmap $left ($d.Bottom - [int](12 * $Scale)) $width 1
    $sum = 0.0; $count = 0
    for ($x = 0; $x -lt $width; $x += 12) { $c = $strip.GetPixel($x, 0); $sum += ($c.R + $c.G + $c.B) / 3; $count++ }
    $strip.Dispose()
    return $sum / $count
}

# Light all over, with one dark band 440 to 540 DIP from the dock's end:
# past the 420 the dock looks at until its page has said how long its tray
# is, and under any full tray of the test build (560 and more).
function New-BandWallpaper([double]$Scale) {
    $path = Join-Path $work "wallpaper-band-$([int]($Scale * 100)).bmp"
    $bitmap = New-Object Drawing.Bitmap 1920, 1080
    $g = [Drawing.Graphics]::FromImage($bitmap)
    $g.Clear([Drawing.Color]::FromArgb(225, 225, 225))
    $band = New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb(20, 20, 20))
    $end = 1920 - 32 * $Scale
    $g.FillRectangle($band, [int]($end - 540 * $Scale), 0, [int](100 * $Scale), 1080)
    $band.Dispose(); $g.Dispose()
    $bitmap.Save($path, [Drawing.Imaging.ImageFormat]::Bmp)
    $bitmap.Dispose()
    return $path
}

# KD-359: the dock's first picture has the tone it keeps, however long its
# tray is. In run 51793807572 one more tray icon turned the whole dock dark
# over the light wallpaper, and no check looked. With the test build's full
# tray, over both wallpapers, from the moment the dock is seen and for five
# seconds with nothing changed: every look at its glass has the wallpaper's
# tone. At 150% the tray always reaches the dark spot that turned it, with or
# without the chevron. Over the band the tray grows past the dark on every
# start at every scale, as it did in that run. The glass is at least 55% of its colour where it is
# thick, so 150 of 255 tells the tones apart over either wallpaper.
function Test-FirstTone {
    if (-not $BenchDir) { Write-NotJudged 'the dock keeps the tone of its first picture: no bench build given'; return }
    $bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
    foreach ($picture in 'light', 'dark', 'band') {
        $tone = if ($picture -eq 'dark') { 'dark' } else { 'light' }
        Set-Tone $tone
        foreach ($percent in 100, 125, 150) {
            Set-DisplayScale $percent
            $scale = $percent / 100
            if ($picture -eq 'band') { Set-Wallpaper (New-BandWallpaper $scale) }
            $script:prefix = "$percent-$picture-first-tone"
            Write-Host "== The dock's first picture and the tone it keeps at $percent%, the $picture wallpaper"
            Move-Pointer 0 0
            $env:KALEO_TRAY_SAMPLE = New-TraySample 82 $false $false @{ state = 'connected'; name = 'Home'; bars = 4 } 64 $false $false 'en-GB' $false
            $at = Get-LogLength
            $run = Start-Dock $bench 'renderer-limit'
            $watch = [Diagnostics.Stopwatch]::StartNew()
            Remove-Item Env:\KALEO_TRAY_SAMPLE -ErrorAction SilentlyContinue
            try {
                $looks = [System.Collections.Generic.List[object]]::new()
                # The Windows taskbar hides only once the dock is drawn, and
                # Windows shows it a few more times while it lays the screen
                # out (the dock hides it each time, rehide.rs). It shows
                # through the glass, light over any wallpaper, so a look
                # counts only with it gone before and after, and for 50 ms.
                # The log's one tone below holds for those moments too.
                $up = -1000; $seenUp = $false; $cameBack = 0; $wasUp = $false; $pictured = $false
                if (Test-TaskbarVisible) { $up = 0; $seenUp = $true; $wasUp = $true; Save-Dock 'a0-taskbar-still-there' }
                while ($watch.ElapsedMilliseconds -lt 5000) {
                    $ms = $watch.ElapsedMilliseconds
                    if (Test-TaskbarVisible) {
                        if ($seenUp -and -not $wasUp) { $cameBack++ }
                        $up = $ms; $seenUp = $true; $wasUp = $true
                        Start-Sleep -Milliseconds 5
                        continue
                    }
                    $wasUp = $false
                    if ($ms - $up -lt 50) { Start-Sleep -Milliseconds 5; continue }
                    $bright = Get-GlassBrightness $scale
                    if ($null -ne $bright -and -not (Test-TaskbarVisible)) {
                        $looks.Add(@{ Ms = $ms; Bright = $bright })
                        if (-not $pictured) { Save-Dock 'a-first'; $pictured = $true }
                    }
                    Start-Sleep -Milliseconds 100
                }
                if ($seenUp) {
                    Write-Host "  note: the Windows taskbar was last seen $up ms after the dock was, and came back $cameBack time(s) before that"
                    # What the dock itself says: each time Windows showed it
                    # again and the dock hid it, with the moment.
                    (Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'what="hide the taskbar"|Windows showed it again' } |
                        ForEach-Object { Write-Host "  log | $($_.Trim())" }
                }
                Assert ($up -lt 3000) "$script:prefix the Windows taskbar is gone within 3 s of the dock being drawn, and stays gone"
                Save-Dock 'b-five-seconds-later'
                $lines = @((Read-LogSince $at) -split "`n" | Where-Object { $_ -match "tone: picked tone|glass: the dock's look" })
                $lines | ForEach-Object { Write-Host "  log | $($_.Trim())" }
                if ($looks.Count -lt 10) {
                    Write-NotJudged "$script:prefix the dock keeps the tone of its first picture: its glass was seen $($looks.Count) time(s) in 5 s"
                    continue
                }
                $wrong = @($looks | Where-Object { ($_.Bright -gt 150) -ne ($tone -eq 'light') })
                $seen = "$($looks.Count) looks, brightness $([int]$looks[0].Bright) at first and $([int]$looks[$looks.Count - 1].Bright) at the end"
                if ($wrong.Count) { $seen += ", $($wrong.Count) in the other tone from $($wrong[0].Ms) to $($wrong[$wrong.Count - 1].Ms) ms" }
                Assert ($wrong.Count -eq 0) "$script:prefix the dock is $tone in its first picture and stays so ($seen)"
                $logged = @($lines | ForEach-Object { if ($_ -match 'tone: (Light|Dark), guard') { $Matches[1] } } | Select-Object -Unique)
                Assert ($logged.Count -eq 1 -and $logged[0] -eq $tone) "$script:prefix the dock logs that one tone ($($logged -join ', '))"
                # Its glass is thicker only where the tray is over the band.
                if ($picture -eq 'band') {
                    $reached = @($lines -match 'guard: Some\(\d+\) \}\) tray=\d+')
                    if ($reached.Count) {
                        Assert $true "$script:prefix the log says the tray reached the band"
                    } else {
                        Write-NotJudged "$script:prefix a tray that grows after the start: the log never says it reached the band"
                    }
                }
            } catch {
                Assert $false "$script:prefix`: $($_.Exception.Message)"
            } finally {
                Stop-Dock $bench $run.Process
            }
        }
    }
    Set-DisplayScale 100
}

# What a small widget's card at ($Left, $Top) shows inside its rim: the
# middle and the brightest of its pixels. Over the plain dark wallpaper a
# card in the dark tone is dark with light text, one in the light tone is
# light, and one that is not drawn yet is the wallpaper. So for glass and
# for solid cards alike.
function Get-CardInk([int]$Left, [int]$Top) {
    $side = 132
    $bitmap = Get-ScreenBitmap ($Left + 12) ($Top + 12) $side $side
    $all = for ($y = 0; $y -lt $side; $y += 2) { for ($x = 0; $x -lt $side; $x += 2) { $c = $bitmap.GetPixel($x, $y); [int](($c.R + $c.G + $c.B) / 3) } }
    $bitmap.Dispose()
    $sorted = @($all | Sort-Object)
    $mid = $sorted[[int]($sorted.Count / 2)]
    $top = $sorted[$sorted.Count - 1]
    $ink = if ($mid -ge 100) { 'Light' } elseif ($top -gt 150) { 'Dark' } else { 'not drawn' }
    return "$ink (middle $mid, brightest $top)"
}

# One start of the test build with its full tray: the brightness of the
# dock's glass at each look from the moment the dock is seen and for $Ms,
# then, once the dock has picked its tone, the ink of the two widgets on
# the desktop, and what the dock logged. The dock is closed again.
# The dock is shown over Windows' taskbar, which goes only once the dock
# has drawn. Until then the taskbar is seen through the clear glass, and a
# look at the glass measures the taskbar: in this case's first run
# (51903775679) the first looks of two starts read 170 where the dock's own
# text was right from the first picture (KD-401). So a look counts only
# once Windows says its taskbar is off the screen, before and after the
# look, and not the first such look either: the screen may hold the
# taskbar a frame longer. The looks before are printed and judge nothing.
function Watch-StartLooks([string]$Bench, [string]$Shot, [int]$Ms = 5000) {
    # Only the last line's object leaves this function.
    Move-Pointer 0 0 | Out-Null
    $env:KALEO_TRAY_SAMPLE = New-TraySample 82 $false $false @{ state = 'connected'; name = 'Home'; bars = 4 } 64 $false $false 'en-GB' $false
    $at = Get-LogLength
    $run = Start-Dock $Bench 'renderer-limit'
    $watch = [Diagnostics.Stopwatch]::StartNew()
    Remove-Item Env:\KALEO_TRAY_SAMPLE -ErrorAction SilentlyContinue
    $looks = [System.Collections.Generic.List[object]]::new()
    $cards = @()
    try {
        # When Windows' taskbar was first seen off the screen; -1 until then.
        $gone = -1
        $first = $true
        while ($first -or $watch.ElapsedMilliseconds -lt $Ms) {
            $at_ms = if ($first) { 0 } else { $watch.ElapsedMilliseconds }
            $bar = Test-TaskbarVisible
            $bright = Get-GlassBrightness 1.0
            $bar = (Test-TaskbarVisible) -or $bar
            $settled = $gone -ge 0 -and -not $bar
            if (-not $bar -and $gone -lt 0) { $gone = $at_ms }
            if ($null -ne $bright) { $looks.Add(@{ Ms = $at_ms; Bright = $bright; Counts = $settled }) }
            if ($first) {
                # Every start's first picture: a start that fails has one.
                Save-Dock "$Shot-a-first" | Out-Null
                $first = $false
            } else {
                Start-Sleep -Milliseconds 100
            }
        }
        Wait-Until -TimeoutMs 10000 -What 'the tone picked' -Condition { ([string](Read-LogSince $at)).Contains('tone: picked') } | Out-Null
        # This dock's own widgets window: the one before may still be going
        # (KD-319). It covers the work area; a widget's place is from its
        # top-left.
        $mine = [uint32]$run.Process.Id
        Wait-Until -TimeoutMs 15000 -What 'the widgets window' -Condition {
            $script:keptInkWidgets = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock widgets')
            if ($script:keptInkWidgets -eq [IntPtr]::Zero) { return $false }
            $owner = [uint32]0
            [void][KaleoCi.Design]::GetWindowThreadProcessId($script:keptInkWidgets, [ref]$owner)
            $owner -eq $mine -and [KaleoCi.Native]::IsWindowVisible($script:keptInkWidgets)
        } | Out-Null
        Start-Sleep -Milliseconds 400
        $area = Get-WindowRect $script:keptInkWidgets
        $cards = @((Get-CardInk ($area.Left + 24) ($area.Top + 24)), (Get-CardInk ($area.Left + 204) ($area.Top + 24)))
        # These two of the long starts only: the rest say it in a line.
        if ($Ms -ge 5000) {
            Save-Region $area.Left $area.Top ($area.Left + 384) ($area.Top + 204) "$script:prefix-$Shot-b-widgets" | Out-Null
            Save-Dock "$Shot-c-at-the-end" | Out-Null
        }
    } finally {
        Stop-Dock $Bench $run.Process | Out-Null
    }
    $log = [string](Read-LogSince $at)
    @($log -split "`n" | Where-Object { $_ -match "tone: |glass: the dock's look|drawn_on_screen" }) | ForEach-Object { Write-Host "  log | $($_.Trim())" }
    $tones = [regex]::Matches($log, "glass: the dock's look look=Some\(TextLook \{ tone: (Light|Dark)")
    $tone = if ($tones.Count) { $tones[$tones.Count - 1].Groups[1].Value } else { '' }
    # A change of ink moves the glass by 100 of 255 and more; nothing else
    # in these seconds moves it by 30, once Windows' taskbar is gone.
    $counted = @($looks | Where-Object { $_.Counts })
    $before = @($looks | Where-Object { -not $_.Counts })
    $other = @()
    if ($counted.Count) {
        $last = $counted[$counted.Count - 1].Bright
        $other = @($counted | Where-Object { [Math]::Abs($_.Bright - $last) -gt 30 })
    }
    $seen = "$($counted.Count) looks with Windows' taskbar gone, brightness $(if ($counted.Count) { "$([int]$counted[0].Bright) at first ($($counted[0].Ms) ms) and $([int]$counted[$counted.Count - 1].Bright) at the end" } else { 'never read' })"
    if ($other.Count) { $seen += ", $($other.Count) in another ink until $($other[$other.Count - 1].Ms) ms" }
    if ($before.Count) { $seen += "; $($before.Count) look(s) before that, taskbar still there or only just gone, not judged: $((($before | ForEach-Object { "$([int]$_.Bright) at $($_.Ms) ms" }) -join ', '))" }
    $seen += "; the widgets: $($cards -join ', ')"
    return [pscustomobject]@{
        Looks = $counted.Count
        Other = $other.Count
        Seen = $seen
        Tone = $tone
        Cards = $cards
        Started = $log.IndexOf('tone: the dock starts in the ink it picked last time')
        Drawn = $log.IndexOf('step="drawn_on_screen"')
        Corrected = $log.Contains('tone: kept ink corrected')
    }
}

# The widgets of one start are in the dark tone: a light one fails, one
# that was not drawn is not judged.
function Assert-CardsDark($Start, [string]$What) {
    $light = @($Start.Cards | Where-Object { $_ -like 'Light*' })
    $missing = @($Start.Cards | Where-Object { $_ -like 'not drawn*' })
    if ($light.Count -eq 0 -and ($missing.Count -or $Start.Cards.Count -lt 2)) {
        Write-NotJudged "$script:prefix $What the widgets are in the dock's ink: $($Start.Cards.Count - $missing.Count) of 2 drawn ($($Start.Cards -join ', '))"
    } else {
        Assert ($light.Count -eq 0) "$script:prefix $What the widgets are in the dock's ink ($($Start.Cards -join ', '))"
    }
}

# KD-357: the dock starts in the ink it picked last time. Until its first
# look at the wallpaper ended the dock had the ink of Windows' app theme,
# for about a second where that is not the wallpaper's (run 51843048295:
# drawn at 749 ms, the wallpaper's ink at 1637 ms). Test-FirstTone can't see
# it: there Windows' theme is the wallpaper's tone. Here it is the other
# one, the plain dark wallpaper with Windows' apps in light mode, and two
# widgets are on the desktop.
# The first start has no tone.json and writes one; what it showed is
# printed and not judged, that start is as it always was. From the second
# start's first picture on the glass must not change, the log must say the
# dock started in the kept ink before it was drawn, and never that the ink
# was corrected. The widgets must be in that ink too: their window is
# being made at the moment the kept ink is handed out, and one that
# missed it would stay in Windows' theme. That is a matter of timing, so
# eight more such starts follow. Then, with the dock closed each time:
# another wallpaper, and a broken file. Neither may be used, and each
# start writes a good file.
function Test-KeptInk {
    $script:prefix = '100-kept-ink'
    if (-not $BenchDir) { Write-NotJudged "$script:prefix the dock starts in the ink it picked last time: no bench build given"; return }
    $bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
    $kept = Join-Path $script:DataDir 'tone.json'
    $file = Join-Path $script:DataDir 'settings.json'
    $was = Get-Content $file -Raw
    $wasWallpaper = (Get-ItemProperty -Path 'HKCU:\Control Panel\Desktop' -Name WallPaper -ErrorAction SilentlyContinue).WallPaper
    $wasLight = (Get-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' -Name AppsUseLightTheme -ErrorAction SilentlyContinue).AppsUseLightTheme
    Write-Host "== The dock starts in the ink it picked last time (KD-357)"
    Set-DisplayScale 100
    $settings = $was | ConvertFrom-Json
    $items = @(
        [pscustomobject]@{ id = 1; kind = 'date'; size = 'S'; x = 24; y = 24 }
        [pscustomobject]@{ id = 2; kind = 'cpu'; size = 'S'; x = 204; y = 24 }
    )
    $settings | Add-Member -NotePropertyName widgets -NotePropertyValue ([pscustomobject]@{ items = $items }) -Force
    Set-Content -Path $file -Value ($settings | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM
    $dark = New-Wallpaper 'dark' -Plain
    Set-Wallpaper $dark
    Set-AppTheme 'light'
    Remove-Item $kept -ErrorAction SilentlyContinue
    # The runner's terminal is over the top-left, where the widgets are.
    (New-Object -ComObject Shell.Application).MinimizeAll()
    Start-Sleep -Milliseconds 800
    try {
        $first = Watch-StartLooks $bench 'first-start' | Select-Object -Last 1
        Write-Host "  first start, nothing kept: $($first.Seen)"
        Assert ($first.Started -lt 0) "$script:prefix a start with no tone.json starts as it always did"
        Assert ($first.Tone -eq 'Dark') "$script:prefix the first start ends Dark over the dark wallpaper (logged: $($first.Tone))"
        Assert-CardsDark $first 'at the first start'
        Assert (Test-Path $kept) "$script:prefix the first start writes tone.json"
        if (-not (Test-Path $kept)) { return }
        $text = Get-Content $kept -Raw
        Write-Host "  tone.json: $($text -replace '\s+', ' ')"
        $names = @(@('wallpaper-plain', '.bmp', ':\', $env:USERNAME) | Where-Object { $_ -and $text.Contains($_) })
        Assert ($names.Count -eq 0) "$script:prefix tone.json names no folder and no picture ($($names -join ', '))"

        $second = Watch-StartLooks $bench 'second-start' | Select-Object -Last 1
        Write-Host "  second start: $($second.Seen)"
        Assert ($second.Started -ge 0 -and $second.Drawn -ge 0 -and $second.Started -lt $second.Drawn) "$script:prefix the second start takes the kept ink before the dock is drawn"
        Assert (-not $second.Corrected) "$script:prefix the second start's first look confirms the kept ink"
        Assert ($second.Tone -eq 'Dark') "$script:prefix the second start ends Dark (logged: $($second.Tone))"
        if ($second.Looks -lt 10) {
            Write-NotJudged "$script:prefix the second start's glass keeps one ink once Windows' taskbar is gone: seen $($second.Looks) time(s) in 5 s ($($second.Seen))"
        } else {
            Assert ($second.Other -eq 0) "$script:prefix the second start's glass keeps one ink once Windows' taskbar is gone ($($second.Seen))"
        }
        Assert-CardsDark $second 'at the second start'
        # Every start here is warm: the dock has started dozens of times on
        # this machine, and a runner can't be restarted inside a job.
        Write-NotJudged "$script:prefix KD-357, lane 4, real PC list: the kept ink on the first start after the machine came up. Every start here is warm; judged on a real PC by two restarts: the first start learns the ink, the second must be right at once"
        # The pictures prove the mend only where the first start showed the
        # change of ink it mends.
        if ($first.Other -eq 0) {
            Write-NotJudged "$script:prefix the change of ink at a first start was not seen on this machine (its first look ended before the dock was seen), so the second start's pictures alone show no difference"
        }
        foreach ($n in 3..10) {
            $more = Watch-StartLooks $bench "start-$n" 1500 | Select-Object -Last 1
            Write-Host "  start $n`: $($more.Seen)"
            Assert ($more.Started -ge 0 -and $more.Started -lt $more.Drawn -and -not $more.Corrected) "$script:prefix start $n takes the kept ink before the dock is drawn, and its first look confirms it"
            if ($more.Looks -lt 3) {
                Write-NotJudged "$script:prefix start $n`'s glass keeps one ink once Windows' taskbar is gone: seen $($more.Looks) time(s) ($($more.Seen))"
            } else {
                Assert ($more.Other -eq 0) "$script:prefix start $n`'s glass keeps one ink once Windows' taskbar is gone ($($more.Seen))"
            }
            Assert-CardsDark $more "at start $n"
        }

        Set-Wallpaper (New-Wallpaper 'light' -Plain)
        Set-AppTheme 'dark'
        $third = Watch-StartLooks $bench 'another-wallpaper' 1500 | Select-Object -Last 1
        Write-Host "  another wallpaper and theme: $($third.Seen)"
        Assert ($third.Started -lt 0) "$script:prefix a pick for another wallpaper is not used"
        Assert ($third.Tone -eq 'Light') "$script:prefix that start ends Light over the light wallpaper (logged: $($third.Tone))"
        $rewritten = Get-Content $kept -Raw
        Assert ($rewritten -ne $text -and $rewritten -cmatch '"dark":\s*false') "$script:prefix tone.json holds the new pick"

        Set-Content -Path $kept -Value '{ "pickedFor": { "app"' -Encoding utf8NoBOM
        $fourth = Watch-StartLooks $bench 'broken-file' 1500 | Select-Object -Last 1
        Write-Host "  a tone.json cut off: $($fourth.Seen)"
        Assert ($fourth.Started -lt 0) "$script:prefix a broken tone.json is not used"
        Assert ($fourth.Tone -eq 'Light') "$script:prefix that start ends Light (logged: $($fourth.Tone))"
        $mended = $null
        try { $mended = Get-Content $kept -Raw | ConvertFrom-Json } catch { $mended = $null }
        Assert ($null -ne $mended -and $mended.dark -eq $false) "$script:prefix that start writes a good tone.json again"
    } catch {
        Assert $false "$script:prefix`: $($_.Exception.Message)"
    } finally {
        Set-Content -Path $file -Value $was -Encoding utf8NoBOM -NoNewline
        if ($wasWallpaper) { Set-Wallpaper $wasWallpaper }
        Set-AppTheme $(if ($wasLight -eq 0) { 'dark' } else { 'light' })
    }
}

# The tiles in each state Figma draws (425:22901), from the bench build's
# KALEO_TRAY_SAMPLE, over both wallpapers; then solid with transparency
# effects off; the battery's and the sound's tooltips; then the clock's
# menu turns seconds on and off, live and saved.
function Test-TrayTiles {
    if (-not $BenchDir) { Write-Host '== Tray tiles: no bench build given, skipped'; return }
    $bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
    $samples = @(
        @{ Shot = 'a-tiles'; Scales = @(100, $Zoom); Name = '^Battery 82%$'; Json = (New-TraySample 82 $false $false @{ state = 'connected'; name = 'Home'; bars = 4 } 64 $false $false 'en-GB' $false) }
        @{ Shot = 'b-charging-weak-headphones-12h'; Scales = @(100); Name = '^Battery 15%, charging$'; Json = (New-TraySample 15 $true $true @{ state = 'connected'; name = 'Office 5G'; bars = 2 } 30 $false $true 'en-US' $true) }
        @{ Shot = 'c-low-wifi-off-muted'; Scales = @(100); Name = '^Battery 6%$'; Json = (New-TraySample 6 $false $false @{ state = 'off' } 40 $true $false 'en-GB' $false) }
        @{ Shot = 'd-full-connecting-silent'; Scales = @(100); Name = '^Battery 100%, plugged in$'; Json = (New-TraySample 100 $false $true @{ state = 'connecting' } 0 $false $false 'de-DE' $false) }
        @{ Shot = 'd2-wired'; Scales = @(100, $Zoom); Name = '^Battery 54%$'; Json = (New-TraySample 54 $false $false @{ state = 'wired'; link = 'internet' } 64 $false $false 'en-GB' $false) }
        @{ Shot = 'd3-wired-no-internet'; Scales = @(100); Name = '^Battery 53%$'; Json = (New-TraySample 53 $false $false @{ state = 'wired'; link = 'local' } 64 $false $false 'en-GB' $false) }
        # Windows' own Do Not Disturb on (the runner's, switched as Windows'
        # button does): the clock's moon after the date (Figma 977:59624).
        @{ Shot = 'f-clock-do-not-disturb'; Scales = @(100, $Zoom); Name = '^Battery 82%$'; Quiet = $true; Json = (New-TraySample 82 $false $false @{ state = 'connected'; name = 'Home'; bars = 4 } 64 $false $false 'en-GB' $false) }
    )
    $runnerQuiet = [KaleoCi.Quiet]::Get()
    foreach ($tone in 'light', 'dark') {
        Set-Tone $tone
        foreach ($sample in $samples) {
            foreach ($percent in $sample.Scales) {
                Set-DisplayScale $percent
                $scale = $percent / 100
                $script:prefix = "$percent-$tone-tray"
                Write-Host "== Tray tiles $($sample.Shot) at $percent%, $tone"
                $env:KALEO_TRAY_SAMPLE = $sample.Json
                [KaleoCi.Quiet]::Set($(if ($sample.Quiet) { 'Microsoft.QuietHoursProfile.PriorityOnly' } else { $runnerQuiet }))
                $at = Get-LogLength
                $startedAt = [DateTime]::UtcNow.AddSeconds(-1)
                $run = Start-Dock $bench 'renderer-limit'
                Remove-Item Env:\KALEO_TRAY_SAMPLE -ErrorAction SilentlyContinue
                try {
                    Wait-Until -TimeoutMs 10000 -What 'tray ready' -Condition { (Read-LogSince $at) -match 'tray: showing the sample' } | Out-Null
                    [void](Wait-Button $sample.Name 5000)
                    Assert ($null -ne $script:found) "$script:prefix $($sample.Shot): the battery tile reads $($sample.Name)"
                    if ($sample.Quiet) {
                        # Windows' quiet-hours object takes seconds to answer a
                        # new process on this runner. Runner-only allowance
                        # (owner, 2026-12-22): on a CI runner the wait may run
                        # up to 2 minutes longer, as Windows' Do Not Disturb
                        # service there sometimes takes about 120 s; on the
                        # owner's Windows 11 PC a fresh start checked Windows
                        # in 38 ms. The check after the wait is unchanged.
                        $allowanceMs = if ($env:GITHUB_ACTIONS -eq 'true') { 120000 } else { 0 }
                        $quietTimer = [Diagnostics.Stopwatch]::StartNew()
                        # Only a line written since this start counts: the text
                        # since $at can hold an earlier run's (the log rotates),
                        # which once let the wait end in 1 ms, before this run
                        # had heard from Windows.
                        Wait-Until -TimeoutMs (30000 + $allowanceMs) -What 'quiet ready' -Condition {
                            @((Read-LogSince $at) -split "`n" | Where-Object {
                                $_ -match '^(\S+)\s.*quiet: ready' -and [DateTime]::Parse($Matches[1]).ToUniversalTime() -ge $startedAt
                            }).Count -ge 1
                        } | Out-Null
                        $quietMs = $quietTimer.ElapsedMilliseconds
                        if ($quietMs -gt 30000) {
                            Write-Host "  runner-only allowance used: quiet ready took $quietMs ms (limit 30000 ms, plus up to $allowanceMs ms on a CI runner)"
                        } else {
                            Write-Host "  quiet ready in $quietMs ms"
                        }
                        [void](Wait-Button 'Do not disturb is on$' 5000)
                        Assert ($null -ne $script:found) "$script:prefix $($sample.Shot): the clock says Do not disturb is on"
                    }
                    Move-Pointer 0 0
                    Start-Sleep -Milliseconds 600
                    Save-Tray $sample.Shot $scale
                    if ($sample.Shot -ne 'a-tiles' -or $percent -ne 100) { continue }

                    # The battery's and the sound's two-line tooltips after
                    # a rest (the bench build's fixed times and names).
                    foreach ($tile in @(@{ Shot = 'h-note-battery'; Name = '^Battery 82%$' }, @{ Shot = 'i-note-sound'; Name = '^(Mute speakers|Speakers, \d+%)$' })) {
                        $c = Get-Centre (Wait-Button $tile.Name)
                        Move-Pointer $c.X $c.Y
                        Wait-Until -TimeoutMs 4000 -What "the $($tile.Shot) tooltip" -Condition { Test-FlyoutShown } | Out-Null
                        Start-Sleep -Milliseconds 300
                        Save-Popup (Get-FlyoutHwnd) $tile.Shot
                        Move-Pointer 0 0
                        Start-Sleep -Milliseconds 150
                        Assert (-not (Test-FlyoutShown)) "$script:prefix the $($tile.Shot) tooltip goes when the pointer leaves"
                    }

                    # Lifted: the battery tile held and dragged along the
                    # tray rides 12 px off the dock with the glass's drop
                    # shadow, as an app does (Figma 682:56979). Brought back
                    # to its place before the release, so nothing moves.
                    $c = Get-Centre (Wait-Button '^Battery 82%$')
                    Move-Pointer $c.X $c.Y
                    Send-PointerTo $c.X $c.Y
                    Start-Sleep -Milliseconds 100
                    $since = Get-LogLength
                    [KaleoCi.Native]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
                    try {
                        for ($i = 1; $i -le 6; $i++) {
                            Send-PointerTo ($c.X + [int](6 * $i * $scale)) $c.Y
                            Start-Sleep -Milliseconds 16
                        }
                        Start-Sleep -Milliseconds 350
                        $lifted = (Wait-Button '^Battery 82%$').Current.BoundingRectangle
                        Save-Tray 'k-lifted' $scale
                        for ($i = 5; $i -ge 0; $i--) {
                            Send-PointerTo ($c.X + [int](6 * $i * $scale)) $c.Y
                            Start-Sleep -Milliseconds 16
                        }
                    } finally {
                        [KaleoCi.Native]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
                    }
                    $rise = [int][math]::Round($c.Y - ($lifted.Top + $lifted.Height / 2))
                    Assert ([math]::Abs($rise - [int][math]::Round(12 * $scale)) -le 2) "$script:prefix a held tile rides 12 px off the dock (rose $rise px)"
                    Start-Sleep -Milliseconds 400
                    Assert (-not ((Read-LogSince $since) -match 'tray: order saved')) "$script:prefix a tile brought back to its place keeps the order"
                    Assert (-not (Test-PanelShown)) "$script:prefix a drag opens no panel"
                    Move-Pointer 0 0

                    # Solid, with transparency effects off.
                    $since = Get-LogLength
                    Set-Transparency $false
                    Wait-Until -TimeoutMs 5000 -What 'transparency effects off' -Condition { (Read-LogSince $since) -match 'transparency effects changed: off' } | Out-Null
                    Start-Sleep -Milliseconds 400
                    Save-Tray 'e-solid' $scale
                    Set-Transparency $true
                    Wait-Until -TimeoutMs 5000 -What 'transparency effects on' -Condition { (Read-LogSince $since) -match 'transparency effects changed: on' } | Out-Null
                    Start-Sleep -Milliseconds 400

                    # Seconds on from the clock's menu: live, and saved.
                    $clock = Wait-Button '^\d{1,2}:\d{2}, '
                    Assert ($null -ne $clock) "$script:prefix the clock reads hours and minutes"
                    $c = Get-Centre $clock
                    $items = Open-ContextMenu $c.X $c.Y
                    Assert (($items -contains 'Show seconds') -and ($items -contains 'Date and time settings')) "$script:prefix the clock's menu offers Show seconds and Date and time settings ($($items -join ' | '))"
                    Start-Sleep -Milliseconds 300
                    Save-Popup (Get-MenuWindow) 'f-clock-menu'
                    $since = Get-LogLength
                    Invoke-MenuItem 'Show seconds'
                    [void](Wait-Button '^\d{1,2}:\d{2}:\d{2}, ' 3000)
                    Assert ($null -ne $script:found) "$script:prefix the clock shows seconds straight after Show seconds"
                    Wait-Until -TimeoutMs 5000 -What 'seconds saved' -Condition { (Read-LogSince $since) -match 'clock: seconds saved' } | Out-Null
                    Assert (Get-ClockSecondsSaved) "$script:prefix Show seconds is saved in settings.json"
                    Move-Pointer 0 0
                    Start-Sleep -Milliseconds 400
                    Save-Tray 'g-seconds' $scale
                    # Off again.
                    $c = Get-Centre (Wait-Button '^\d{1,2}:\d{2}:\d{2}, ')
                    $items = Open-ContextMenu $c.X $c.Y
                    Assert ($items -contains 'Hide seconds') "$script:prefix with seconds on, the menu offers Hide seconds ($($items -join ' | '))"
                    Invoke-MenuItem 'Hide seconds'
                    [void](Wait-Button '^\d{1,2}:\d{2}, ' 3000)
                    Assert ($null -ne $script:found) "$script:prefix the clock drops the seconds straight after Hide seconds"
                    Wait-Until -TimeoutMs 5000 -What 'seconds saved off' -Condition { -not (Get-ClockSecondsSaved) } | Out-Null
                    Assert (-not (Get-ClockSecondsSaved)) "$script:prefix Hide seconds is saved in settings.json"

                    # Reorder from the keyboard: the battery one place on,
                    # shown at once and saved; then back.
                    $registered = (Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'shortcut: focuses the dock' } | Select-Object -First 1
                    $shortcut = if ($registered -match 'Ctrl\+Win\+Alt\+D') { [byte[]](0x11, 0x5B, 0x12, 0x44) } else { [byte[]](0x5B, 0x12, 0x44) }
                    $press = Get-LogLength
                    Send-Keys $shortcut
                    # The shortcut moves the keyboard to the apps on the
                    # page's own turn; the battery takes it only after.
                    Wait-Until -TimeoutMs 3000 -What 'the shortcut focusing the dock' -Condition { (Read-LogSince $press) -match 'shortcut: dock focused' } | Out-Null
                    # The page's own turn lands on an app; only then may the
                    # battery take the keyboard, or the page takes it back.
                    Wait-Until -TimeoutMs 3000 -What 'the page focusing an app' -Condition {
                        $focused = [Windows.Automation.AutomationElement]::FocusedElement
                        $null -ne $focused -and $focused.Current.NativeWindowHandle -eq 0 -and $focused.Current.Name -match ', (not running|\d+ windows?)'
                    } | Out-Null
                    $battery = Wait-Button '^Battery 82%$'
                    Wait-Until -TimeoutMs 3000 -What 'the battery tile focused' -Condition {
                        $battery.SetFocus()
                        Start-Sleep -Milliseconds 200
                        [Windows.Automation.AutomationElement]::FocusedElement.Current.Name -match '^Battery'
                    } | Out-Null
                    Assert ([KaleoCi.Design]::GetForegroundWindow() -eq (Get-DockHwnd)) "$script:prefix the dock holds the front before the keys (in front: $(Get-FrontDescription))"
                    $since = Get-LogLength
                    Send-Keys ([byte[]](0x12, 0x10, 0x27))
                    try {
                        Wait-Until -TimeoutMs 5000 -What 'order saved' -Condition { (Read-LogSince $since) -match 'tray: order saved' } | Out-Null
                    } catch {
                        # Say where the keys went: the focus and the front
                        # window as the wait ran out.
                        $focus = [Windows.Automation.AutomationElement]::FocusedElement
                        throw "$($_.Exception.Message); focus then: '$($focus.Current.Name)' ($($focus.Current.ControlType.ProgrammaticName)); in front: $(Get-FrontDescription)"
                    }
                    $saved = (Get-Content (Join-Path $script:DataDir 'settings.json') -Raw | ConvertFrom-Json).dock.trayOrder -join ','
                    Assert ($saved -eq 'wifi,battery,sound,clock') "$script:prefix Alt+Shift+Right moves the battery one place on, saved ($saved)"
                    $b = (Wait-Button '^Battery 82%$').Current.BoundingRectangle
                    $w = (Wait-Button '^Wi-Fi, ').Current.BoundingRectangle
                    Assert ($b.Left -gt $w.Left) "$script:prefix the battery tile is drawn after Wi-Fi ($($b.Left) > $($w.Left))"
                    Move-Pointer 0 0
                    Start-Sleep -Milliseconds 400
                    Save-Tray 'j-battery-moved' $scale
                    $since = Get-LogLength
                    Send-Keys ([byte[]](0x12, 0x10, 0x25))
                    Wait-Until -TimeoutMs 5000 -What 'order saved back' -Condition { (Read-LogSince $since) -match 'tray: order saved' } | Out-Null
                    $saved = (Get-Content (Join-Path $script:DataDir 'settings.json') -Raw | ConvertFrom-Json).dock.trayOrder -join ','
                    Assert ($saved -eq 'battery,wifi,sound,clock') "$script:prefix Alt+Shift+Left puts it back, saved ($saved)"
                    Send-Keys ([byte[]](0x1B))
                } catch {
                    Assert $false "$script:prefix $($sample.Shot): $($_.Exception.Message)"
                    Get-DockButtons | ForEach-Object { Write-Host "  button: $($_.Current.Name)" }
                    (Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'tray|clock|shortcut|WARN' } | Select-Object -Last 12 | ForEach-Object { Write-Host "  log | $($_.Trim())" }
                    $focused = [Windows.Automation.AutomationElement]::FocusedElement
                    if ($focused) { Write-Host "  focused: $($focused.Current.Name) (window $($focused.Current.NativeWindowHandle))" }
                    Write-Host "  in front: $(Get-FrontDescription); the dock is $(Get-DockHwnd)"
                } finally {
                    Set-Transparency $true
                    Move-Pointer 0 0
                    Stop-Dock $bench $run.Process
                }
            }
        }
    }
    [KaleoCi.Quiet]::Set($runnerQuiet)
    Set-DisplayScale 100
}

# --- Desktop widgets ---------------------------------------------------------

# The desktop widgets (step 7) from saved layouts, in two sets that each
# fit a 125% screen: the time widgets (Date, Analog clock and Week number at
# S, M and L), then the system ones (Memory and CPU at S, M and L). Each is shot
# over both wallpapers at 100% and 125%. Then what a shot can't show:
# Narrator has each widget's name, a click away from the widgets reaches
# the desktop and one on a widget reaches the widget, an app window over a
# widget stays over it when another widget is clicked, and the system
# widgets read the PC.
# A battery for the bench build's Battery widget (KALEO_BATTERY_SAMPLE): a
# runner has none. The day before: 60% at the start, down to 40%, charged
# to full, unplugged 4h22m ago.
function New-BatterySample([int]$Percent, [bool]$Charging, [bool]$Plugged, $Left, $ToFull, [bool]$Saver, $Unplugged) {
    @{
        percent = $Percent
        charging = $Charging
        plugged = $Plugged
        minutesLeft = $Left
        minutesToFull = $ToFull
        mode = 'balanced'
        saver = $Saver
        unpluggedMinutesAgo = $Unplugged
        history = @(
            @{ minutesAgo = 1440; percent = 60 }
            @{ minutesAgo = 1300; percent = 52 }
            @{ minutesAgo = 1160; percent = 44 }
            @{ minutesAgo = 1080; percent = 40 }
            @{ minutesAgo = 960; percent = 58 }
            @{ minutesAgo = 840; percent = 86 }
            @{ minutesAgo = 760; percent = 100 }
            @{ minutesAgo = 262; percent = 100 }
            @{ minutesAgo = 120; percent = 90 }
            @{ minutesAgo = 0; percent = $Percent }
        )
        health = 91
        cycles = 214
    } | ConvertTo-Json -Compress -Depth 4
}

function Test-Widgets {
    $file = Join-Path $script:DataDir 'settings.json'
    $was = Get-Content $file -Raw
    $sets = @(
        [pscustomobject]@{
            Shot = 'a'
            Names = @('Date widget', 'Analog clock widget', 'Week number widget')
            Items = @(
                [pscustomobject]@{ id = 1; kind = 'date'; size = 'S'; x = 24; y = 24 }
                [pscustomobject]@{ id = 2; kind = 'date'; size = 'M'; x = 204; y = 24 }
                [pscustomobject]@{ id = 3; kind = 'date'; size = 'L'; x = 564; y = 24 }
                [pscustomobject]@{ id = 4; kind = 'analogClock'; size = 'S'; x = 24; y = 384 }
                [pscustomobject]@{ id = 5; kind = 'analogClock'; size = 'M'; x = 204; y = 384 }
                [pscustomobject]@{ id = 6; kind = 'analogClock'; size = 'L'; x = 924; y = 24 }
                [pscustomobject]@{ id = 7; kind = 'weekNumber'; size = 'S'; x = 564; y = 384 }
                [pscustomobject]@{ id = 8; kind = 'weekNumber'; size = 'M'; x = 744; y = 384 }
                [pscustomobject]@{ id = 9; kind = 'weekNumber'; size = 'L'; x = 1104; y = 384 }
            )
        }
        [pscustomobject]@{
            Shot = 'c-system'
            Names = @('Memory widget', 'CPU widget')
            Items = @(
                [pscustomobject]@{ id = 1; kind = 'memory'; size = 'S'; x = 24; y = 24 }
                [pscustomobject]@{ id = 2; kind = 'memory'; size = 'M'; x = 204; y = 24 }
                [pscustomobject]@{ id = 3; kind = 'memory'; size = 'L'; x = 564; y = 24 }
                [pscustomobject]@{ id = 4; kind = 'cpu'; size = 'S'; x = 24; y = 384 }
                [pscustomobject]@{ id = 5; kind = 'cpu'; size = 'M'; x = 204; y = 384 }
                [pscustomobject]@{ id = 6; kind = 'cpu'; size = 'L'; x = 924; y = 24 }
                # The runner has no battery: the widget says so.
                [pscustomobject]@{ id = 7; kind = 'battery'; size = 'M'; x = 564; y = 384 }
            )
        }
        # The Battery widget from the bench build's samples: on battery
        # (Figma's 82%), then charging from 15%.
        [pscustomobject]@{
            Shot = 'd-battery'
            Bench = $true
            Sample = (New-BatterySample 82 $false $false 310 $null $false 262)
            Names = @('Battery widget')
            Items = @(
                [pscustomobject]@{ id = 1; kind = 'battery'; size = 'S'; x = 24; y = 24 }
                [pscustomobject]@{ id = 2; kind = 'battery'; size = 'M'; x = 204; y = 24 }
                [pscustomobject]@{ id = 3; kind = 'battery'; size = 'L'; x = 564; y = 24 }
            )
        }
        [pscustomobject]@{
            Shot = 'e-battery-charging'
            Bench = $true
            Sample = (New-BatterySample 15 $true $true $null 103 $true $null)
            Names = @('Battery widget')
            Items = @(
                [pscustomobject]@{ id = 1; kind = 'battery'; size = 'S'; x = 24; y = 24 }
                [pscustomobject]@{ id = 2; kind = 'battery'; size = 'M'; x = 204; y = 24 }
                [pscustomobject]@{ id = 3; kind = 'battery'; size = 'L'; x = 564; y = 24 }
            )
        }
        # Keep awake, started from M's "2 h": S, M and L show it on, and
        # Windows lists the dock's power request until the dock ends.
        [pscustomobject]@{
            Shot = 'f-keep-awake'
            Names = @('Keep awake widget')
            Items = @(
                [pscustomobject]@{ id = 1; kind = 'keepAwake'; size = 'S'; x = 24; y = 24 }
                [pscustomobject]@{ id = 2; kind = 'keepAwake'; size = 'M'; x = 204; y = 24 }
                [pscustomobject]@{ id = 3; kind = 'keepAwake'; size = 'L'; x = 564; y = 24 }
            )
        }
        # Stopwatch: each of S, M and L started, and L given three laps so it
        # marks the fastest and slowest.
        [pscustomobject]@{
            Shot = 'g-stopwatch'
            Names = @('Stopwatch widget')
            Items = @(
                [pscustomobject]@{ id = 1; kind = 'stopwatch'; size = 'S'; x = 24; y = 24 }
                [pscustomobject]@{ id = 2; kind = 'stopwatch'; size = 'M'; x = 204; y = 24 }
                [pscustomobject]@{ id = 3; kind = 'stopwatch'; size = 'L'; x = 564; y = 24 }
            )
        }
        # Recycle Bin: three files sent to the bin, as in Figma's L; on light
        # 100% L's Empty bin then empties it, after asking.
        [pscustomobject]@{
            Shot = 'h-recycle-bin'
            Names = @('Recycle Bin widget')
            Items = @(
                [pscustomobject]@{ id = 1; kind = 'recycleBin'; size = 'S'; x = 24; y = 24 }
                [pscustomobject]@{ id = 2; kind = 'recycleBin'; size = 'M'; x = 204; y = 24 }
                [pscustomobject]@{ id = 3; kind = 'recycleBin'; size = 'L'; x = 564; y = 24 }
            )
        }
        # Now playing: first with nothing playing, then with Figma's track
        # played through Windows' own media player (scripts/ci/media-player.ps1).
        [pscustomobject]@{
            Shot = 'i-now-playing'
            Names = @('Now playing widget')
            Items = @(
                [pscustomobject]@{ id = 1; kind = 'nowPlaying'; size = 'S'; x = 24; y = 24 }
                [pscustomobject]@{ id = 2; kind = 'nowPlaying'; size = 'M'; x = 204; y = 24 }
                [pscustomobject]@{ id = 3; kind = 'nowPlaying'; size = 'L'; x = 564; y = 24 }
            )
        }
        # Focus timer: M and L started (each widget has its own), S waiting.
        [pscustomobject]@{
            Shot = 'j-focus'
            Names = @('Focus timer widget')
            Items = @(
                [pscustomobject]@{ id = 1; kind = 'focus'; size = 'S'; x = 24; y = 24 }
                [pscustomobject]@{ id = 2; kind = 'focus'; size = 'M'; x = 204; y = 24 }
                [pscustomobject]@{ id = 3; kind = 'focus'; size = 'L'; x = 564; y = 24 }
            )
        }
        # Weather: New York (the run's time zone) from MET Norway, live; on
        # light 100% M's city search finds Nairobi, and M then shows it. So
        # do S and L, which have no city of their own.
        [pscustomobject]@{
            Shot = 'k-weather'
            Names = @('Weather widget')
            Items = @(
                [pscustomobject]@{ id = 1; kind = 'weather'; size = 'S'; x = 24; y = 24 }
                [pscustomobject]@{ id = 2; kind = 'weather'; size = 'M'; x = 204; y = 24 }
                [pscustomobject]@{ id = 3; kind = 'weather'; size = 'L'; x = 564; y = 24 }
            )
        }
        # Widgets pinned to the dock (Size=Dock tiles, Figma 429:23293):
        # Focus timer, Now playing, Weather and CPU, then Memory and
        # Stopwatch, which drop first when the dock is tight.
        [pscustomobject]@{
            Shot = 'l-dock'
            # Narrator's names are checked in the dock itself (below): the
            # desktop's widget page holds none of these tiles.
            Names = @()
            Items = @(
                [pscustomobject]@{ id = 1; kind = 'focus'; size = 'S'; x = 24; y = 24 }
                [pscustomobject]@{ id = 2; kind = 'nowPlaying'; size = 'S'; x = 204; y = 24 }
                [pscustomobject]@{ id = 3; kind = 'weather'; size = 'S'; x = 384; y = 24 }
                [pscustomobject]@{ id = 4; kind = 'cpu'; size = 'S'; x = 564; y = 24 }
                [pscustomobject]@{ id = 5; kind = 'memory'; size = 'S'; x = 744; y = 24 }
                [pscustomobject]@{ id = 6; kind = 'stopwatch'; size = 'S'; x = 924; y = 24 }
            )
            Dock = @(1, 2, 3, 4, 5, 6)
        }
        # Next event (Figma 196:426): first Add calendar; on light 100% a
        # page that isn't a calendar is refused, then a calendar with an
        # event every half hour (scripts/ci/half-hourly.ics, from this
        # branch) is pasted, read, shown by S, M and L and by the Island,
        # removed and pasted again. The other runs read it at start.
        [pscustomobject]@{
            Shot = 'm-next-event'
            Names = @('Next event widget')
            Items = @(
                [pscustomobject]@{ id = 1; kind = 'nextEvent'; size = 'S'; x = 24; y = 24 }
                [pscustomobject]@{ id = 2; kind = 'nextEvent'; size = 'M'; x = 204; y = 24 }
                [pscustomobject]@{ id = 3; kind = 'nextEvent'; size = 'L'; x = 564; y = 24 }
            )
        }
        # Mic level (Figma 251:24553) with a stand-in for OBS, which the
        # runner doesn't have: not set up, set up from L, with levels, muted
        # from M, then OBS forgotten again, so each run starts without it.
        [pscustomobject]@{
            Shot = 'n-mic-level'
            Names = @('Mic level widget')
            Items = @(
                [pscustomobject]@{ id = 1; kind = 'micLevel'; size = 'S'; x = 24; y = 24 }
                [pscustomobject]@{ id = 2; kind = 'micLevel'; size = 'M'; x = 204; y = 24 }
                [pscustomobject]@{ id = 3; kind = 'micLevel'; size = 'L'; x = 564; y = 24 }
            )
            Dock = @(1)
        }
        # Notifications (Figma 332:37556): access off, on with two test
        # notifications, one more that waits for a press on the tile, then
        # Clear all. The user's access switch is the runner's, put back after.
        [pscustomobject]@{
            Shot = 'o-notifications'
            Names = @('Notifications widget')
            Items = @(
                [pscustomobject]@{ id = 1; kind = 'notifications'; size = 'S'; x = 24; y = 24 }
                [pscustomobject]@{ id = 2; kind = 'notifications'; size = 'M'; x = 204; y = 24 }
                [pscustomobject]@{ id = 3; kind = 'notifications'; size = 'L'; x = 564; y = 24 }
            )
            Dock = @(1)
        }
    )
    try {
        foreach ($set in $sets) {
            $exe = $dock
            $bench = ''
            if ($set.PSObject.Properties['Bench']) {
                if (-not $BenchDir) { Write-Host "== Widgets ($($set.Shot)): no bench build given, skipped"; continue }
                $exe = Join-Path $BenchDir 'kaleo-dock-bench.exe'
                $bench = 'renderer-limit'
            }
            $settings = $was | ConvertFrom-Json
            $widgets = [pscustomobject]@{ items = $set.Items }
            if ($set.PSObject.Properties['Dock']) { $widgets | Add-Member -NotePropertyName dock -NotePropertyValue $set.Dock }
            $settings | Add-Member -NotePropertyName widgets -NotePropertyValue $widgets -Force
            Set-Content -Path $file -Value ($settings | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM
            foreach ($tone in 'light', 'dark') {
                Set-Tone $tone
                foreach ($percent in 100, $Zoom) {
                    Set-DisplayScale $percent
                    $script:prefix = "$percent-$tone-widgets"
                    Write-Host "== Widgets ($($set.Shot)) at $percent%, $tone"
                    $logAt = Get-LogLength
                    if ($set.PSObject.Properties['Sample']) { $env:KALEO_BATTERY_SAMPLE = $set.Sample }
                    if ($set.Shot -eq 'm-next-event' -and $percent -eq 100 -and $tone -eq 'light') {
                        Remove-Item (Join-Path $script:DataDir 'calendar.json') -ErrorAction SilentlyContinue
                    }
                    $run = Start-Dock $exe $bench
                    Remove-Item Env:\KALEO_BATTERY_SAMPLE -ErrorAction SilentlyContinue
                    $notepad = $null
                    try {
                        $scale = $percent / 100
                        # This dock's own: the one before has given its exit
                        # code, but Windows may still be taking its windows
                        # away. Taken for this one's, it was gone a moment
                        # later, and 17 of 30 looks at 125% waited for its
                        # scale in vain (KD-319, run 51752052594).
                        $mine = [uint32]$run.Process.Id
                        Wait-Until -TimeoutMs 15000 -What 'the widgets window' -Condition {
                            $script:widgetsHwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock widgets')
                            if ($script:widgetsHwnd -eq [IntPtr]::Zero) { return $false }
                            $owner = [uint32]0
                            [void][KaleoCi.Design]::GetWindowThreadProcessId($script:widgetsHwnd, [ref]$owner)
                            $owner -eq $mine -and [KaleoCi.Native]::IsWindowVisible($script:widgetsHwnd)
                        } | Out-Null
                        $hwnd = $script:widgetsHwnd
                        $dpi = [int]($percent * 96 / 100)
                        Wait-Until -TimeoutMs 15000 -What "widgets at $percent%" -Condition { [KaleoCi.Native]::GetDpiForWindow($hwnd) -eq $dpi } | Out-Null
                        # Every app window minimised, as Win+M does: the runner
                        # leaves its terminal open over the top-left, and the
                        # widgets sit under every app. They stay on the desktop.
                        (New-Object -ComObject Shell.Application).MinimizeAll()
                        Start-Sleep -Milliseconds 800
                        Assert ([KaleoCi.Native]::IsWindowVisible($hwnd) -and -not [KaleoCi.Native]::IsIconic($hwnd)) "$script:prefix the widgets stay on the desktop when every window is minimised"
                        # The window covers the work area; a widget's place is
                        # DIP from its top-left.
                        $area = Get-WindowRect $hwnd
                        $at = { param([int]$X, [int]$Y) [pscustomobject]@{ X = $area.Left + [int]($X * $scale); Y = $area.Top + [int]($Y * $scale) } }
                        Move-Pointer ($area.Right - 8) ($area.Bottom - 8)
                        Start-Sleep -Milliseconds 1500
                        $root = $Uia::FromHandle($hwnd)
                        if ($set.Shot -eq 'a') {
                            Save-Region $area.Left $area.Top ($area.Left + [int](1480 * $scale)) ($area.Top + [int](760 * $scale)) "$script:prefix-a-all"
                        } elseif ($set.Shot -eq 'f-keep-awake') {
                            # The first look may find nothing: see g-stopwatch.
                            Wait-Until -TimeoutMs 10000 -What 'the 2h button' -Condition {
                                $script:two = $root.FindFirst($Tree::Descendants, (New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, '2h')))
                                $null -ne $script:two
                            } | Out-Null
                            $two = $script:two
                            Assert ($null -ne $two) "$script:prefix Keep awake M offers 2h"
                            $box = $two.Current.BoundingRectangle
                            Send-Click ([int]($box.X + $box.Width / 2)) ([int]($box.Y + $box.Height / 2))
                            Wait-Until -TimeoutMs 10000 -What 'Keep awake on' -Condition {
                                $texts = $root.FindAll($Tree::Descendants, [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name }
                                @($texts | Where-Object { $_ -match '^Awake until ' }).Count -eq 1 -and @($texts | Where-Object { $_ -match '^(1:59|2:00)$' }).Count -eq 2
                            } | Out-Null
                            Move-Pointer ($area.Right - 8) ($area.Bottom - 8)
                            Start-Sleep -Milliseconds 400
                            Save-Region $area.Left $area.Top ($area.Left + [int](930 * $scale)) ($area.Top + [int](390 * $scale)) "$script:prefix-$($set.Shot)"
                            if ($percent -eq 100 -and $tone -eq 'light') {
                                $requests = (powercfg /requests) -join "`n"
                                Assert ($requests -match 'Keep awake is on') "$script:prefix Windows lists the dock's power request"
                                Write-Host $requests
                            }
                        } elseif ($set.Shot -eq 'h-recycle-bin') {
                            $bin = (New-Object -ComObject Shell.Application).NameSpace(10)
                            if ($bin.Items().Count -eq 0) {
                                Add-Type -AssemblyName Microsoft.VisualBasic
                                $dir = Join-Path $env:TEMP 'kaleo-bin'
                                New-Item -ItemType Directory -Force $dir | Out-Null
                                # Oldest first, a second apart, so the newest is
                                # Figma's first row.
                                # Not $file: that is settings.json, which every set after
                                # this one writes its widgets to.
                                foreach ($sent in @(@('Moodboard v1.png', 12), @('Screen recording 2.mp4', 9), @('old-export.zip', 18))) {
                                    $path = Join-Path $dir $sent[0]
                                    $stream = [IO.File]::Create($path)
                                    $stream.SetLength($sent[1] * 1MB)
                                    $stream.Close()
                                    [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile($path, 'OnlyErrorDialogs', 'SendToRecycleBin')
                                    Start-Sleep -Milliseconds 1100
                                }
                            }
                            $named = { param([string]$Name) @($root.FindAll($Tree::Descendants, (New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, $Name)))) }
                            # A row reads as one name: "old-export.zip, 18 MB,
                            # Today", without ".zip" where Explorer hides it.
                            Wait-Until -TimeoutMs 15000 -What 'the bin read' -Condition {
                                $texts = $root.FindAll($Tree::Descendants, [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name }
                                @($texts | Where-Object { $_ -match '^old-export(\.zip)?, 18 MB, \S' }).Count -eq 1 -and @($texts | Where-Object { $_ -match '^Moodboard v1(\.png)?, 12 MB, \S' }).Count -eq 1 -and (& $named 'Empty bin').Count -eq 2
                            } | Out-Null
                            Move-Pointer ($area.Right - 8) ($area.Bottom - 8)
                            Start-Sleep -Milliseconds 400
                            Save-Region $area.Left $area.Top ($area.Left + [int](930 * $scale)) ($area.Top + [int](390 * $scale)) "$script:prefix-$($set.Shot)"
                            if ($percent -eq 100 -and $tone -eq 'light') {
                                $press = {
                                    param([string]$Name)
                                    $button = & $named $Name | Sort-Object { $_.Current.BoundingRectangle.X } | Select-Object -Last 1
                                    Assert ($null -ne $button) "$script:prefix a $Name button"
                                    $box = $button.Current.BoundingRectangle
                                    Send-Click ([int]($box.X + $box.Width / 2)) ([int]($box.Y + $box.Height / 2))
                                }
                                & $press 'Empty bin'
                                Wait-Until -TimeoutMs 5000 -What 'Empty bin asking first' -Condition { (& $named 'Delete for good').Count -eq 1 } | Out-Null
                                Start-Sleep -Milliseconds 600
                                Assert ($bin.Items().Count -ge 3) "$script:prefix asking empties nothing"
                                Save-Region $area.Left $area.Top ($area.Left + [int](930 * $scale)) ($area.Top + [int](390 * $scale)) "$script:prefix-$($set.Shot)-asking"
                                & $press 'Delete for good'
                                Wait-Until -TimeoutMs 30000 -What 'the bin emptied' -Condition { $bin.Items().Count -eq 0 } | Out-Null
                                Wait-Until -TimeoutMs 10000 -What 'the widgets reading an empty bin' -Condition { (& $named 'Empty').Count -eq 3 } | Out-Null
                                Save-Region $area.Left $area.Top ($area.Left + [int](930 * $scale)) ($area.Top + [int](390 * $scale)) "$script:prefix-$($set.Shot)-empty"
                            }
                        } elseif ($set.Shot -eq 'i-now-playing') {
                            $named = { param([string]$Name) @($root.FindAll($Tree::Descendants, (New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, $Name)))) }
                            Move-Pointer ($area.Right - 8) ($area.Bottom - 8)
                            Wait-Until -TimeoutMs 10000 -What 'nothing playing' -Condition { (& $named 'Nothing playing').Count -eq 3 } | Out-Null
                            Start-Sleep -Milliseconds 400
                            Save-Region $area.Left $area.Top ($area.Left + [int](930 * $scale)) ($area.Top + [int](390 * $scale)) "$script:prefix-$($set.Shot)-nothing"
                            # Windows PowerShell 5.1 reaches WinRT's media player.
                            $state = Join-Path $env:TEMP 'kaleo-player-state.txt'
                            Remove-Item $state -ErrorAction SilentlyContinue
                            $player = Start-Process powershell.exe -PassThru -WindowStyle Hidden -ArgumentList @(
                                '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', (Join-Path $PSScriptRoot 'media-player.ps1'), '-State', $state)
                            try {
                                $deadline = (Get-Date).AddSeconds(20)
                                while ((Get-Date) -lt $deadline -and -not ((Test-Path $state) -and (Get-Content $state -ErrorAction SilentlyContinue) -eq 'Playing')) {
                                    Start-Sleep -Milliseconds 300
                                }
                                $playing = (Test-Path $state) -and (Get-Content $state -ErrorAction SilentlyContinue) -eq 'Playing'
                                if (-not $playing) {
                                    # The runner has no media playback (Windows
                                    # Server without Media Foundation): say so
                                    # rather than pass a playing shot unseen.
                                    Write-Host "== Now playing ($script:prefix): the runner's media player did not start (state: $(Get-Content $state -ErrorAction SilentlyContinue)); shot Nothing playing only"
                                } else {
                                    Wait-Until -TimeoutMs 15000 -What 'the track in all three' -Condition {
                                        (& $named 'Low Tide Study').Count -eq 3 -and (& $named 'Pause').Count -eq 3
                                    } | Out-Null
                                    # Pause from M: all three follow.
                                    $pause = & $named 'Pause' | Sort-Object { $_.Current.BoundingRectangle.X } | Select-Object -Index 1
                                    $box = $pause.Current.BoundingRectangle
                                    Move-Pointer ($area.Right - 8) ($area.Bottom - 8)
                                    Start-Sleep -Milliseconds 1500
                                    Save-Region $area.Left $area.Top ($area.Left + [int](930 * $scale)) ($area.Top + [int](390 * $scale)) "$script:prefix-$($set.Shot)"
                                    if ($percent -eq 100 -and $tone -eq 'light') {
                                        Send-Click ([int]($box.X + $box.Width / 2)) ([int]($box.Y + $box.Height / 2))
                                        Wait-Until -TimeoutMs 5000 -What 'the player paused' -Condition { (Get-Content $state -ErrorAction SilentlyContinue) -eq 'Paused' } | Out-Null
                                        Wait-Until -TimeoutMs 5000 -What 'all three paused' -Condition { (& $named 'Play').Count -eq 3 } | Out-Null
                                        Move-Pointer ($area.Right - 8) ($area.Bottom - 8)
                                        Start-Sleep -Milliseconds 400
                                        Save-Region $area.Left $area.Top ($area.Left + [int](930 * $scale)) ($area.Top + [int](390 * $scale)) "$script:prefix-$($set.Shot)-paused"
                                    }
                                }
                            } finally {
                                Stop-Process -Id $player.Id -Force -ErrorAction SilentlyContinue
                            }
                        } elseif ($set.Shot -eq 'j-focus') {
                            $named = { param([string]$Name) @($root.FindAll($Tree::Descendants, (New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, $Name)))) }
                            # A button cut off by its widget's edge is still in
                            # Narrator's tree, but its box is cut as well.
                            Wait-Until -TimeoutMs 10000 -What 'the Focus buttons' -Condition {
                                (& $named 'Focus timer widget').Count -eq 3 -and @(& $named 'Start'; & $named 'Pause').Count -eq 2
                            } | Out-Null
                            $frames = @((& $named 'Focus timer widget') | ForEach-Object { $_.Current.BoundingRectangle })
                            foreach ($button in @(& $named 'Start'; & $named 'Pause')) {
                                $box = $button.Current.BoundingRectangle
                                $around = @($frames | Where-Object { $_.Contains($box) })
                                Assert ($around.Count -eq 1 -and $box.Height -ge 30 * $scale) "$script:prefix $($button.Current.Name) sits whole inside its Focus timer ($([int]$box.Width) x $([int]$box.Height) at $([int]$box.X), $([int]$box.Y))"
                            }
                            # Timers are kept across restarts: an earlier
                            # tone may have started them already.
                            foreach ($button in (& $named 'Start')) {
                                $box = $button.Current.BoundingRectangle
                                Send-Click ([int]($box.X + $box.Width / 2)) ([int]($box.Y + $box.Height / 2))
                                Start-Sleep -Milliseconds 300
                            }
                            Wait-Until -TimeoutMs 5000 -What 'M and L running' -Condition {
                                $texts = $root.FindAll($Tree::Descendants, [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name }
                                (& $named 'Pause').Count -eq 2 -and @($texts | Where-Object { $_ -match '^Break at ' }).Count -eq 1 -and (& $named 'Round 1 of 4').Count -ge 1
                            } | Out-Null
                            Move-Pointer ($area.Right - 8) ($area.Bottom - 8)
                            Start-Sleep -Milliseconds 1200
                            Save-Region $area.Left $area.Top ($area.Left + [int](930 * $scale)) ($area.Top + [int](390 * $scale)) "$script:prefix-$($set.Shot)"
                            if ($percent -eq 100 -and $tone -eq 'light') {
                                # L's Break tab: paused, a whole 5 minutes.
                                $tab = & $named 'Break' | Where-Object { $_.Current.ControlType -eq [Windows.Automation.ControlType]::TabItem } | Select-Object -First 1
                                Assert ($null -ne $tab) "$script:prefix L's Break tab"
                                $box = $tab.Current.BoundingRectangle
                                Send-Click ([int]($box.X + $box.Width / 2)) ([int]($box.Y + $box.Height / 2))
                                Wait-Until -TimeoutMs 5000 -What 'L on a break' -Condition { (& $named '5:00').Count -eq 1 -and (& $named 'of 5 min').Count -eq 1 } | Out-Null
                                Move-Pointer ($area.Right - 8) ($area.Bottom - 8)
                                Start-Sleep -Milliseconds 400
                                Save-Region $area.Left $area.Top ($area.Left + [int](930 * $scale)) ($area.Top + [int](390 * $scale)) "$script:prefix-$($set.Shot)-break"
                                & $named 'Focus' | Where-Object { $_.Current.ControlType -eq [Windows.Automation.ControlType]::TabItem } | Select-Object -First 1 | ForEach-Object {
                                    $box = $_.Current.BoundingRectangle
                                    Send-Click ([int]($box.X + $box.Width / 2)) ([int]($box.Y + $box.Height / 2))
                                }
                            }
                        } elseif ($set.Shot -eq 'l-dock') {
                            $dockRoot = $Uia::FromHandle((Get-DockHwnd))
                            $byName = { param([string]$Pattern) @($dockRoot.FindAll($Tree::Descendants, [Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -match $Pattern }) }
                            Wait-Until -TimeoutMs 30000 -What 'the pinned tiles in the dock' -Condition {
                                (& $byName '^Widgets$').Count -eq 1 -and (& $byName '^Focus \d+:\d\d left\. (Start|Pause)$').Count -eq 1
                            } | Out-Null
                            # Narrator names every pinned tile in the dock's
                            # Widgets group (Memory and Stopwatch may drop
                            # when the dock is tight, so four at least).
                            $tiles = @($dockRoot.FindAll($Tree::Descendants, [Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.ClassName -match '(^| )dock-w( |$)' })
                            $unnamed = @($tiles | Where-Object { [string]::IsNullOrWhiteSpace($_.Current.Name) })
                            Assert ($tiles.Count -ge 4 -and $unnamed.Count -eq 0) "$script:prefix Narrator names every dock widget tile ($($tiles.Count) tiles, $($unnamed.Count) unnamed: $(($tiles | ForEach-Object { $_.Current.Name }) -join ' | '))"
                            Start-Sleep -Milliseconds 800
                            Save-Dock 'l-dock' 24
                            if ($percent -eq 100 -and $tone -eq 'light') {
                                # A press on the Focus tile starts (or pauses) the
                                # timer the desktop widget shows: both show the
                                # same time left. An earlier set may have left
                                # this id's timer running; pause it first.
                                $press = {
                                    $tile = (& $byName '^Focus \d+:\d\d left\. (Start|Pause)$')[0]
                                    $box = $tile.Current.BoundingRectangle
                                    Send-Click ([int]($box.X + $box.Width / 2)) ([int]($box.Y + $box.Height / 2))
                                }
                                if ((& $byName '^Focus \d+:\d\d left\. Pause$').Count -eq 1) {
                                    & $press
                                    Wait-Until -TimeoutMs 5000 -What 'the Focus tile paused' -Condition { (& $byName '^Focus \d+:\d\d left\. Start$').Count -eq 1 } | Out-Null
                                }
                                & $press
                                Wait-Until -TimeoutMs 5000 -What 'the Focus tile running' -Condition { (& $byName '^Focus \d+:\d\d left\. Pause$').Count -eq 1 } | Out-Null
                                # The tile and the widget are read a moment apart,
                                # so the widget is read before and after the tile:
                                # if a second ticks over between the reads, the
                                # tile's time is still one of the two.
                                Wait-Until -TimeoutMs 5000 -What 'the Focus widget showing the same time' -Condition {
                                    $widgetTexts = { $root.FindAll($Tree::Descendants, [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name } }
                                    $before = @(& $widgetTexts)
                                    $label = (& $byName '^Focus \d+:\d\d left\. Pause$')[0].Current.Name
                                    $after = @(& $widgetTexts)
                                    $left = ([regex]::Match($label, '\d+:\d\d')).Value
                                    @($before + $after | Where-Object { $_ -eq $left }).Count -ge 1
                                } | Out-Null
                                Move-Pointer ($area.Right - 8) ($area.Bottom - 8)
                                Start-Sleep -Milliseconds 400
                                Save-Dock 'l-dock-running' 24
                                # The Island (step 8): a running Focus timer
                                # shows at the top centre, its Timer state,
                                # without taking activation. Pausing it lets
                                # the Island close and its window hide.
                                $foreground = [KaleoCi.Native]::GetForegroundWindow()
                                $islandHwnd = [IntPtr]::Zero
                                Wait-Until -TimeoutMs 5000 -What 'the Island showing the Timer' -Condition {
                                    $script:islandHwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock Island')
                                    $script:islandHwnd -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($script:islandHwnd) -and
                                        @($Uia::FromHandle($script:islandHwnd).FindAll($Tree::Descendants, [Windows.Automation.Condition]::TrueCondition) |
                                            Where-Object { $_.Current.Name -match '^Timer, \d+:\d\d left, of 25 min, round \d$' }).Count -eq 1
                                } | Out-Null
                                $islandHwnd = $script:islandHwnd
                                Assert ([KaleoCi.Native]::GetForegroundWindow() -eq $foreground) "$script:prefix the Island showed without taking the foreground"
                                $island = Get-WindowRect $islandHwnd
                                $screen = Get-MonitorRect (Get-DockHwnd)
                                $middle = [int](($island.Left + $island.Right) / 2)
                                Assert ([Math]::Abs($middle - [int](($screen.Left + $screen.Right) / 2)) -le 2) "$script:prefix the Island centred on the screen (middle $middle)"
                                Start-Sleep -Milliseconds 700
                                Save-Region $island.Left $island.Top $island.Right $island.Bottom "$script:prefix-island-timer"
                                # The S stopwatch lies under it, and its name
                                # ran through the second line (KD-497): it is
                                # covered right behind the Island's words, and
                                # the glass beside them stays clear.
                                $told = @((Read-LogSince $logAt) -split "`n" | Where-Object { $_ -match 'island: look' })[-1]
                                Assert ("$told" -match ' names=true') "$script:prefix a widget's text under the Island is covered behind its words ($("$told".Trim()))"
                                Assert ("$told" -match 'guard=([0-9]|[12][0-9]|30) ') "$script:prefix over the widget the Island's glass stays clear, 30 % at most"
                                Assert-IslandLetters "the Island over the widgets, timer"
                                # It is drawn, not an empty window: the pill's
                                # middle (where the time is) differs from the
                                # same pixels once the Island has closed.
                                $pillW = [int](120 * $scale); $pillH = [int](44 * $scale)
                                $pillX = $middle - [int]($pillW / 2)
                                $shown = Get-ScreenBitmap $pillX $island.Top $pillW $pillH
                                & $press
                                Wait-Until -TimeoutMs 5000 -What 'the Island closed' -Condition { -not [KaleoCi.Native]::IsWindowVisible($islandHwnd) } | Out-Null
                                Start-Sleep -Milliseconds 300
                                $gone = Get-ScreenBitmap $pillX $island.Top $pillW $pillH
                                $diff = 0; $count = 0
                                for ($y = 0; $y -lt $pillH; $y += 2) {
                                    for ($x = 0; $x -lt $pillW; $x += 2) {
                                        $a = $shown.GetPixel($x, $y); $b = $gone.GetPixel($x, $y)
                                        $diff += [Math]::Abs($a.R - $b.R) + [Math]::Abs($a.G - $b.G) + [Math]::Abs($a.B - $b.B); $count += 1
                                    }
                                }
                                $shown.Dispose(); $gone.Dispose()
                                $mean = [Math]::Round($diff / [Math]::Max(1, $count), 1)
                                Assert ($mean -ge 6) "$script:prefix the Island drew its pill (mean change $mean where it was)"
                                # An app's first window: the Island says it
                                # launched, for 2.5 s, then closes again.
                                # None open before, or it would not be a launch.
                                # The words are there twice, as the Island's
                                # name (a group) and as the text Narrator
                                # announces: the name is what counts.
                                Get-Process -Name notepad -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
                                Start-Sleep -Milliseconds 1500
                                $notepad = Start-Process notepad.exe -PassThru
                                try {
                                    Wait-Until -TimeoutMs 8000 -What 'the Island saying Notepad launched' -Condition {
                                        [KaleoCi.Native]::IsWindowVisible($islandHwnd) -and
                                            @($Uia::FromHandle($islandHwnd).FindAll($Tree::Descendants, [Windows.Automation.Condition]::TrueCondition) |
                                                Where-Object { $_.Current.Name -eq 'Notepad launched' -and $_.Current.ControlType -eq [Windows.Automation.ControlType]::Group }).Count -eq 1
                                    } | Out-Null
                                    Start-Sleep -Milliseconds 500
                                    Save-Region $island.Left $island.Top $island.Right $island.Bottom "$script:prefix-island-launched"
                                    Assert-IslandLetters "the Island over the widgets, launched"
                                    Wait-Until -TimeoutMs 6000 -What 'the Island closed after the launch' -Condition { -not [KaleoCi.Native]::IsWindowVisible($islandHwnd) } | Out-Null
                                } finally {
                                    Get-Process -Name notepad -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
                                    # Gone, so the clean-up below has none to stop.
                                    if ($notepad) { $notepad.Dispose(); $notepad = $null }
                                }
                            }
                        } elseif ($set.Shot -eq 'm-next-event') {
                            $named = { param([string]$Name) @($root.FindAll($Tree::Descendants, (New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, $Name)))) }
                            $texts = { $root.FindAll($Tree::Descendants, [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name } }
                            $press = {
                                param([string]$Name)
                                $button = & $named $Name | Sort-Object { $_.Current.BoundingRectangle.X } | Select-Object -First 1
                                Assert ($null -ne $button) "$script:prefix a $Name button"
                                $box = $button.Current.BoundingRectangle
                                Send-Click ([int]($box.X + $box.Width / 2)) ([int]($box.Y + $box.Height / 2))
                            }
                            $shown = { @(& $texts | Where-Object { $_ -eq 'Design review' }).Count -ge 3 }
                            # The calendar is on GitHub's file server, which now
                            # and then answers 503. The widget says to try again
                            # then, and so does this, three times.
                            $connected = {
                                param([string]$What)
                                foreach ($try in 1..4) {
                                    $script:busy = $false
                                    Wait-Until -TimeoutMs 30000 -What $What -Condition {
                                        $script:busy = @(& $texts | Where-Object { $_ -like '*Try again in a few minutes.' }).Count -gt 0
                                        $script:busy -or (& $shown)
                                    } | Out-Null
                                    if (-not $script:busy) { return }
                                    Write-Host "    note: $script:prefix the calendar's server is busy (try $try)"
                                    if ($try -lt 4) {
                                        Start-Sleep -Seconds 10
                                        & $press 'Try again'
                                        Start-Sleep -Milliseconds 500
                                    }
                                }
                                throw "${What}: its server was busy four times"
                            }
                            $first = $percent -eq 100 -and $tone -eq 'light'
                            if ($first) {
                                Wait-Until -TimeoutMs 10000 -What 'Add your calendar' -Condition { (& $named 'Paste link').Count -eq 1 -and (& $named 'Paste calendar link').Count -eq 2 } | Out-Null
                                Start-Sleep -Milliseconds 400
                                Save-Region $area.Left $area.Top ($area.Left + [int](930 * $scale)) ($area.Top + [int](390 * $scale)) "$script:prefix-$($set.Shot)-add"
                                $ref = if ($env:GITHUB_HEAD_REF) { $env:GITHUB_HEAD_REF } else { $env:GITHUB_REF_NAME }
                                $raw = "https://raw.githubusercontent.com/$($env:GITHUB_REPOSITORY)/$ref"
                                # A page that isn't a calendar: refused, nothing kept.
                                Set-Clipboard -Value "$raw/CLAUDE.md"
                                & $press 'Paste link'
                                Wait-Until -TimeoutMs 30000 -What 'a page that is not a calendar refused' -Condition {
                                    @(& $texts | Where-Object { $_ -like 'That link did not load*' }).Count -eq 1 -and (& $named 'Try again').Count -eq 1
                                } | Out-Null
                                Assert (-not (Test-Path (Join-Path $script:DataDir 'calendar.json'))) "$script:prefix a refused link is not kept"
                                Save-Region $area.Left $area.Top ($area.Left + [int](930 * $scale)) ($area.Top + [int](390 * $scale)) "$script:prefix-$($set.Shot)-refused"
                                & $press 'Back'
                                Set-Clipboard -Value "$raw/scripts/ci/half-hourly.ics"
                                & $press 'Paste link'
                                & $connected 'the calendar read'
                                Assert (Test-Path (Join-Path $script:DataDir 'calendar.json')) "$script:prefix the link is kept on the PC"
                            } else {
                                Wait-Until -TimeoutMs 30000 -What 'the calendar read at start' -Condition $shown | Out-Null
                            }
                            Move-Pointer ($area.Right - 8) ($area.Bottom - 8)
                            Start-Sleep -Milliseconds 400
                            Save-Region $area.Left $area.Top ($area.Left + [int](930 * $scale)) ($area.Top + [int](390 * $scale)) "$script:prefix-$($set.Shot)"
                            Assert (@(& $texts | Where-Object { $_ -match '^In \d+ min$|^Now$' }).Count -ge 2) "$script:prefix M and L say how long until it starts"
                            if ($first) {
                                # The Island shows it: in this calendar an event
                                # is always within 30 minutes.
                                Wait-Until -TimeoutMs 10000 -What 'the Island showing Next event' -Condition {
                                    $script:islandHwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock Island')
                                    $script:islandHwnd -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($script:islandHwnd) -and
                                        @($Uia::FromHandle($script:islandHwnd).FindAll($Tree::Descendants, [Windows.Automation.Condition]::TrueCondition) |
                                            Where-Object { $_.Current.Name -match '^Next event, Design review, (in \d+ min|now), ' -and $_.Current.ControlType -eq [Windows.Automation.ControlType]::Group }).Count -eq 1
                                } | Out-Null
                                Start-Sleep -Milliseconds 700
                                $island = Get-WindowRect $script:islandHwnd
                                Save-Region $island.Left $island.Top $island.Right $island.Bottom "$script:prefix-island-next-event"
                                Assert-IslandLetters "the Island over the widgets, next event"
                                # Remove forgets the link and the Island closes.
                                & $press 'Next event. Change the calendar link'
                                Wait-Until -TimeoutMs 5000 -What 'the link form' -Condition { (& $named 'Remove').Count -eq 1 } | Out-Null
                                & $press 'Remove'
                                Wait-Until -TimeoutMs 10000 -What 'the calendar removed' -Condition { (& $named 'Paste link').Count -eq 1 } | Out-Null
                                Assert (-not (Test-Path (Join-Path $script:DataDir 'calendar.json'))) "$script:prefix Remove deletes the link"
                                Wait-Until -TimeoutMs 6000 -What 'the Island closing' -Condition { -not [KaleoCi.Native]::IsWindowVisible($script:islandHwnd) } | Out-Null
                                # Pasted again, for the other runs.
                                & $press 'Paste link'
                                & $connected 'the calendar read again'
                            }
                        } elseif ($set.Shot -eq 'n-mic-level') {
                            $texts = { @($root.FindAll($Tree::Descendants, [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name }) }
                            $buttons = { param([string]$Name) @($root.FindAll($Tree::Descendants, (New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, $Name))) | Where-Object { $_.Current.ControlType -eq [Windows.Automation.ControlType]::Button } | Sort-Object { $_.Current.BoundingRectangle.X }) }
                            $click = {
                                param($Element, [string]$What)
                                Assert ($null -ne $Element) "$script:prefix $What"
                                $box = $Element.Current.BoundingRectangle
                                Send-Click ([int]($box.X + $box.Width / 2)) ([int]($box.Y + $box.Height / 2))
                            }
                            $shoot = {
                                param([string]$After)
                                Move-Pointer ($area.Right - 8) ($area.Bottom - 8)
                                Start-Sleep -Milliseconds 500
                                Save-Region $area.Left $area.Top ($area.Left + [int](930 * $scale)) ($area.Top + [int](390 * $scale)) "$script:prefix-$($set.Shot)$After"
                            }
                            $tile = { param([string]$Name) $Uia::FromHandle((Get-DockHwnd)).FindFirst($Tree::Descendants, (New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, $Name))) }
                            # The stand-in writes down each thing it is asked.
                            $asked = Join-Path $env:TEMP 'kaleo-obs-asked.txt'
                            Remove-Item $asked -ErrorAction SilentlyContinue
                            $heard = { @(Get-Content $asked -ErrorAction SilentlyContinue) }
                            $count = { param([string]$Line) @((& $heard) | Where-Object { $_ -eq $Line }).Count }
                            $obs = Start-Process node -PassThru -WindowStyle Hidden -ArgumentList @("`"$(Join-Path $PSScriptRoot 'obs-stand-in.mjs')`"", '4455', 'kaleocheck', "`"$asked`"")
                            try {
                                Wait-Until -TimeoutMs 15000 -What 'the stand-in for OBS' -Condition { (& $count 'open') -eq 1 } | Out-Null
                                Wait-Until -TimeoutMs 10000 -What 'Set up OBS in all three' -Condition { (& $buttons 'Set up OBS').Count -eq 3 } | Out-Null
                                Assert ((& $heard).Count -eq 1) "$script:prefix nothing is asked of OBS before it is set up"
                                & $shoot '-connect'
                                & $click (& $buttons 'Set up OBS' | Select-Object -Last 1) "L's Set up OBS"
                                Wait-Until -TimeoutMs 5000 -What 'the password field' -Condition { @((& $texts) | Where-Object { $_ -eq 'WebSocket server password' }).Count -eq 1 } | Out-Null
                                Start-Sleep -Milliseconds 400
                                Send-Text 'kaleocheck'
                                # Enter.
                                Send-Keys ([byte[]](0x0D))
                                Wait-Until -TimeoutMs 15000 -What 'the levels from OBS' -Condition {
                                    $all = & $texts
                                    @($all | Where-Object { $_ -eq '-20 dB' }).Count -ge 1 -and @($all | Where-Object { $_ -eq '-28 dB' }).Count -ge 1 -and
                                        @($all | Where-Object { $_ -eq '-12' }).Count -eq 2 -and $null -ne (& $tile 'Mic level, -12 dB')
                                } | Out-Null
                                Assert ((& $count 'levels asked for') -eq 1) "$script:prefix three widgets and the tile share one reading of the levels"
                                & $shoot ''
                                Save-Dock 'n-mic-level-dock' 24
                                # M's switch mutes the mic in OBS. The widget
                                # shows what OBS then says.
                                $switch = { $root.FindFirst($Tree::Descendants, (New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, 'Studio mic in OBS'))) }
                                & $click (& $switch) "M's mute switch"
                                Wait-Until -TimeoutMs 5000 -What 'the mic muted' -Condition { @((& $texts) | Where-Object { $_ -eq 'Mic, muted' }).Count -ge 1 -and $null -ne (& $tile 'Mic level, Muted') } | Out-Null
                                & $shoot '-muted'
                                & $click (& $switch) "M's mute switch"
                                Wait-Until -TimeoutMs 5000 -What 'the mic heard again' -Condition { $null -ne (& $tile 'Mic level, -12 dB') } | Out-Null
                                $wrote = @((& $heard) | Where-Object { $_ -notmatch '^Get|^open$|^levels ' })
                                Assert (($wrote -join ', ') -eq 'SetInputMute, SetInputMute') "$script:prefix OBS was told nothing but the two presses ($($wrote -join ', '))"
                                & $click (& $buttons 'Studio mic. Your OBS setup' | Select-Object -First 1) "M's heading"
                                Wait-Until -TimeoutMs 5000 -What 'Disconnect' -Condition { (& $buttons 'Disconnect').Count -eq 1 } | Out-Null
                                & $click (& $buttons 'Disconnect' | Select-Object -First 1) 'Disconnect'
                                Wait-Until -TimeoutMs 10000 -What 'OBS forgotten' -Condition { (& $buttons 'Set up OBS').Count -eq 3 -and (& $count 'levels let go of') -eq 1 } | Out-Null
                            } finally {
                                Stop-Process -Id $obs.Id -Force -ErrorAction SilentlyContinue
                                Write-Host "  the stand-in for OBS was asked: $(((& $heard) | Group-Object | ForEach-Object { "$($_.Name) x$($_.Count)" }) -join ', ')"
                            }
                        } elseif ($set.Shot -eq 'o-notifications') {
                            $consent = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\userNotificationListener'
                            $consentWas = (Get-ItemProperty $consent -ErrorAction SilentlyContinue).Value
                            $texts = { @($root.FindAll($Tree::Descendants, [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name }) }
                            $times = { param([string]$Text) @((& $texts) | Where-Object { $_ -ceq $Text }).Count }
                            # A row's name: the app, the title, the time and the text.
                            $rows = { param([string]$Part) @((& $texts) | Where-Object { $_ -cmatch ", $([regex]::Escape($Part))(, |$)" }).Count }
                            $tile = { param([string]$Name) $Uia::FromHandle((Get-DockHwnd)).FindFirst($Tree::Descendants, (New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, $Name))) }
                            $shoot = {
                                param([string]$After)
                                Move-Pointer ($area.Right - 8) ($area.Bottom - 8)
                                Start-Sleep -Milliseconds 500
                                Save-Region $area.Left $area.Top ($area.Left + [int](930 * $scale)) ($area.Top + [int](390 * $scale)) "$script:prefix-$($set.Shot)$After"
                                Save-Dock "$($set.Shot)-dock$After" 24
                            }
                            # Windows PowerShell has the notifications' types.
                            # Answers how many of its own wait in Windows' list.
                            $windows = {
                                param([string]$Do)
                                $code = @"
[void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]
[void][Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime]
`$app = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'
function Post([string]`$Title, [string]`$Text) {
    `$xml = New-Object Windows.Data.Xml.Dom.XmlDocument
    `$xml.LoadXml("<toast><visual><binding template='ToastGeneric'><text>`$Title</text><text>`$Text</text></binding></visual></toast>")
    [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier(`$app).Show((New-Object Windows.UI.Notifications.ToastNotification `$xml))
    Start-Sleep -Milliseconds 700
}
$Do
@([Windows.UI.Notifications.ToastNotificationManager]::History.GetHistory(`$app)).Count
"@
                                $said = @(powershell.exe -NoProfile -EncodedCommand ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($code))) 2>&1)
                                $left = 0
                                if (-not [int]::TryParse("$($said | Select-Object -Last 1)", [ref]$left)) { throw "Windows' notifications: $($said -join ' ')" }
                                $left
                            }
                            $clear = "[Windows.UI.Notifications.ToastNotificationManager]::History.Clear(`$app)"
                            $access = {
                                param([string]$Value)
                                if (-not (Test-Path $consent)) { New-Item -Force $consent | Out-Null }
                                Set-ItemProperty $consent Value $Value
                            }
                            # A window over everything, then away again: the
                            # widgets read Windows as they come back into sight.
                            $coverUp = {
                                $from = Get-LogLength
                                $cover = Start-Process pwsh -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-Sta', '-File', "`"$(Join-Path $PSScriptRoot 'over-all.ps1')`"", '-Look', 'opaque'
                                try {
                                    Wait-Until -TimeoutMs 30000 -What 'the widgets covered' -Condition { (Read-LogSince $from) -match 'widgets: page why=.* resting=true' } | Out-Null
                                } finally {
                                    $cover | Stop-Process -Force -ErrorAction SilentlyContinue
                                    $cover.WaitForExit(5000) | Out-Null
                                }
                                Wait-Until -TimeoutMs 15000 -What 'the widgets in sight again' -Condition { (Read-LogSince $from) -match 'widgets: page why=.* resting=false' } | Out-Null
                            }
                            # Windows' notification platform has been down on
                            # the runner before. The widget can't be judged on
                            # that, so the output says so.
                            $down = ''
                            try { [void](& $windows $clear) } catch {
                                if ("$_" -notmatch 'notification platform is unavailable') { throw }
                                $down = "$_"
                            }
                            try {
                                & $access 'Deny'
                                & $coverUp
                                Wait-Until -TimeoutMs 10000 -What 'access off in all three' -Condition {
                                    (& $times 'Windows notifications show here once access is on.') -eq 3 -and $null -ne (& $tile 'Notifications, access is off. Open notification settings')
                                } | Out-Null
                                & $shoot '-off'
                                if ($down) {
                                    Write-NotJudged "$script:prefix Notifications with access on. $down"
                                } else {
                                    & $access 'Allow'
                                    Assert ((& $windows "Post 'Weekly review' 'Reminder for Sunday 10:00'; Post 'Daniel Okoye' 'Are we still on for tonight?'") -eq 2) "$script:prefix Windows holds the two test notifications"
                                    & $coverUp
                                    # Whatever else Windows held is counted too.
                                    Wait-Until -TimeoutMs 10000 -What 'the two in M and L' -Condition { (& $rows 'Daniel Okoye') -eq 2 -and (& $rows 'Reminder for Sunday 10:00') -eq 2 } | Out-Null
                                    $chip = (& $texts) | Where-Object { $_ -match '^(\d+) new$' } | Select-Object -First 1
                                    Assert ($null -ne $chip) "$script:prefix M and L say how many are new"
                                    $count = [int]($chip -replace '\D')
                                    Wait-Until -TimeoutMs 5000 -What "$count in the dock" -Condition { $null -ne (& $tile "Notifications, $count new. Look again") } | Out-Null
                                    Start-Sleep -Seconds 6
                                    & $shoot ''
                                    # It is no live mirror: a new one waits.
                                    [void](& $windows "Post 'Parcel desk' 'Your parcel is out for delivery'")
                                    Start-Sleep -Seconds 3
                                    Assert ((& $rows 'Parcel desk') -eq 0 -and $null -ne (& $tile "Notifications, $count new. Look again")) "$script:prefix a notification that arrives isn't read by itself"
                                    $press = (& $tile "Notifications, $count new. Look again").Current.BoundingRectangle
                                    Send-Click ([int]($press.X + $press.Width / 2)) ([int]($press.Y + $press.Height / 2))
                                    Wait-Until -TimeoutMs 10000 -What 'the third after a press on the tile' -Condition { (& $rows 'Parcel desk') -eq 2 -and $null -ne (& $tile "Notifications, $($count + 1) new. Look again") } | Out-Null
                                    $button = $root.FindFirst($Tree::Descendants, (New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, 'Clear all notifications, in Windows too')))
                                    Assert ($null -ne $button) "$script:prefix L has Clear all"
                                    $box = $button.Current.BoundingRectangle
                                    Send-Click ([int]($box.X + $box.Width / 2)) ([int]($box.Y + $box.Height / 2))
                                    Wait-Until -TimeoutMs 15000 -What 'none left' -Condition { (& $times 'No new notifications.') -eq 2 -and $null -ne (& $tile 'Notifications, 0 new. Look again') } | Out-Null
                                    Assert ((& $windows '') -eq 0) "$script:prefix Clear all cleared them in Windows too"
                                    & $shoot '-none'
                                    Assert (-not ((Read-LogSince $logAt) -match 'Okoye|Weekly review|Parcel desk|out for delivery')) "$script:prefix nothing a notification says is in the log"
                                }
                            } finally {
                                if ($null -eq $consentWas) { Remove-ItemProperty $consent Value -ErrorAction SilentlyContinue } else { Set-ItemProperty $consent Value $consentWas }
                                if (-not $down) { [void](& $windows $clear) }
                            }
                        } elseif ($set.Shot -eq 'k-weather') {
                            $named = { param([string]$Name) @($root.FindAll($Tree::Descendants, (New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, $Name)))) }
                            # Live from MET Norway. Light 100% then moves M
                            # to Nairobi, and S and L go with it.
                            Wait-Until -TimeoutMs 30000 -What 'MET Norway read in all three' -Condition {
                                $texts = $root.FindAll($Tree::Descendants, [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name }
                                (& $named 'Weather: MET Norway').Count -eq 1 -and @($texts | Where-Object { $_ -match ('^-?\d+' + [char]0x00B0 + '$') }).Count -ge 10
                            } | Out-Null
                            Move-Pointer ($area.Right - 8) ($area.Bottom - 8)
                            Start-Sleep -Milliseconds 600
                            Save-Region $area.Left $area.Top ($area.Left + [int](930 * $scale)) ($area.Top + [int](390 * $scale)) "$script:prefix-$($set.Shot)"
                            if ($percent -eq 100 -and $tone -eq 'light') {
                                $place = & $named 'New York. Choose another city' | Sort-Object { $_.Current.BoundingRectangle.X } | Select-Object -Index 1
                                Assert ($null -ne $place) "$script:prefix M's city button (New York)"
                                $box = $place.Current.BoundingRectangle
                                Send-Click ([int]($box.X + $box.Width / 2)) ([int]($box.Y + $box.Height / 2))
                                Wait-Until -TimeoutMs 5000 -What 'the city search' -Condition { (& $named 'Search for a city').Count -eq 1 } | Out-Null
                                Send-Text 'nairo'
                                Wait-Until -TimeoutMs 5000 -What 'Nairobi found' -Condition { (& $named 'Nairobi, Kenya').Count -ge 1 } | Out-Null
                                Move-Pointer ($area.Right - 8) ($area.Bottom - 8)
                                Start-Sleep -Milliseconds 300
                                Save-Region $area.Left $area.Top ($area.Left + [int](930 * $scale)) ($area.Top + [int](390 * $scale)) "$script:prefix-$($set.Shot)-search"
                                $pick = & $named 'Nairobi, Kenya' | Select-Object -First 1
                                $box = $pick.Current.BoundingRectangle
                                Send-Click ([int]($box.X + $box.Width / 2)) ([int]($box.Y + $box.Height / 2))
                                Wait-Until -TimeoutMs 30000 -What 'Nairobi in all three' -Condition { (& $named 'Nairobi. Choose another city').Count -eq 3 } | Out-Null
                                Move-Pointer ($area.Right - 8) ($area.Bottom - 8)
                                Start-Sleep -Milliseconds 600
                                Save-Region $area.Left $area.Top ($area.Left + [int](930 * $scale)) ($area.Top + [int](390 * $scale)) "$script:prefix-$($set.Shot)-nairobi"
                            }
                        } elseif ($set.Shot -eq 'g-stopwatch') {
                            $press = {
                                param([string]$Name)
                                $all = @($root.FindAll($Tree::Descendants, (New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, $Name))))
                                Assert ($all.Count -ge 1) "$script:prefix a $Name button"
                                $all
                            }
                            # A stopwatch is kept across restarts: the run
                            # before this one left these running. Pause and
                            # reset them first.
                            $named = { param([string]$Name) @($root.FindAll($Tree::Descendants, (New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, $Name)))) }
                            # The page builds Narrator's tree once someone asks
                            # for it: the first look may find nothing, and then
                            # nothing would be pressed.
                            Wait-Until -TimeoutMs 10000 -What 'the three stopwatches in the tree' -Condition {
                                (& $named 'Stopwatch widget').Count -eq 3 -and (& $named 'Pause').Count + (& $named 'Start').Count -eq 3
                            } | Out-Null
                            foreach ($name in 'Pause', 'Reset') {
                                foreach ($button in (& $named $name)) {
                                    if (-not $button.Current.IsEnabled) { continue }
                                    $box = $button.Current.BoundingRectangle
                                    Send-Click ([int]($box.X + $box.Width / 2)) ([int]($box.Y + $box.Height / 2))
                                    Start-Sleep -Milliseconds 300
                                }
                            }
                            Wait-Until -TimeoutMs 5000 -What 'three stopwatches at zero' -Condition { (& $named '00:00.0').Count -eq 3 } | Out-Null
                            foreach ($button in (& $press 'Start')) {
                                $box = $button.Current.BoundingRectangle
                                Send-Click ([int]($box.X + $box.Width / 2)) ([int]($box.Y + $box.Height / 2))
                                Start-Sleep -Milliseconds 300
                            }
                            # L's Lap is the one furthest right; laps of
                            # different lengths, so fastest and slowest differ.
                            foreach ($wait in 900, 1500, 600) {
                                Start-Sleep -Milliseconds $wait
                                $lapButton = & $press 'Lap' | Sort-Object { $_.Current.BoundingRectangle.X } | Select-Object -Last 1
                                $box = $lapButton.Current.BoundingRectangle
                                Send-Click ([int]($box.X + $box.Width / 2)) ([int]($box.Y + $box.Height / 2))
                            }
                            Wait-Until -TimeoutMs 10000 -What 'the stopwatches running' -Condition {
                                $texts = $root.FindAll($Tree::Descendants, [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name }
                                @($texts | Where-Object { $_ -match '^\d\d:\d\d\.\d$' }).Count -eq 3 -and @($texts | Where-Object { $_ -match '^Lap \d+, [\d:.]+, fastest$' }).Count -eq 1 -and @($texts | Where-Object { $_ -match '^Lap \d+, [\d:.]+, slowest$' }).Count -eq 1
                            } | Out-Null
                            Move-Pointer ($area.Right - 8) ($area.Bottom - 8)
                            Start-Sleep -Milliseconds 300
                            Save-Region $area.Left $area.Top ($area.Left + [int](930 * $scale)) ($area.Top + [int](390 * $scale)) "$script:prefix-$($set.Shot)"
                        } elseif ($set.PSObject.Properties['Sample']) {
                            # The sample's charge at S, M and L, and L's
                            # battery saver switch, before the shot.
                            $charge = '^' + ($set.Sample | ConvertFrom-Json).percent + '%$'
                            Wait-Until -TimeoutMs 10000 -What 'the battery sample' -Condition {
                                $texts = $root.FindAll($Tree::Descendants, [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name }
                                @($texts | Where-Object { $_ -match $charge }).Count -ge 3 -and @($texts | Where-Object { $_ -eq 'Battery saver, in Windows Settings' }).Count -ge 1
                            } | Out-Null
                            Save-Region $area.Left $area.Top ($area.Left + [int](930 * $scale)) ($area.Top + [int](390 * $scale)) "$script:prefix-$($set.Shot)"
                        } else {
                            # The system widgets read the PC before the shot:
                            # Memory M and L and the three CPU widgets each show
                            # a share ("61%", "24%"), and Memory L lists the apps
                            # using the most.
                            try {
                                Wait-Until -TimeoutMs 10000 -What 'a memory reading' -Condition {
                                    $script:texts = @($root.FindAll($Tree::Descendants, [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name } | Where-Object { $_ })
                                    @($script:texts | Where-Object { $_ -match '^\d{1,3}%$' }).Count -ge 5 -and @($script:texts | Where-Object { $_ -match '\d (GB|MB)$' }).Count -ge 3
                                } | Out-Null
                            } catch {
                                # What Narrator saw and what the widgets said, so
                                # the cause shows in the job's own output.
                                Write-Host "  Narrator saw: $(($script:texts | Select-Object -First 40) -join ' | ')"
                                (Read-LogSince $logAt) -split "`n" | Where-Object { $_ -match 'widgets' } | Select-Object -Last 15 | ForEach-Object { Write-Host "    log | $_" }
                                throw
                            }
                            $none = $root.FindAll($Tree::Descendants, (New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, 'This PC has no battery.')))
                            Assert ($none.Count -eq 1) "$script:prefix the Battery widget says the runner has no battery ($($none.Count))"
                            Save-Region $area.Left $area.Top ($area.Left + [int](1300 * $scale)) ($area.Top + [int](590 * $scale)) "$script:prefix-$($set.Shot)"
                        }
                        # The page builds Narrator's tree once someone asks for it,
                        # and says nothing until then: the first question may come
                        # too early, so it is asked again for a while.
                        foreach ($name in $set.Names) {
                            $asked = [Diagnostics.Stopwatch]::StartNew()
                            do {
                                $found = $root.FindAll($Tree::Descendants, (New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, $name)))
                                if ($found.Count -eq 3) { break }
                                Start-Sleep -Milliseconds 200
                            } while ($asked.ElapsedMilliseconds -lt 10000)
                            Assert ($found.Count -eq 3) "$script:prefix Narrator finds three named $name ($($found.Count))"
                        }

                        if ($tone -eq 'light' -and $set.Shot -eq 'a') {
                            $away = & $at 1360 200
                            Assert ((Get-WindowAtPoint $away.X $away.Y) -ne $hwnd) "$script:prefix a click away from the widgets reaches the desktop"
                            $dateM = & $at 376 106
                            Assert ((Get-WindowAtPoint $dateM.X $dateM.Y) -eq $hwnd) "$script:prefix a click on a widget reaches the widget"
                            $notepad = Start-Process notepad -PassThru
                            Wait-Until -TimeoutMs 10000 -What 'Notepad' -Condition { $notepad.Refresh(); $notepad.MainWindowHandle -ne [IntPtr]::Zero } | Out-Null
                            $over = $notepad.MainWindowHandle
                            [void][KaleoCi.Native]::MoveWindow($over, $dateM.X - [int](150 * $scale), $dateM.Y - [int](100 * $scale), [int](300 * $scale), [int](200 * $scale), $true)
                            Start-Sleep -Milliseconds 600
                            Assert ((Get-WindowAtPoint $dateM.X $dateM.Y) -eq $over) "$script:prefix an app window over a widget is in front of it"
                            $clockL = & $at 1096 196
                            Send-Click $clockL.X $clockL.Y
                            Start-Sleep -Milliseconds 600
                            Assert ((Get-WindowAtPoint $dateM.X $dateM.Y) -eq $over) "$script:prefix a click on another widget leaves the app window in front"
                            Save-Region $area.Left $area.Top ($area.Left + [int](1480 * $scale)) ($area.Top + [int](760 * $scale)) "$script:prefix-b-under-a-window"
                        }
                    } catch {
                        Assert $false "$script:prefix $($set.Shot): $($_.Exception.Message)"
                        # What Narrator saw in the widgets window and what the
                        # dock logged about widgets, so the job's own output
                        # says whether the widget or the check is wrong.
                        try {
                            if ($script:widgetsHwnd -and $script:widgetsHwnd -ne [IntPtr]::Zero) {
                                $seen = @($Uia::FromHandle($script:widgetsHwnd).FindAll($Tree::Descendants, [Windows.Automation.Condition]::TrueCondition) |
                                    ForEach-Object { $_.Current.Name } | Where-Object { $_ })
                                Write-Host "  Narrator saw ($($seen.Count)): $(($seen | Select-Object -First 80) -join ' | ')"
                            }
                        } catch { Write-Host "  Narrator saw: could not read the widgets window ($($_.Exception.Message))" }
                        (Read-LogSince $logAt) -split "`n" | Where-Object { $_ -match 'widget|weather|calendar|media|stopwatch|recycle bin|tiles|notifications' } |
                            Select-Object -Last 20 | ForEach-Object { Write-Host "    log | $($_.Trim())" }
                    } finally {
                        # Whatever the rest of the clean-up runs into, the
                        # dock is quit, so nothing after this set is lost.
                        try {
                            if ($notepad) { $notepad | Stop-Process -Force -ErrorAction SilentlyContinue }
                            Move-Pointer 0 0
                        } catch {
                            Assert $false "$script:prefix $($set.Shot): clean-up: $($_.Exception.Message)"
                        } finally {
                            $awakeWas = $set.Shot -eq 'f-keep-awake' -and (Test-AwakeRequest)
                            Stop-Dock $exe $run.Process
                        }
                        if ($set.Shot -eq 'f-keep-awake') { Assert-AwakeRequestEnds $awakeWas $run.Process }
                    }
                }
            }
        }
    } finally {
        Set-Content -Path $file -Value $was -Encoding utf8NoBOM -NoNewline
        Remove-Item (Join-Path $script:DataDir 'calendar.json') -ErrorAction SilentlyContinue
        Set-DisplayScale 100
    }
}

# --- Control Center ----------------------------------------------------------

function New-ControlSample([object]$Wifi, [object]$Bluetooth, [object]$Brightness, [bool]$Saver, [object]$MicMuted) {
    @{
        wifi = $Wifi
        bluetooth = $Bluetooth
        brightness = $Brightness
        batterySaver = $Saver
        minutesLeft = 310
        minutesToFull = $null
        micMuted = $MicMuted
        outputs = @(
            @{ id = 'speakers'; name = 'Realtek Speakers'; headphones = $false; default = $true }
            @{ id = 'buds'; name = 'Aura Buds Pro'; headphones = $true; default = $false }
        )
    } | ConvertTo-Json -Compress -Depth 4
}

# KD-602: down to its sign, without the slider, a click on the sound's tile
# opens Control Center, as on the tiles beside it. It used to mute the PC.
# So the tile is on a long edge with more pins than fit, and on a side edge.
# The mute itself can't be judged here: the runner has no sound, and the
# bench build's tray sample shows the same tile whatever is asked for.
function Test-SoundSign {
    if (-not $BenchDir) { Write-NotJudged 'sound-sign (KD-602) no bench build given'; return }
    $bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
    $file = Join-Path $script:DataDir 'settings.json'
    $was = Get-Content $file -Raw
    $edges = [ordered]@{ bottom = 40; left = 4 }
    try {
        Set-Tone 'light'
        Set-DisplayScale 100
        foreach ($edge in $edges.Keys) {
            $script:prefix = "100-light-sound-sign-$edge"
            Write-Host "== The sound's sign alone, $edge edge"
            $pins = @(1..$edges[$edge] | ForEach-Object {
                    $name = 'Pin{0:00}' -f $_
                    $exe = Join-Path $work "$name.exe"
                    Copy-Item (Join-Path $env:SystemRoot 'System32\notepad.exe') $exe -Force
                    @{ name = $name; identity = @{ exe = $exe }; launch = @{ kind = 'exe'; path = $exe } }
                })
            $settings = $was | ConvertFrom-Json
            $settings.apps | Add-Member -NotePropertyName pinned -NotePropertyValue $pins -Force
            $settings.apps | Add-Member -NotePropertyName importedTaskbarPins -NotePropertyValue $true -Force
            $settings.dock | Add-Member -NotePropertyName edge -NotePropertyValue $edge -Force
            Set-Content -Path $file -Value ($settings | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM
            $env:KALEO_TRAY_SAMPLE = New-TraySample 82 $false $false @{ state = 'connected'; name = 'Home'; bars = 4 } 64 $false $false 'en-GB' $false
            $env:KALEO_CONTROL_SAMPLE = New-ControlSample 'on' 'on' 90 $false $false
            $at = Get-LogLength
            $run = Start-Dock $bench 'renderer-limit'
            Remove-Item Env:\KALEO_TRAY_SAMPLE, Env:\KALEO_CONTROL_SAMPLE -ErrorAction SilentlyContinue
            try {
                Wait-Until -TimeoutMs 10000 -What 'tray ready' -Condition { (Read-LogSince $at) -match 'tray: showing the sample' } | Out-Null
                Wait-Until -TimeoutMs 10000 -What 'panels ready' -Condition { (Read-LogSince $at) -match 'panels ready' } | Out-Null
                [void](Wait-Button '^Pin01, ')
                Move-Pointer 0 0
                Start-Sleep -Milliseconds 600
                Save-Dock 'a-rest'
                $tile = Wait-Button '^(Mute speakers|Speakers, \d+%)$' 5000
                $name = $tile.Current.Name
                Assert ($name -eq 'Speakers, 64%') "$script:prefix the sign says what it shows, not that a click mutes ('$name')"
                $c = Get-Centre $tile

                $since = Get-LogLength
                Send-Click $c.X $c.Y
                $opened = $false
                try {
                    Wait-Until -TimeoutMs 5000 -What 'the panel' -Condition { ((Read-LogSince $since) -match 'panels: opened') -and (Test-PanelShown) } | Out-Null
                    $opened = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock Control Center') -eq (Get-PanelHwnd)
                } catch { Write-Host "  $($_.Exception.Message)" }
                Assert $opened "$script:prefix a click on the sign opens Control Center (KD-602)"
                if ($opened) {
                    Move-Pointer 0 0
                    Start-Sleep -Milliseconds 400
                    Save-Dock 'b-open'
                    Save-Popup (Get-PanelHwnd) 'c-panel'
                    $since = Get-LogLength
                    Send-Click $c.X $c.Y
                    Wait-Until -TimeoutMs 3000 -What 'closed by its tile' -Condition { ((Read-LogSince $since) -match 'panels: closed') -and -not [KaleoCi.Native]::IsWindowVisible((Get-PanelHwnd)) } | Out-Null
                    Assert $true "$script:prefix a second click on the sign closes it"
                }

                # The middle button is the mute's: it opens nothing.
                $since = Get-LogLength
                Move-Pointer $c.X $c.Y
                Start-Sleep -Milliseconds 150
                [KaleoCi.Native]::mouse_event(0x0020, 0, 0, 0, [UIntPtr]::Zero) # MIDDLEDOWN
                [KaleoCi.Native]::mouse_event(0x0040, 0, 0, 0, [UIntPtr]::Zero) # MIDDLEUP
                Start-Sleep -Milliseconds 1000
                Assert (-not ((Read-LogSince $since) -match 'panels: opened')) "$script:prefix a middle click on the sign opens no panel"
                Write-NotJudged "$script:prefix whether the left click leaves the mute alone and the middle click changes it (KD-602): no sound here, and the sample's tile never changes. For a real PC with sound"
            } catch {
                Assert $false "$script:prefix $($_.Exception.Message)"
                Get-DockButtons | ForEach-Object { Write-Host "  button: $($_.Current.Name)" }
                (Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'tray|panels|WARN' } | Select-Object -Last 12 | ForEach-Object { Write-Host "  log | $($_.Trim())" }
            } finally {
                Move-Pointer 0 0
                Stop-Dock $bench $run.Process
            }
        }
    } finally {
        Set-Content -Path $file -Value $was -Encoding utf8NoBOM -NoNewline
    }
}

# The Control Center (Figma 882:43423) from the bench build's samples: a
# click on a tile opens it above that tile, the tile shows Panel = Open, a
# second click on the tile closes it, and so does Esc. Shot in both tones
# and at 125%, then solid with transparency effects off. The clock's
# flyout (Figma 882:43448) opens the same way from the clock, 320 wide.
function Test-ControlCenter {
    if (-not $BenchDir) { Write-Host '== Control Center: no bench build given, skipped'; return }
    $bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
    $cases = @(
        @{ Shot = 'a-wifi-on'; Tone = 'light'; Scale = 100; Tile = '^Wi-Fi, '; Tray = (New-TraySample 82 $false $false @{ state = 'connected'; name = 'Home'; bars = 4 } 64 $false $false 'en-GB' $false); Control = (New-ControlSample 'on' 'on' 90 $false $false) }
        @{ Shot = 'a-wifi-on'; Tone = 'dark'; Scale = 100; Tile = '^Wi-Fi, '; Tray = (New-TraySample 82 $false $false @{ state = 'connected'; name = 'Home'; bars = 4 } 64 $false $false 'en-GB' $false); Control = (New-ControlSample 'on' 'on' 90 $false $false) }
        @{ Shot = 'a-wifi-on'; Tone = 'light'; Scale = $Zoom; Tile = '^Wi-Fi, '; Tray = (New-TraySample 82 $false $false @{ state = 'connected'; name = 'Home'; bars = 4 } 64 $false $false 'en-GB' $false); Control = (New-ControlSample 'on' 'on' 90 $false $false) }
        @{ Shot = 'b-mixed-from-battery'; Tone = 'light'; Scale = 100; Tile = '^Battery '; Tray = (New-TraySample 18 $true $true @{ state = 'off' } 40 $true $false 'en-GB' $false); Control = (New-ControlSample 'off' 'off' 40 $true $true) }
        @{ Shot = 'c-ethernet-desktop'; Tone = 'dark'; Scale = 100; Tile = '^Ethernet, '; Tray = ((@{ battery = $null; wifi = @{ state = 'wired'; link = 'internet' }; sound = @{ volume = 64; muted = $false; headphones = $false }; clock = @{ locale = 'en-GB'; hour12 = $false; seconds = $false } }) | ConvertTo-Json -Compress -Depth 4); Control = (New-ControlSample $null $null $null $false $null) }
        @{ Shot = 'e-clock'; Tone = 'light'; Scale = 100; Width = 320; Title = 'Kaleo Dock clock'; Tile = '^\d{1,2}:\d{2}, '; Tray = (New-TraySample 82 $false $false @{ state = 'connected'; name = 'Home'; bars = 4 } 64 $false $false 'en-GB' $false); Control = (New-ControlSample 'on' 'on' 90 $false $false) }
        @{ Shot = 'e-clock'; Tone = 'dark'; Scale = 100; Width = 320; Title = 'Kaleo Dock clock'; Tile = '^\d{1,2}:\d{2}, '; Tray = (New-TraySample 82 $false $false @{ state = 'connected'; name = 'Home'; bars = 4 } 64 $false $false 'en-GB' $false); Control = (New-ControlSample 'on' 'on' 90 $false $false) }
        @{ Shot = 'e-clock'; Tone = 'light'; Scale = $Zoom; Width = 320; Title = 'Kaleo Dock clock'; Tile = '^\d{1,2}:\d{2}, '; Tray = (New-TraySample 82 $false $false @{ state = 'connected'; name = 'Home'; bars = 4 } 64 $false $false 'en-GB' $false); Control = (New-ControlSample 'on' 'on' 90 $false $false) }
    )
    foreach ($case in $cases) {
        $width = if ($case.Width) { $case.Width } else { 360 }
        $title = if ($case.Title) { $case.Title } else { 'Kaleo Dock Control Center' }
        Set-Tone $case.Tone
        Set-DisplayScale $case.Scale
        $script:prefix = "$($case.Scale)-$($case.Tone)-control"
        Write-Host "== Control Center $($case.Shot) at $($case.Scale)%, $($case.Tone)"
        $env:KALEO_TRAY_SAMPLE = $case.Tray
        $env:KALEO_CONTROL_SAMPLE = $case.Control
        $at = Get-LogLength
        $run = Start-Dock $bench 'renderer-limit'
        Remove-Item Env:\KALEO_TRAY_SAMPLE, Env:\KALEO_CONTROL_SAMPLE -ErrorAction SilentlyContinue
        try {
            Wait-Until -TimeoutMs 10000 -What 'tray ready' -Condition { (Read-LogSince $at) -match 'tray: showing the sample' } | Out-Null
            # The popups' window is made a moment after the dock shows.
            Wait-Until -TimeoutMs 10000 -What 'panels ready' -Condition { (Read-LogSince $at) -match 'panels ready' } | Out-Null
            $tile = Wait-Button $case.Tile 5000
            Assert ($null -ne $tile) "$script:prefix $($case.Shot): a tile reads $($case.Tile)"
            $c = Get-Centre $tile
            # The glass's top, with the pointer away: on the dock, the
            # window's room for magnified icons shows too.
            Move-Pointer 0 0
            Start-Sleep -Milliseconds 300
            $glassTop = (Get-DockWindowRect).Top
            $since = Get-LogLength
            Send-Click $c.X $c.Y
            Wait-Until -TimeoutMs 5000 -What 'the panel' -Condition { ((Read-LogSince $since) -match 'panels: opened') -and (Test-PanelShown) } | Out-Null
            $hwnd = Get-PanelHwnd
            Assert ($hwnd -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($hwnd)) "$script:prefix $($case.Shot): the panel is on screen"
            if (-not $case.Title) {
                Assert ((Read-LogSince $at) -match 'control: showing the sample') "$script:prefix $($case.Shot): the panel reads the sample"
            }
            $p = Get-WindowRect $hwnd
            $gap = Get-FlyoutGap ($case.Scale / 100)
            Assert ([math]::Abs($p.Bottom - ($glassTop - $gap)) -le 1) "$script:prefix $($case.Shot): the panel ends the flyout gap above the dock ($($p.Bottom), glass top $glassTop, gap $gap)"
            Assert ([math]::Abs((($p.Right - $p.Left) / ($case.Scale / 100)) - $width) -le 2) "$script:prefix $($case.Shot): the panel is $width wide ($($p.Right - $p.Left) px)"
            Assert ([KaleoCi.Native]::FindWindowW([NullString]::Value, $title) -eq $hwnd) "$script:prefix $($case.Shot): the window is named $title"
            Move-Pointer 0 0
            Start-Sleep -Milliseconds 400
            Save-Popup $hwnd $case.Shot
            Save-Tray "$($case.Shot)-tile-open" ($case.Scale / 100)

            # The same tile again closes it.
            $since = Get-LogLength
            Send-Click $c.X $c.Y
            # It fades out, then the window goes.
            Wait-Until -TimeoutMs 3000 -What 'closed by its tile' -Condition { ((Read-LogSince $since) -match 'panels: closed') -and -not [KaleoCi.Native]::IsWindowVisible((Get-PanelHwnd)) } | Out-Null
            Assert (-not [KaleoCi.Native]::IsWindowVisible((Get-PanelHwnd))) "$script:prefix $($case.Shot): a second click on the tile closes it"
            if ($case.Shot -ne 'a-wifi-on' -or $case.Scale -ne 100) { continue }

            # Open again, then Esc closes it.
            $since = Get-LogLength
            Send-Click $c.X $c.Y
            Wait-Until -TimeoutMs 5000 -What 'open again' -Condition { ((Read-LogSince $since) -match 'panels: opened') -and (Test-PanelShown) } | Out-Null
            $since = Get-LogLength
            Send-Keys ([byte[]](0x1B))
            Wait-Until -TimeoutMs 3000 -What 'closed by Esc' -Condition { ((Read-LogSince $since) -match 'panels: closed') -and -not [KaleoCi.Native]::IsWindowVisible((Get-PanelHwnd)) } | Out-Null

            # Solid, with transparency effects off.
            if ($case.Tone -eq 'light') {
                $since = Get-LogLength
                Set-Transparency $false
                Wait-Until -TimeoutMs 5000 -What 'transparency effects off' -Condition { (Read-LogSince $since) -match 'transparency effects changed: off' } | Out-Null
                $since = Get-LogLength
                Send-Click $c.X $c.Y
                Wait-Until -TimeoutMs 5000 -What 'open solid' -Condition { ((Read-LogSince $since) -match 'panels: opened') -and (Test-PanelShown) } | Out-Null
                Move-Pointer 0 0
                Start-Sleep -Milliseconds 400
                Save-Popup (Get-PanelHwnd) 'd-solid'
                Send-Keys ([byte[]](0x1B))
                Set-Transparency $true
            }
        } catch {
            Assert $false "$script:prefix $($case.Shot): $($_.Exception.Message)"
            (Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'panel|control|tray' } | Select-Object -Last 12 | ForEach-Object { Write-Host "  log | $($_.Trim())" }
        } finally {
            Set-Transparency $true
            Move-Pointer 0 0
            Stop-Dock $bench $run.Process
        }
    }
    Set-DisplayScale 100
}

# --- Hidden icons ----------------------------------------------------------

# The Hidden icons flyout (462:27334, 834:40816) with a real icon in it:
# tray-test-app.ps1 adds one, which is turned on in Windows the way a
# person does in Settings (IsPromoted on its record, put back after) and
# put in Kaleo's own hidden list in settings.json, by program, before the
# dock starts. The chevron then opens the flyout, over both wallpapers at
# 100% and 125%.
# The license window (Figma 640:46671): the trial from the dock's menu,
# a key the site can't check (this build has no public key, so the
# offline line shows), then the trial over, where only the window starts.
# Each shot asserts the rounded card, so a square corner fails here.
function Save-LicenseCard([string]$Name) {
    $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock license')
    Assert ($hwnd -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($hwnd)) "$script:prefix $Name`: the license window is on screen"
    $p = Get-WindowRect $hwnd
    $box = New-Object KaleoCi.Design+Box
    $kind = [KaleoCi.Design]::GetWindowRgnBox($hwnd, [ref]$box)
    $size = "$($p.Right - $p.Left) x $($p.Bottom - $p.Top)"
    $clip = "$($box.Right - $box.Left) x $($box.Bottom - $box.Top)"
    Assert ($kind -eq 3 -and $clip -eq $size) "$script:prefix $Name clipped to its rounded card (region kind $kind, $clip; window $size)"
    # The scale this test set: Windows keeps the system DPI it had at sign
    # in for this script, so GetDpiForSystem still says 100% here.
    $scale = $script:licenseScale
    Assert ([math]::Abs(($p.Right - $p.Left) / $scale - 440) -le 2) "$script:prefix $Name`: the card is 440 wide ($($p.Right - $p.Left) px)"
    Assert-CardReads $p $script:licenseTone $Name
    # As Settings: it doesn't stand above every other window.
    Assert (([KaleoCi.Design]::GetWindowLongW($hwnd, -20) -band 0x8) -eq 0) "$script:prefix $Name`: not always on top"
    Save-Region ($p.Left - 32) ($p.Top - 32) ($p.Right + 32) ($p.Bottom + 32) "$script:prefix-$Name"
}

function Test-License {
    $licenseFile = Join-Path $script:DataDir 'license.json'
    foreach ($case in @(@{ Tone = 'light'; Scale = 100 }, @{ Tone = 'dark'; Scale = 100 }, @{ Tone = 'light'; Scale = $Zoom }, @{ Tone = 'dark'; Scale = $Zoom })) {
        Set-Tone $case.Tone
        Set-DisplayScale $case.Scale
        $script:prefix = "$($case.Scale)-$($case.Tone)-license"
        $script:licenseScale = $case.Scale / 100
        $script:licenseTone = $case.Tone
        Write-Host "== License window at $($case.Scale)%, $($case.Tone)"
        Remove-Item $licenseFile -ErrorAction SilentlyContinue
        $run = Start-Dock $dock
        try {
            $at = Get-DockEmptyPoint
            $items = Open-ContextMenu $at.X $at.Y
            Assert ($items -contains 'Enter license key') "$script:prefix`: the dock menu offers Enter license key ($($items -join ' | '))"
            Invoke-MenuItem 'Enter license key'
            Wait-Until -TimeoutMs 10000 -What 'the license window' -Condition {
                $w = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock license')
                $w -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($w)
            } | Out-Null
            Move-Pointer 0 0
            Start-Sleep -Milliseconds 500
            Save-LicenseCard 'a-trial'
            $since = Get-LogLength
            try {
                # Nothing is clicked first: the window opens with the
                # cursor in the box, so a key can be typed or pasted.
                Wait-Until -TimeoutMs 5000 -What 'the cursor in the key box' -Condition {
                    $focus = [Windows.Automation.AutomationElement]::FocusedElement
                    $null -ne $focus -and $focus.Current.Name -eq 'License key' -and $focus.Current.ControlType -eq [Windows.Automation.ControlType]::Edit
                } | Out-Null
                Send-Text 'KD7Q4M2XRT9HCPMW3B'
                Send-Keys @(0x0D)
                Wait-Until -TimeoutMs 10000 -What 'the activation answer' -Condition { (Read-LogSince $since) -match "license: this build can't check a key|license: the site" } | Out-Null
            } catch {
                # Whether the key reached the window's box, and what the
                # dock said about the license, so the cause shows here.
                $win = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock license')
                $boxes = if ($win -ne [IntPtr]::Zero) {
                    $edit = New-Object Windows.Automation.PropertyCondition($Uia::ControlTypeProperty, [Windows.Automation.ControlType]::Edit)
                    @($Uia::FromHandle($win).FindAll($Tree::Descendants, $edit) | ForEach-Object {
                        $value = $null
                        if ($_.TryGetCurrentPattern([Windows.Automation.ValuePattern]::Pattern, [ref]$value)) { "'$($_.Current.Name)' holds $($value.Current.Value.Length) characters" } else { "'$($_.Current.Name)'" }
                    })
                } else { @('no license window') }
                $focus = [Windows.Automation.AutomationElement]::FocusedElement
                # Every page of the app is named "Kaleo Dock", so the window
                # in front is what tells this one from the dock.
                Write-Host "  key box: $($boxes -join '; '); focus on '$(if ($focus) { $focus.Current.Name })' in process $(if ($focus) { $focus.Current.ProcessId }); in front: $(Get-FrontDescription)"
                (Read-LogSince $since) -split "`n" | Where-Object { $_ -match 'license' } | Select-Object -Last 10 | ForEach-Object { Write-Host "    log | $($_.Trim())" }
                throw
            }
            Start-Sleep -Milliseconds 500
            Save-LicenseCard 'b-offline'
            Send-Keys @(0x1B)
            Wait-Until -TimeoutMs 5000 -What 'the license window closing on Esc' -Condition {
                [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock license') -eq [IntPtr]::Zero
            } | Out-Null
        } catch {
            Assert $false "$script:prefix`: $($_.Exception.Message)"
        } finally {
            Stop-Dock $dock $run.Process
        }

        # The trial over: only the window starts, and the taskbar stays.
        $started = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() - 8 * 86400000
        Set-Content -Path $licenseFile -Value "{`"trialStartedMs`": $started}"
        $proc = Start-Process -FilePath $dock -PassThru
        try {
            Wait-Until -TimeoutMs 30000 -What 'the license window, trial over' -Condition {
                $w = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock license')
                $w -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($w)
            } | Out-Null
            Assert (Test-TaskbarVisible) "$script:prefix`: the taskbar stays while the trial is over"
            Start-Sleep -Milliseconds 500
            Save-LicenseCard 'c-trial-over'
        } catch {
            Assert $false "$script:prefix`: $($_.Exception.Message)"
        } finally {
            Stop-Dock $dock $proc
            Remove-Item $licenseFile -ErrorAction SilentlyContinue
        }
    }
}

# KD-350: the license window behind another one is found again. With the
# trial over no dock runs, so it has a button on Windows' own taskbar and
# stands in Alt+Tab. In every state a second start of Kaleo and a click on
# what shows of it bring it forward, with the cursor in the key box.
function Get-LicenseHwnd { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock license') }

function Wait-LicenseFront([string]$What) {
    Wait-Until -TimeoutMs 10000 -What $What -Condition { [KaleoCi.Design]::GetForegroundWindow() -eq (Get-LicenseHwnd) } | Out-Null
    Assert $true "$script:prefix $What"
}

# A key pasted with nothing clicked for it has to land in the key box.
function Assert-KeyPastes([string]$What) {
    $key = 'KD-7Q4M-2XRT-9HCP-MW3B'
    Wait-Until -TimeoutMs 5000 -What "the cursor in the key box, $What" -Condition {
        $focus = [Windows.Automation.AutomationElement]::FocusedElement
        $null -ne $focus -and $focus.Current.Name -eq 'License key' -and $focus.Current.ControlType -eq [Windows.Automation.ControlType]::Edit
    } | Out-Null
    Set-Clipboard -Value $key
    Send-Keys @(0x11, 0x41)
    Send-Keys @(0x11, 0x56)
    $script:pasted = ''
    Wait-Until -TimeoutMs 5000 -What "the pasted key, $What" -Condition {
        $value = $null
        $focus = [Windows.Automation.AutomationElement]::FocusedElement
        if ($null -ne $focus -and $focus.TryGetCurrentPattern([Windows.Automation.ValuePattern]::Pattern, [ref]$value)) { $script:pasted = $value.Current.Value }
        $script:pasted -eq $key
    } | Out-Null
    Assert $true "$script:prefix a key can be pasted $What"
}

# Another app over the whole screen, in front.
function Start-Cover {
    $app = Start-Process (Join-Path $work 'Mail.exe') -ArgumentList "`"$work`"" -PassThru
    Wait-Until -TimeoutMs 10000 -What 'the covering window' -Condition { $app.Refresh(); $app.MainWindowHandle -ne [IntPtr]::Zero } | Out-Null
    [void][KaleoCi.Native]::ShowWindow($app.MainWindowHandle, 3) # SW_MAXIMIZE
    return $app
}
function Hide-License($Cover, [string]$What) {
    Set-Front $Cover.MainWindowHandle
    Start-Sleep -Milliseconds 300
    $p = Get-WindowRect (Get-LicenseHwnd)
    $at = Get-WindowAtPoint ([int](($p.Left + $p.Right) / 2)) ([int](($p.Top + $p.Bottom) / 2))
    Assert ($at -ne (Get-LicenseHwnd)) "$script:prefix $What`: another window covers it"
}

function Start-Second([string]$What) {
    $second = Start-Process -FilePath $dock -PassThru
    Wait-LicenseFront "a second start brings it to the front, $What"
    Wait-Until -TimeoutMs 10000 -What 'the second copy ending' -Condition { $second.HasExited } | Out-Null
}

function Test-LicenseFound {
    Write-Host '== The license window behind another one is found again (KD-350)'
    Set-DisplayScale 100
    Set-Tone 'light'
    $licenseFile = Join-Path $script:DataDir 'license.json'
    $hosts = "$env:WINDIR\System32\drivers\etc\hosts"
    $hostsWas = Get-Content $hosts -Raw
    $browsers = @(Get-Process -Name msedge -ErrorAction SilentlyContinue | ForEach-Object Id)
    $cover = $null

    $script:prefix = '100-license-found-trial-over'
    $script:licenseScale = 1
    $script:licenseTone = 'light'
    $started = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() - 8 * 86400000
    Set-Content -Path $licenseFile -Value "{`"trialStartedMs`": $started}"
    $at = Get-LogLength
    $proc = Start-Process -FilePath $dock -PassThru
    try {
        # Buy opens the browser on a page that never leaves this machine.
        Set-Content $hosts -Value ($hostsWas + "`r`n0.0.0.0 kaleodock.com`r`n") -NoNewline
        Clear-DnsClientCache
        Wait-Until -TimeoutMs 30000 -What 'the license window' -Condition { (Get-LicenseHwnd) -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible((Get-LicenseHwnd)) } | Out-Null
        Start-Sleep -Milliseconds 700
        $ex = [KaleoCi.Design]::GetWindowLongW((Get-LicenseHwnd), -20)
        Assert (($ex -band 0x40000) -ne 0 -and ($ex -band 0x80) -eq 0 -and ($ex -band 0x8000000) -eq 0) ("$script:prefix an app's window: no tool window, a click activates it (ex style 0x{0:X8})" -f $ex)
        $bar = [KaleoCi.Native]::FindWindowW('Shell_TrayWnd', [NullString]::Value)
        $script:barNames = @()
        try {
            Wait-Until -TimeoutMs 10000 -What 'its button on the taskbar' -Condition {
                $script:barNames = @($Uia::FromHandle($bar).FindAll($Tree::Descendants, [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name } | Where-Object { $_ })
                @($script:barNames | Where-Object { $_ -match '^Kaleo Dock' }).Count -gt 0
            } | Out-Null
            Assert $true "$script:prefix it has a button on Windows' taskbar ($(@($script:barNames | Where-Object { $_ -match '^Kaleo Dock' }) -join '; '))"
        } catch { Assert $false "$script:prefix it has a button on Windows' taskbar (seen: $($script:barNames -join '; '))" }

        $name = New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, 'Buy a license')
        $buy = $Uia::FromHandle((Get-LicenseHwnd)).FindFirst($Tree::Descendants, $name)
        if ($null -eq $buy) { throw 'no "Buy a license" in the window' }
        $c = Get-Centre $buy
        Send-Click $c.X $c.Y
        Move-Pointer 0 0
        try {
            Wait-Until -TimeoutMs 30000 -What 'the browser over the window' -Condition { $f = [KaleoCi.Design]::GetForegroundWindow(); $f -ne [IntPtr]::Zero -and $f -ne (Get-LicenseHwnd) } | Out-Null
            Assert $true "$script:prefix Buy opens the browser in front ($(Get-FrontDescription))"
        } catch { Write-NotJudged "$script:prefix no browser came in front on this machine" }
        Assert ((Get-LicenseHwnd) -ne [IntPtr]::Zero -and -not $proc.HasExited) "$script:prefix it stays open after Buy"

        $cover = Start-Cover
        Hide-License $cover 'after Buy'
        Start-Second 'after Buy'
        Assert-KeyPastes 'after a second start'
        Save-LicenseCard 'a-second-start'

        Hide-License $cover 'before Alt+Tab'
        Send-Keys @(0x12, 0x09)
        Wait-LicenseFront "Windows' Alt+Tab goes to it"
        Assert-KeyPastes 'after Alt+Tab'

        # "Close window" on its taskbar button: with no key that quits.
        $answer = [UIntPtr]::Zero
        [void][KaleoCi.Design]::SendMessageTimeoutW((Get-LicenseHwnd), 0x112, [UIntPtr]0xF060, $null, 2, 5000, [ref]$answer) # WM_SYSCOMMAND SC_CLOSE
        Wait-Until -TimeoutMs 15000 -What 'the program ending with its window' -Condition { $proc.HasExited } | Out-Null
        Assert (Test-TaskbarVisible) "$script:prefix closed from the taskbar it quits, the taskbar stays"
    } catch {
        Assert $false "$script:prefix`: $($_.Exception.Message)"
        Write-Host "  in front: $(Get-FrontDescription)"
        (Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'license|second launch|WARN' } | Select-Object -Last 15 | ForEach-Object { Write-Host "  log | $($_.Trim())" }
    } finally {
        Set-Content $hosts -Value $hostsWas -NoNewline
        Clear-DnsClientCache
        Get-Process -Name msedge -ErrorAction SilentlyContinue | Where-Object { $_.Id -notin $browsers } | Stop-Process -Force -ErrorAction SilentlyContinue
        if ($cover) { $cover | Stop-Process -Force -ErrorAction SilentlyContinue; $cover = $null }
        if (-not $proc.HasExited) { Stop-Dock $dock $proc }
        Remove-Item $licenseFile -ErrorAction SilentlyContinue
    }

    $script:prefix = '100-license-found-trial'
    $at = Get-LogLength
    $run = Start-Dock $dock
    try {
        Open-FromDock 'Enter license key' 'Kaleo Dock license'
        $script:licenseScale = 1
        $script:licenseTone = 'light'
        $cover = Start-Cover
        Hide-License $cover 'during the trial'
        Start-Second 'during the trial'
        Assert-KeyPastes 'after a second start'

        # Half covered: a click on its bare edge brings it forward.
        $p = Get-WindowRect (Get-LicenseHwnd)
        [void][KaleoCi.Native]::ShowWindow($cover.MainWindowHandle, 9) # SW_RESTORE
        [void][KaleoCi.Native]::MoveWindow($cover.MainWindowHandle, $p.Left - 200, $p.Top - 40, 200 + [int](($p.Right - $p.Left) / 2), $p.Bottom - $p.Top + 80, $true)
        Set-Front $cover.MainWindowHandle
        Start-Sleep -Milliseconds 300
        Send-Click ($p.Right - 12) ([int](($p.Top + $p.Bottom) / 2))
        Wait-LicenseFront 'half covered, a click brings it forward'
        Assert ((Get-WindowAtPoint ($p.Left + 12) ([int](($p.Top + $p.Bottom) / 2))) -eq (Get-LicenseHwnd)) "$script:prefix and nothing covers it any more"
        Assert-KeyPastes 'after that click'
        Move-Pointer 0 0
        Save-LicenseCard 'a-after-a-click'
    } catch {
        Assert $false "$script:prefix`: $($_.Exception.Message)"
        Write-Host "  in front: $(Get-FrontDescription)"
        (Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'license|second launch|WARN' } | Select-Object -Last 15 | ForEach-Object { Write-Host "  log | $($_.Trim())" }
    } finally {
        if ($cover) { $cover | Stop-Process -Force -ErrorAction SilentlyContinue }
        Move-Pointer 0 0
        Stop-Dock $dock $run.Process
        Remove-Item $licenseFile -ErrorAction SilentlyContinue
    }
}

# The scale changed while the dock runs, as a person does in Settings
# without signing out: every window must end the size it is after a fresh
# start at that scale. The system DPI stays at its sign-in value, so any
# window sized from it would show here. Measured: the dock window, its
# glass, the dock's menu and the license card, fresh at 100% and 125%,
# then live 100% to 125% and back. One monitor on the runner, so moving
# to another monitor is not covered here.
function Get-ScaleSizes([string]$What) {
    $sizes = [ordered]@{}
    $frame = Get-DockWindowFrame
    $sizes['dock window'] = "$($frame.Right - $frame.Left) x $($frame.Bottom - $frame.Top)"
    $glass = Get-DockGlassRect
    $sizes['dock glass'] = if ($glass) { "$($glass.Right - $glass.Left) x $($glass.Bottom - $glass.Top)" } else { 'not found' }
    $at = Get-DockEmptyPoint
    [void](Open-ContextMenu $at.X $at.Y)
    $menu = Get-WindowRect (Get-MenuWindow)
    $sizes['dock menu'] = "$($menu.Right - $menu.Left) x $($menu.Bottom - $menu.Top)"
    Invoke-MenuItem 'Enter license key'
    $license = [IntPtr]::Zero
    try {
        Wait-Until -TimeoutMs 10000 -What 'the license window' -Condition {
            $script:licenseHwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock license')
            $script:licenseHwnd -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($script:licenseHwnd)
        } | Out-Null
        Start-Sleep -Milliseconds 500
        $card = Get-WindowRect $script:licenseHwnd
        $sizes['license card'] = "$($card.Right - $card.Left) x $($card.Bottom - $card.Top)"
        Send-Keys @(0x1B)
        Wait-Until -TimeoutMs 5000 -What 'the license window closing' -Condition {
            [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock license') -eq [IntPtr]::Zero
        } | Out-Null
    } catch { $sizes['license card'] = "not measured ($($_.Exception.Message))" }
    Move-Pointer 0 0
    Write-Host "  $What`: $(($sizes.GetEnumerator() | ForEach-Object { "$($_.Key) $($_.Value)" }) -join '; ')"
    return $sizes
}

function Wait-DockScale([int]$Percent) {
    $dpi = [int]($Percent * 96 / 100)
    Wait-Until -TimeoutMs 15000 -What "the dock at $Percent%" -Condition { [KaleoCi.Native]::GetDpiForWindow((Get-DockHwnd)) -eq $dpi } | Out-Null
    # The dock is placed again on the change; menus and cards are sized as
    # they open.
    Start-Sleep -Seconds 3
}

function Test-LiveScale {
    Set-Tone 'light'
    $script:prefix = 'live-scale'
    Write-Host '== Scale changed while the dock runs'
    $fresh = @{}
    foreach ($percent in $Zoom, 100) {
        Set-DisplayScale $percent
        $run = Start-Dock $dock
        try {
            Wait-DockScale $percent
            $fresh[$percent] = Get-ScaleSizes "fresh start at $percent%"
        } finally { Stop-Dock $dock $run.Process }
    }
    Set-DisplayScale 100
    $run = Start-Dock $dock
    try {
        Wait-DockScale 100
        foreach ($percent in $Zoom, 100) {
            # A panel open while the scale changes closes, so it is never
            # left cut to the old size (KD-220). The clock is the runner's
            # own here, in 12 or 24 hours, so no comma after the minutes.
            $c = Get-Centre (Wait-Button '^\d{1,2}:\d{2}\b')
            $since = Get-LogLength
            Send-Click $c.X $c.Y
            Wait-Until -TimeoutMs 5000 -What 'the clock panel' -Condition { ((Read-LogSince $since) -match 'panels: opened') -and (Test-PanelShown) } | Out-Null
            Move-Pointer 0 0
            $panel = Get-PanelHwnd
            Set-DisplayScale $percent
            $closed = $true
            try {
                Wait-Until -TimeoutMs 3000 -What "the clock panel closed by the change to $percent%" -Condition { -not [KaleoCi.Native]::IsWindowVisible($panel) } | Out-Null
            } catch { $closed = $false }
            Assert $closed "$script:prefix the clock panel open during the change to $percent% closes"
            Wait-DockScale $percent
            $live = Get-ScaleSizes "changed to $percent% while running"
            foreach ($name in $fresh[$percent].Keys) {
                Assert ($live[$name] -eq $fresh[$percent][$name]) "$script:prefix $name at $percent% after a live change: $($live[$name]), as after a fresh start: $($fresh[$percent][$name])"
            }
        }
    } catch {
        Assert $false "$script:prefix`: $($_.Exception.Message)"
    } finally {
        Stop-Dock $dock $run.Process
        Set-DisplayScale 100
    }
}

function Test-HiddenIcons {
    $tip = 'Kaleo test icon'
    $appLog = Join-Path $work 'tray-test-app.log'
    $settingsKey = 'HKCU:\Control Panel\NotifyIconSettings'
    Remove-Item "$appLog*" -ErrorAction SilentlyContinue
    $pwsh = (Get-Process -Id $PID).Path
    $appScript = Join-Path $PSScriptRoot 'tray-test-app.ps1'
    $testApp = Start-Process -FilePath $pwsh -PassThru -WindowStyle Hidden `
        -ArgumentList "-NoProfile -STA -File `"$appScript`" -Log `"$appLog`" -Tip `"$tip`""
    $promoted = @{}
    try {
        Wait-Until -What 'the test app added its icon' -Condition { (Test-Path $appLog) -and (@(Get-Content $appLog) -contains 'ready') } | Out-Null
        $records = @()
        Wait-Until -What "Windows' record of the test icon" -Condition {
            $script:records = @(Get-ChildItem $settingsKey -ErrorAction SilentlyContinue | Where-Object { (Get-ItemProperty $_.PSPath).InitialTooltip -eq $tip })
            $script:records.Count -gt 0
        } | Out-Null
        $records = $script:records
        $keys = [Collections.Generic.List[string]]::new()
        foreach ($record in $records) {
            $item = Get-ItemProperty $record.PSPath
            $promoted[$record.PSPath] = $item.IsPromoted
            Set-ItemProperty $record.PSPath -Name IsPromoted -Value 1 -Type DWord
            if ($item.ExecutablePath) { $keys.Add($item.ExecutablePath.ToLowerInvariant()) }
        }
        # The dock keys an icon by its program as Windows records it, or by
        # its first tooltip where there is none (kaleo_core::tray_places).
        $keys.Add("tooltip:$tip")
        $file = Join-Path $script:DataDir 'settings.json'
        $settings = Get-Content $file -Raw | ConvertFrom-Json
        $settings | Add-Member -NotePropertyName trayIcons -NotePropertyValue ([pscustomobject]@{ shown = @(); hidden = @($keys) }) -Force
        Set-Content -Path $file -Value ($settings | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM
        foreach ($tone in 'light', 'dark') {
            Set-Tone $tone
            foreach ($percent in 100, $Zoom) {
                Set-DisplayScale $percent
                $script:prefix = "$percent-$tone-hidden"
                Write-Host "== Hidden icons at $percent%, $tone"
                $at = Get-LogLength
                $run = Start-Dock $dock
                try {
                    $dpi = [int]($percent * 96 / 100)
                    Wait-Until -TimeoutMs 15000 -What "display scale $percent%" -Condition { [KaleoCi.Native]::GetDpiForWindow((Get-DockHwnd)) -eq $dpi } | Out-Null
                    Wait-Until -TimeoutMs 10000 -What 'panels ready' -Condition { (Read-LogSince $at) -match 'panels ready' } | Out-Null
                    $chevron = Wait-Button '^Show hidden icons$'
                    Assert ($null -ne $chevron) "$script:prefix the chevron shows, named Show hidden icons"
                    Assert ($null -eq (Get-DockButtons | Where-Object { $_.Current.Name -ceq $tip })) "$script:prefix the test icon is not in the dock"
                    Move-Pointer 0 0
                    Start-Sleep -Milliseconds 300
                    Save-Tray 'a-chevron' ($percent / 100)
                    $c = Get-Centre $chevron
                    $since = Get-LogLength
                    Send-Click $c.X $c.Y
                    $hidden = [IntPtr]::Zero
                    Wait-Until -TimeoutMs 5000 -What 'the flyout' -Condition {
                        $script:hiddenHwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock hidden icons')
                        ((Read-LogSince $since) -match 'panels: opened') -and (Test-PanelShown $script:hiddenHwnd)
                    } | Out-Null
                    $hidden = $script:hiddenHwnd
                    $icon = $null
                    Wait-Until -TimeoutMs 5000 -What 'the test icon in the flyout' -Condition {
                        $name = New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, $tip)
                        $script:hiddenIcon = $Uia::FromHandle($hidden).FindFirst($Tree::Descendants, $name)
                        $null -ne $script:hiddenIcon
                    } | Out-Null
                    $icon = $script:hiddenIcon
                    Assert ($null -ne $icon) "$script:prefix the flyout holds the test icon, named by its tooltip"
                    Move-Pointer 0 0
                    Start-Sleep -Milliseconds 400
                    Save-Popup $hidden 'b-flyout'
                    Save-Tray 'c-chevron-open' ($percent / 100)
                    $since = Get-LogLength
                    Send-Keys ([byte[]](0x1B))
                    Wait-Until -TimeoutMs 3000 -What 'closed by Esc' -Condition { ((Read-LogSince $since) -match 'panels: closed') -and -not [KaleoCi.Native]::IsWindowVisible($hidden) } | Out-Null
                } catch {
                    Assert $false "$script:prefix $($_.Exception.Message)"
                    Get-DockButtons | ForEach-Object { Write-Host "  button: $($_.Current.Name)" }
                    (Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'tray icons|panel|WARN' } | Select-Object -Last 12 | ForEach-Object { Write-Host "  log | $($_.Trim())" }
                } finally {
                    Move-Pointer 0 0
                    Stop-Dock $dock $run.Process
                }
            }
        }
    } finally {
        Set-Content -Path "$appLog.stop" -Value ''
        if (-not $testApp.WaitForExit(5000)) { $testApp | Stop-Process -Force }
        foreach ($path in $promoted.Keys) {
            if ($null -eq $promoted[$path]) { Remove-ItemProperty $path -Name IsPromoted -ErrorAction SilentlyContinue }
            else { Set-ItemProperty $path -Name IsPromoted -Value $promoted[$path] -Type DWord }
        }
        Set-DisplayScale 100
    }
}

# --- Start search ----------------------------------------------------------

# Start search (Figma 689:64611) from the dock's Search button, at 100% and
# 125% over both wallpapers: empty (the pinned apps), typing, a row picked
# with the arrow keys, an app with several windows (three Notepads), no
# results, and a calculation. Each opens search afresh and shoots its card,
# which must be clipped to its rounded shape with the shared shadow.
function Get-SearchHwnd { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock search') }

function Open-Search([string]$What) {
    $button = Wait-Button '^Search$'
    $c = Get-Centre $button
    $since = Get-LogLength
    Send-Click $c.X $c.Y
    Wait-Until -TimeoutMs 5000 -What "search for $What" -Condition {
        ((Read-LogSince $since) -match 'panels: opened') -and (Test-PanelShown (Get-SearchHwnd))
    } | Out-Null
    Move-Pointer 0 0
}

function Close-Search {
    $hwnd = Get-SearchHwnd
    Send-Keys ([byte[]](0x1B))
    Wait-Until -TimeoutMs 3000 -What 'search closed by Esc' -Condition { -not [KaleoCi.Native]::IsWindowVisible($hwnd) } | Out-Null
}

function Save-Search([string]$Name) {
    # The results come as they are typed: let them and their icons land.
    Start-Sleep -Milliseconds 600
    Save-Popup (Get-SearchHwnd) $Name
}

function Test-Search {
    foreach ($tone in 'light', 'dark') {
        Set-Tone $tone
        foreach ($percent in 100, $Zoom) {
            Set-DisplayScale $percent
            $script:prefix = "$percent-$tone-search"
            Write-Host "== Start search at $percent%, $tone"
            $at = Get-LogLength
            $run = Start-Dock $dock
            $notepads = @()
            try {
                $dpi = [int]($percent * 96 / 100)
                Wait-Until -TimeoutMs 15000 -What "display scale $percent%" -Condition { [KaleoCi.Native]::GetDpiForWindow((Get-DockHwnd)) -eq $dpi } | Out-Null
                Wait-Until -TimeoutMs 10000 -What 'panels ready' -Condition { (Read-LogSince $at) -match 'panels ready' } | Out-Null
                $notepads = 1..3 | ForEach-Object { Start-Process notepad -PassThru }
                [void](Wait-Button '^Notepad, 3 windows')
                Open-Search 'the empty state'
                Save-Search 'a-empty'
                Send-Text 'power'
                Save-Search 'b-typing'
                Send-Keys ([byte[]](0x28))
                Save-Search 'c-keyboard-selection'
                Close-Search
                Open-Search 'several windows'
                Send-Text 'notepad'
                Save-Search 'd-several-windows'
                Close-Search
                Open-Search 'no results'
                Send-Text 'qwzx'
                Save-Search 'e-no-results'
                Close-Search
                Open-Search 'a calculation'
                # 128 * 12, the star from the number pad (VK_MULTIPLY).
                Send-Text '128'
                Send-Keys ([byte[]](0x6A))
                Send-Text '12'
                Save-Search 'f-calculation'
                $calc = $Uia::FromHandle((Get-SearchHwnd)).FindFirst($Tree::Descendants,
                    (New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, '1,536, Calculation')))
                Assert ($null -ne $calc) "$script:prefix 128*12 shows a row named 1,536, Calculation"
                Close-Search
            } catch {
                Assert $false "$script:prefix $($_.Exception.Message)"
                (Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'search|panel|WARN' } | Select-Object -Last 12 | ForEach-Object { Write-Host "  log | $($_.Trim())" }
            } finally {
                $notepads | Stop-Process -Force -ErrorAction SilentlyContinue
                Move-Pointer 0 0
                Stop-Dock $dock $run.Process
            }
        }
    }
    Set-DisplayScale 100
}

# --- Kaleo's Alt+Tab -------------------------------------------------------

# Kaleo's Alt+Tab switcher (Figma 689:64838), turned on in settings.json,
# at 100% and 125% over both wallpapers: Default (Alt held after Tab, over
# three Notepads), Filtering ("note" typed) and No match ("qwzx"). Each is
# closed with Esc before Alt is let go, so nothing switches. Then over a
# window all white and one all black (KD-344: in Dark over a light window its
# titles were at 1.4:1), and what its boxes show (KD-345: nothing), each in
# its window's own shape (KD-418). Last, 19 windows: as wide as the screen
# allows, and shown before Windows gets the keys.
function Get-SwitcherHwnd { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock switcher') }

function Open-Switcher([string]$What) {
    $since = Get-LogLength
    [KaleoCi.Design]::keybd_event(0x12, 0, 0, [UIntPtr]::Zero)
    Send-Keys ([byte[]](0x09))
    Wait-Until -TimeoutMs 5000 -What "the switcher for $What" -Condition {
        (Read-LogSince $since) -match 'shortcuts: Alt\+Tab shown'
    } | Out-Null
    # How long it took, and of what: Windows gets the keys after 250 ms.
    Write-SwitcherLog $since
}

function Write-SwitcherLog([long]$Since) {
    (Read-LogSince $Since) -split "`n" |
        Where-Object { $_ -match 'shortcuts: Alt\+Tab|switcher: |picked what="switcher"' } |
        ForEach-Object { Write-Host "  log | $($_.Trim())" }
}

function Close-Switcher {
    Send-Keys ([byte[]](0x1B))
    [KaleoCi.Design]::keybd_event(0x12, 0, 2, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 300
}

function Save-Switcher([string]$Name) {
    # Each key redraws the cards: let them and their icons land.
    Start-Sleep -Milliseconds 600
    Save-Popup (Get-SwitcherHwnd) $Name
}

# KD-344: the switcher's titles and its count ("3 of 9") at 4.5:1 over a window all
# white and one all black, in the tone it picked for what is behind it: by
# the dock's own word for its hardest text, and on the glass as drawn.
function Test-SwitcherOver([string]$Kind, [string]$Colour) {
    $backdrop = Start-Backdrop $Colour
    try {
        Set-Front ([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI backdrop'))
        Move-Pointer 0 0
        Start-Sleep -Milliseconds 300
        $since = Get-LogLength
        try {
            Open-Switcher "a $Kind window behind it"
            Start-Sleep -Milliseconds 600
            $look = Get-PopupLook $since 'switcher'
            Assert ($null -ne $look) "$script:prefix over $Kind`: Alt+Tab looked at what is behind it"
            if ($look) {
                Assert ($look.Worst -ge 4.5) "$script:prefix over $Kind`: its hardest text keeps $($look.Worst):1"
                $r = Get-WindowRect (Get-SwitcherHwnd)
                $middle = [int](($r.Top + $r.Bottom) / 2)
                $points = @(@{ X = $r.Left + 6; Y = $middle }, @{ X = $r.Right - 7; Y = $middle }, @{ X = [int](($r.Left + $r.Right) / 2); Y = $r.Top + 6 }, @{ X = $r.Right - 60; Y = $r.Bottom - 7 })
                $seen = foreach ($p in $points) { Get-ScreenColour $p.X $p.Y }
                foreach ($ink in @{ Name = 'titles'; Colour = $script:ink[$look.Tone] }, @{ Name = 'count'; Colour = $script:secondInk[$look.Tone] }) {
                    $least = ($seen | ForEach-Object { Get-Contrast $ink.Colour $_ } | Measure-Object -Minimum).Minimum
                    Assert ($least -ge 4.5) "$script:prefix over $Kind`: its $($ink.Name) in $($look.Tone) at $([math]::Round($least, 2)):1 or more on the glass as drawn ($(($seen | ForEach-Object { Format-Colour $_ }) -join ', '))"
                }
            }
            Save-Popup (Get-SwitcherHwnd) "d-over-$Kind"
        } finally { Close-Switcher }
    } finally { Stop-Backdrop $backdrop }
}

# The switcher's box of the window named `$Name`, on the screen: under its
# icon and title, as kaleo_core::switcher_rows has it. The card says how high
# the pictures are, the window which shape its own has. A minimised window's
# has the shape of the window `$Like`, or is 16:10 without a picture. None
# while the filter leaves it out.
function Get-SwitcherBox([string]$Name, [double]$Scale, [string]$Like = $Name) {
    $kind = New-Object Windows.Automation.PropertyCondition($Uia::ControlTypeProperty, [Windows.Automation.ControlType]::ListItem)
    $card = $Uia::FromHandle((Get-SwitcherHwnd)).FindAll($Tree::Descendants, $kind) | Where-Object { $_.Current.Name -match "^$Name\b" } | Select-Object -First 1
    if (-not $card) { return $null }
    $r = $card.Current.BoundingRectangle
    $high = $r.Height / $Scale - 44
    $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, $Like)
    $f = Get-FrameBounds $hwnd
    $own = @((($f.Right - $f.Left) / $Scale), (($f.Bottom - $f.Top) / $Scale))
    if ([KaleoCi.Native]::IsIconic($hwnd)) { $own = @((1.6 * $high), $high) }
    $fit = (1.0, ($high / $own[1]), (2 * $high / $own[0]) | Measure-Object -Minimum).Minimum
    $wide = $own[0] * $fit
    [pscustomobject]@{
        X = [int]($r.X + (8 + $wide / 2) * $Scale); Y = [int]($r.Y + (36 + $high / 2) * $Scale)
        Width = [int]($wide * $Scale); Height = [int]($own[1] * $fit * $Scale); High = $high
        Card = $r; Expected = [math]::Max(148, $wide + 16) * $Scale
    }
}

function Test-Near([Drawing.Color]$Seen, [string]$Wanted) {
    $w = [Drawing.ColorTranslator]::FromHtml($Wanted)
    return [math]::Max([math]::Abs($Seen.R - $w.R), [math]::Max([math]::Abs($Seen.G - $w.G), [math]::Abs($Seen.B - $w.B))) -le 12
}

# What Windows has of the minimised window `$Name`, by the log: its picture,
# or nothing larger than a title bar. $null: the app never asked.
function Test-WholePicture([long]$Since, [string]$Name) {
    $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, $Name)
    $line = (Read-LogSince $Since) -split "`n" | Where-Object { $_ -match "what Windows has of a minimised window.*window=$hwnd\b" } | Select-Object -Last 1
    if (-not $line) { return $null }
    Write-Host "  log | $Name`: $($line.Trim())"
    return $line -match 'whole=true'
}

# KD-440: the dock's previews show the minimised window's picture, too.
function Test-MinimisedPreview {
    $c = Get-Centre (Wait-Button '^Swatch, ')
    Move-Pointer $c.X $c.Y
    try {
        Wait-Until -TimeoutMs 4000 -What "Swatch's previews" -Condition { $p = Get-PreviewHwnd; $p -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($p) } | Out-Null
        Start-Sleep -Milliseconds 400
        $button = New-Object Windows.Automation.PropertyCondition($Uia::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
        $tile = $Uia::FromHandle((Get-PreviewHwnd)).FindAll($Tree::Descendants, $button) | Where-Object { $_.Current.Name -eq 'Show Put' } | Select-Object -First 1
        Assert ($null -ne $tile) "$script:prefix pictures: a preview of the window that was used and minimised"
        if ($tile) {
            $r = $tile.Current.BoundingRectangle
            $at = @([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height * 0.65))
            $seen = Get-ScreenColour $at[0] $at[1]
            Assert (Test-Near $seen '#8C46B4') "$script:prefix pictures: and it shows the window ($(Format-Colour $seen) at $($at -join ','))"
        }
        Save-Popup (Get-PreviewHwnd) 'h-previews-minimised'
    } finally {
        Move-Pointer 0 0
        Wait-Until -TimeoutMs 4000 -What 'the previews closed' -Condition { -not [KaleoCi.Native]::IsWindowVisible((Get-PreviewHwnd)) } | Out-Null
    }
}

# KD-345: each box shows its window, live: four windows in a colour of their
# own. Also one that was used and then minimised (KD-440: Windows' own Alt+Tab
# shows it). One that started minimised has never been drawn: its picture if
# Windows has one, else its icon, large, and never an empty box.
function Test-SwitcherPictures([double]$Scale) {
    $exe = Join-Path $work 'Swatch.exe'
    $windows = @()
    try {
        $windows += Start-Process $exe -ArgumentList 'Red', '#C83232' -PassThru
        $windows += Start-Process $exe -ArgumentList 'Blue', '#2850C8' -PassThru
        $windows += Start-Process $exe -ArgumentList 'Away', '#2E9E5B', 'min' -PassThru
        $windows += Start-Process $exe -ArgumentList 'Put', '#8C46B4' -PassThru
        $windows += Start-Process $exe -ArgumentList 'Tall', '#C8A032', '300x620' -PassThru
        $windows += Start-Process $exe -ArgumentList 'Wide', '#32A0A0', '780x260' -PassThru
        [void](Wait-Button '^Swatch, 6 windows')
        $put = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Put')
        Set-Front $put
        Start-Sleep -Milliseconds 500 # drawn
        [void][KaleoCi.Native]::ShowWindow($put, 6) # SW_MINIMIZE
        Wait-Until -TimeoutMs 3000 -What 'set up: Put minimised' -Condition { [KaleoCi.Native]::IsIconic($put) } | Out-Null
        Start-Sleep -Milliseconds 1500 # its icon
        Test-MinimisedPreview
        try {
            $since = Get-LogLength
            Open-Switcher 'the pictures'
            Start-Sleep -Milliseconds 600
            foreach ($w in @{ Name = 'Red'; Colour = '#C83232' }, @{ Name = 'Blue'; Colour = '#2850C8' }, @{ Name = 'Tall'; Colour = '#C8A032' }, @{ Name = 'Wide'; Colour = '#32A0A0' }) {
                $box = Get-SwitcherBox $w.Name $Scale
                Assert ($null -ne $box) "$script:prefix pictures: a card for $($w.Name)"
                if (-not $box) { continue }
                Assert ([math]::Abs($box.Card.Width - $box.Expected) -le 3) "$script:prefix pictures: $($w.Name)'s card has its window's shape ($([int]$box.Card.Width) wide, $([int]$box.Expected) expected with pictures $([int]$box.High) high)"
                # Near its left and right edge, and past them: whole, at the
                # left under its icon, and no wider than it is.
                $half = [int]($box.Width / 2)
                foreach ($x in ($box.X - $half + 6), $box.X, ($box.X + $half - 6)) {
                    $seen = Get-ScreenColour ([int]$x) $box.Y
                    Assert (Test-Near $seen $w.Colour) "$script:prefix pictures: $($w.Name)'s box shows its window, $($w.Colour) ($(Format-Colour $seen) at $([int]$x),$($box.Y))"
                }
                foreach ($x in ($box.X - $half - 5), ($box.X + $half + 5)) {
                    $seen = Get-ScreenColour ([int]$x) $box.Y
                    Assert (-not (Test-Near $seen $w.Colour)) "$script:prefix pictures: and nothing of $($w.Name) beside it ($(Format-Colour $seen) at $([int]$x),$($box.Y))"
                }
            }
            [void](Test-WholePicture $since 'Put')
            $box = Get-SwitcherBox 'Put' $Scale 'Red'
            Assert ($null -ne $box) "$script:prefix pictures: a card for the window that was used and minimised"
            if ($box) {
                Assert ([math]::Abs($box.Card.Width - $box.Expected) -le 3) "$script:prefix pictures: it has its window's shape ($([int]$box.Card.Width) wide, $([int]$box.Expected) expected)"
                $half = [int]($box.Width / 2)
                foreach ($x in ($box.X - $half + 6), $box.X, ($box.X + $half - 6)) {
                    $seen = Get-ScreenColour ([int]$x) $box.Y
                    Assert (Test-Near $seen '#8C46B4') "$script:prefix pictures: and shows its window, #8C46B4 ($(Format-Colour $seen) at $([int]$x),$($box.Y))"
                }
            }
            $whole = Test-WholePicture $since 'Away'
            Assert ($null -ne $whole) "$script:prefix pictures: Windows was asked for the picture of the one that started minimised"
            $box = if ($whole) { Get-SwitcherBox 'Away' $Scale 'Red' } else { Get-SwitcherBox 'Away' $Scale }
            Assert ($null -ne $box) "$script:prefix pictures: a card for the one that started minimised"
            if ($box -and $whole) {
                $seen = Get-ScreenColour $box.X $box.Y
                Assert (Test-Near $seen '#2E9E5B') "$script:prefix pictures: and its box shows it ($(Format-Colour $seen) at $($box.X),$($box.Y))"
            } elseif ($box) {
                $near = [int](14 * $Scale)
                foreach ($at in @(($box.X - $near), $box.Y), @($box.X, ($box.Y - $near)), @(($box.X + $near), $box.Y)) {
                    $seen = Get-ScreenColour $at[0] $at[1]
                    Assert (Test-Near $seen '#FF00FF') "$script:prefix pictures: the minimised window's box holds its icon, large ($(Format-Colour $seen) at $($at -join ','))"
                }
                $seen = Get-ScreenColour ([int]($box.X - $box.Width * 0.4)) $box.Y
                Assert (-not (Test-Near $seen '#FF00FF') -and -not (Test-Near $seen '#2E9E5B')) "$script:prefix pictures: and nothing beside it ($(Format-Colour $seen))"
            }
            Save-Popup (Get-SwitcherHwnd) 'e-pictures'
            # The pictures follow their cards as the filter moves them.
            Send-Text 'blue'
            Start-Sleep -Milliseconds 600
            Assert ($null -eq (Get-SwitcherBox 'Red' $Scale)) "$script:prefix pictures: typing blue leaves Red out"
            $box = Get-SwitcherBox 'Blue' $Scale
            Assert ($null -ne $box) "$script:prefix pictures: typing blue leaves Blue"
            if ($box) {
                $seen = Get-ScreenColour $box.X $box.Y
                Assert (Test-Near $seen '#2850C8') "$script:prefix pictures: Blue's picture is in its card's new place ($(Format-Colour $seen))"
                $seen = Get-ScreenColour ([int]($box.X + $box.Card.Width + 12 * $Scale)) $box.Y
                Assert (-not (Test-Near $seen '#C83232') -and -not (Test-Near $seen '#2850C8')) "$script:prefix pictures: and no other is left beside it ($(Format-Colour $seen))"
            }
            Save-Popup (Get-SwitcherHwnd) 'f-pictures-filtered'
        } finally { Close-Switcher }
    } finally { $windows | Stop-Process -Force -ErrorAction SilentlyContinue }
}

# KD-439: 13 windows, as on the owner's PC, whose log had 178 to 385 ms and
# Windows' own three times out of ten. The first opening after a start, with
# every icon new to the page, and five more: each ready 120 ms after the Tab
# by the app's log. It shows no sooner than after 150, as a quick Alt+Tab
# shows nothing. Which step took how long is in the line printed above. A
# red here is this machine's number, drawn without a graphics card: it says
# which step to look at, not how long the owner's PC takes.
function Test-SwitcherReady {
    $windows = @()
    try {
        $windows = 1..13 | ForEach-Object { Start-Process (Join-Path $work 'Swatch.exe') -ArgumentList "Ready$_", '#2850C8' -PassThru }
        [void](Wait-Button '^Swatch, 13 windows' 20000)
        foreach ($n in 1..6) {
            try {
                $since = Get-LogLength
                Open-Switcher "thirteen windows, $n"
                $ready = if ((Read-LogSince $since) -match 'Alt\+Tab shown.*? ready_ms=(\d+)') { [int]$Matches[1] }
                Assert ($null -ne $ready -and $ready -lt 120) "$script:prefix ready: thirteen windows, opening $n, ready within 120 ms on this machine without a graphics card ($ready ms)"
            } finally { Close-Switcher }
        }
    } finally { $windows | Stop-Process -Force -ErrorAction SilentlyContinue }
}

# 19 windows, more than some screens have room for: shown in time (KD-358:
# Windows gets the keys after 250 ms), the card on the screen, whole, and the
# chosen window in it, with its picture.
function Test-SwitcherMany([double]$Scale) {
    $exe = Join-Path $work 'Swatch.exe'
    $windows = @()
    try {
        $windows = 1..19 | ForEach-Object { Start-Process $exe -ArgumentList "Many$_", '#2E9E5B' -PassThru }
        [void](Wait-Button '^Swatch, 19 windows' 20000)
        try {
            $since = Get-LogLength
            Open-Switcher 'nineteen windows'
            $shown = if ((Read-LogSince $since) -match 'Alt\+Tab shown.*? shown_ms=(\d+)') { [int]$Matches[1] }
            Assert ($null -ne $shown -and $shown -lt 250) "$script:prefix many: on screen within the 250 ms ($shown ms)"
            1..15 | ForEach-Object { Send-Keys ([byte[]](0x09)); Start-Sleep -Milliseconds 60 }
            Start-Sleep -Milliseconds 600
            Assert (-not ((Read-LogSince $since) -match 'Alt\+Tab went to Windows')) "$script:prefix many: Kaleo's own switcher kept the keys"
            $hwnd = Get-SwitcherHwnd
            $r = Get-WindowRect $hwnd
            $area = Get-WorkArea
            $limit = [math]::Min(1680, ($area.Right - $area.Left) / $Scale - 96) * $Scale
            Assert ($r.Right - $r.Left -le $limit + 2) "$script:prefix many: and no wider than it may be ($($r.Right - $r.Left) of $([int]$limit))"
            Assert ($r.Top -gt $area.Top -and $r.Bottom -lt $area.Bottom) "$script:prefix many: the card is on the screen with room over and under it ($($r.Top) to $($r.Bottom) in $($area.Top) to $($area.Bottom))"
            $selected = New-Object Windows.Automation.PropertyCondition([Windows.Automation.SelectionItemPattern]::IsSelectedProperty, $true)
            $chosen = $Uia::FromHandle($hwnd).FindFirst($Tree::Descendants, $selected)
            Assert ($null -ne $chosen -and $chosen.Current.Name -match '^Many') "$script:prefix many: the 17th window is chosen ($(if ($chosen) { $chosen.Current.Name }))"
            if ($chosen) {
                $c = $chosen.Current.BoundingRectangle
                Assert ($c.Top -ge $r.Top -and $c.Bottom -le $r.Bottom) "$script:prefix many: and in sight ($([int]$c.Top) to $([int]$c.Bottom))"
                $seen = Get-ScreenColour ([int]($c.X + $c.Width / 2)) ([int]($c.Y + $c.Height / 2 + 14 * $Scale))
                Assert (Test-Near $seen '#2E9E5B') "$script:prefix many: with its picture ($(Format-Colour $seen))"
            }
            Save-Popup $hwnd 'g-many'
        } finally { Close-Switcher }
    } finally { $windows | Stop-Process -Force -ErrorAction SilentlyContinue }
}

function Test-Switcher {
    $file = Join-Path $script:DataDir 'settings.json'
    $was = Get-Content $file -Raw
    $settings = $was | ConvertFrom-Json
    $settings | Add-Member -NotePropertyName shortcuts -NotePropertyValue ([pscustomobject]@{ altTab = $true }) -Force
    Set-Content -Path $file -Value ($settings | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM
    try {
        foreach ($tone in 'light', 'dark') {
            Set-Tone $tone
            # The many windows at 150% too, where the fewest rows fit.
            $steps = if ($tone -eq 'dark') { @(100, $Zoom, 150) | Select-Object -Unique } else { @(100, $Zoom) }
            foreach ($percent in $steps) {
                Set-DisplayScale $percent
                $script:prefix = "$percent-$tone-switcher"
                Write-Host "== Alt+Tab switcher at $percent%, $tone"
                $at = Get-LogLength
                $run = Start-Dock $dock
                $notepads = @()
                try {
                    $dpi = [int]($percent * 96 / 100)
                    Wait-Until -TimeoutMs 15000 -What "display scale $percent%" -Condition { [KaleoCi.Native]::GetDpiForWindow((Get-DockHwnd)) -eq $dpi } | Out-Null
                    Wait-Until -TimeoutMs 10000 -What "Kaleo's Alt+Tab on" -Condition { (Read-LogSince $at) -match "shortcuts: Kaleo's Alt\+Tab is on" } | Out-Null
                    Wait-Until -TimeoutMs 10000 -What 'tooltips ready' -Condition { (Read-LogSince $at) -match 'tooltips ready' } | Out-Null
                    # First: every icon is still new to the page.
                    if ($percent -eq $Zoom -and $tone -eq 'dark') { Test-SwitcherReady }
                    if ($percent -in 100, $Zoom) {
                        $notepads = 1..3 | ForEach-Object { Start-Process notepad -PassThru }
                        [void](Wait-Button '^Notepad, 3 windows')
                        try {
                            Open-Switcher 'the default state'
                            Save-Switcher 'a-default'
                            Send-Text 'note'
                            Save-Switcher 'b-filtering'
                        } finally { Close-Switcher }
                        try {
                            Open-Switcher 'no match'
                            Send-Text 'qwzx'
                            Save-Switcher 'c-no-match'
                        } finally { Close-Switcher }
                        Test-SwitcherOver 'white' '#FFFFFF'
                        Test-SwitcherOver 'black' '#000000'
                        $notepads | Stop-Process -Force -ErrorAction SilentlyContinue
                        Test-SwitcherPictures ($percent / 100)
                    }
                    if ($tone -eq 'dark') { Test-SwitcherMany ($percent / 100) }
                } catch {
                    Assert $false "$script:prefix $($_.Exception.Message)"
                    (Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'shortcuts|switcher|WARN' } | Select-Object -Last 12 | ForEach-Object { Write-Host "  log | $($_.Trim())" }
                } finally {
                    $notepads | Stop-Process -Force -ErrorAction SilentlyContinue
                    Move-Pointer 0 0
                    Stop-Dock $dock $run.Process
                }
            }
        }
    } finally {
        Set-Content -Path $file -Value $was -Encoding utf8NoBOM -NoNewline
        Set-DisplayScale 100
    }
}

# --- More apps than fit ------------------------------------------------------

# Whether the list's rows are the pins in $Rest, in that order, and then
# only apps that run ("Terminal, running, in front").
function Split-MoreRows([string[]]$Rows, [string[]]$Rest) {
    $first = @($Rows | Select-Object -First $Rest.Count)
    $others = @($Rows | Select-Object -Skip $Rest.Count)
    return [pscustomobject]@{
        Pins = ($first -join '|') -ceq ($Rest -join '|')
        Others = @($others | Where-Object { $_ -notmatch ', (running|\d+ windows)\b' -or $_ -match '^Pin\d\d\b' }).Count -eq 0
    }
}

# KD-072: at 150% with more apps than the dock has room for, the ones
# without room are behind a "More apps" button at the end of the list, and
# the tray and the clock are whole and inside the glass. 60 pins fill the
# long edges (their slots used to stop shrinking at half size, and the
# clock went off the end); on a side of a 1080 px screen 16 do.
function Test-MoreApps {
    $file = Join-Path $script:DataDir 'settings.json'
    $was = Get-Content $file -Raw
    $edges = [ordered]@{ bottom = 60; left = 16; right = 16 }
    try {
        Set-Tone 'light'
        Set-DisplayScale 150
        foreach ($edge in $edges.Keys) {
            $count = $edges[$edge]
            $script:prefix = "150-light-more-$edge"
            Write-Host "== $count apps at 150%, $edge edge"
            $pins = @(1..$count | ForEach-Object {
                    $name = 'Pin{0:00}' -f $_
                    $exe = Join-Path $work "$name.exe"
                    Copy-Item (Join-Path $env:SystemRoot 'System32\notepad.exe') $exe -Force
                    @{ name = $name; identity = @{ exe = $exe }; launch = @{ kind = 'exe'; path = $exe } }
                })
            $settings = $was | ConvertFrom-Json
            $settings.apps | Add-Member -NotePropertyName pinned -NotePropertyValue $pins -Force
            $settings.apps | Add-Member -NotePropertyName importedTaskbarPins -NotePropertyValue $true -Force
            $settings.dock | Add-Member -NotePropertyName edge -NotePropertyValue $edge -Force
            Set-Content -Path $file -Value ($settings | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM
            $at = Get-LogLength
            $run = Start-Dock $dock
            try {
                Wait-Until -TimeoutMs 15000 -What 'display scale 150%' -Condition { [KaleoCi.Native]::GetDpiForWindow((Get-DockHwnd)) -eq 144 } | Out-Null
                Wait-Until -TimeoutMs 10000 -What 'menus and tooltips ready' -Condition { (Read-LogSince $at) -match 'tooltips ready' } | Out-Null
                Move-Pointer 0 0
                [void](Wait-Button '^Pin01, ')
                [void](Wait-Button '^\d{1,2}:\d\d')
                Start-Sleep -Milliseconds 500
                Save-Dock 'a-rest'
                $side = $edge -in 'left', 'right'
                $near = { param($r) if ($side) { $r.Top } else { $r.Left } }
                $far = { param($r) if ($side) { $r.Bottom } else { $r.Right } }
                $glass = Get-DockGlassRect
                $buttons = @(Get-DockButtons)
                $shown = @($buttons | Where-Object { $_.Current.Name -match '^Pin\d\d, ' })
                $more = $buttons | Where-Object { $_.Current.Name -match '^More apps, ' } | Select-Object -First 1
                $clock = $buttons | Where-Object { $_.Current.Name -match '^\d{1,2}:\d\d' } | Select-Object -First 1
                $c = $clock.Current.BoundingRectangle
                Assert ((& $far $c) -le (& $far $glass) + 1) "$script:prefix the clock ends inside the glass ($(& $far $c); glass to $(& $far $glass))"
                $lastApp = ($shown + $more | Where-Object { $_ } | ForEach-Object { & $far $_.Current.BoundingRectangle } | Measure-Object -Maximum).Maximum
                # What comes after the apps: every other button but Start and Search.
                $after = @($buttons | Where-Object { $_.Current.Name -notmatch '^(Pin\d\d, |More apps, |Start$|Search$)' })
                $tray = ($after | ForEach-Object { & $near $_.Current.BoundingRectangle } | Measure-Object -Minimum).Minimum
                Assert ($lastApp -le $tray + 1) "$script:prefix the apps end before the tray ($lastApp; tray from $tray)"
                $slots = @($shown | ForEach-Object { $r = $_.Current.BoundingRectangle; if ($side) { $r.Height } else { $r.Width } })
                $least = ($slots | Measure-Object -Minimum).Minimum
                Assert ($least -ge 34 * 1.5 - 1) "$script:prefix every app is as large as on an S dock or larger, 34 px (KD-336) ($least physical px)"
                Assert ($null -ne $more) "$script:prefix a More apps button ($($shown.Count) of $count apps in the dock)"
                if ($more) {
                    $said = $more.Current.Name
                    $m = Get-Centre $more
                    $since = Get-LogLength
                    Send-Click $m.X $m.Y
                    $rows = @(Wait-Menu $since)
                    # The pins without room in their order, then the apps that
                    # run without a pin: this job's own terminal is one.
                    $rest = @($pins | Select-Object -Skip $shown.Count | ForEach-Object { $_.name })
                    $split = Split-MoreRows $rows $rest
                    Assert $split.Pins "$script:prefix it lists every pin without room, in order ($($rest.Count) of them; rows: $($rows -join ' | '))"
                    Assert $split.Others "$script:prefix after the pins it lists only apps that are running ($($rows.Count - $rest.Count): $(@($rows | Select-Object -Skip $rest.Count) -join ' | '))"
                    Assert ($said -match "^More apps, $($rows.Count)\b") "$script:prefix it counts the rows it lists ('$said', $($rows.Count) rows)"
                    Move-Pointer 0 0
                    Start-Sleep -Milliseconds 400
                    Save-Popup (Get-MenuWindow) 'b-open'
                    # KD-085: open, it follows the dock. The last pin goes,
                    # as in Settings, and so does its row.
                    $settings.apps.pinned = @($pins | Select-Object -SkipLast 1)
                    Set-Content -Path $file -Value ($settings | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM
                    $gone = 'Pin{0:00}' -f $count
                    Wait-Until -TimeoutMs 5000 -What "the row of $gone gone from the open list" -Condition {
                        (Test-MenuShown) -and $gone -notin @(Get-MenuRows | ForEach-Object { $_.Current.Name })
                    } | Out-Null
                    Assert $true "$script:prefix the open list drops the row of a pin that went ('$gone')"
                    Send-Keys ([byte[]](0x1B))
                    Wait-Until -TimeoutMs 3000 -What 'the list closed by Esc' -Condition { -not (Test-MenuShown) } | Out-Null
                }
            } catch {
                Assert $false "$script:prefix $($_.Exception.Message)"
                (Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'apps|menu|WARN' } | Select-Object -Last 12 | ForEach-Object { Write-Host "  log | $($_.Trim())" }
            } finally {
                Move-Pointer 0 0
                Stop-Dock $dock $run.Process
            }
        }
    } finally {
        Set-Content -Path $file -Value $was -Encoding utf8NoBOM -NoNewline
        Set-DisplayScale 100
    }
}

# The dock on the top, left and right edges (Figma 475:28474), from the
# bench build's tray sample, with a Focus ring, the weather and CPU docked:
# at rest, then with its previews, the app's menu, a tooltip, search and
# the clock's panel open. Each opens toward the screen, the flyout gap off
# the glass and 8 px inside the screen; windows keep clear of the dock on
# its new edge; and quitting brings the taskbar back.
function Assert-OpensFrom([string]$Edge, [IntPtr]$Hwnd, $Glass, [double]$Scale, [string]$What) {
    $r = Get-WindowRect $Hwnd
    $screen = Get-MonitorRect (Get-DockHwnd)
    $gap = Get-FlyoutGap $Scale
    $away = Get-GapToGlass $Edge $Glass $r
    Assert ([math]::Abs($away - $gap) -le 1) "$script:prefix $What opens $gap px off the glass ($away px; $($r.Left),$($r.Top)-$($r.Right),$($r.Bottom))"
    $side = [int][math]::Round(8 * $Scale) - 1
    Assert ($r.Left -ge $screen.Left + $side -and $r.Top -ge $screen.Top + $side -and $r.Right -le $screen.Right - $side -and $r.Bottom -le $screen.Bottom - $side) "$script:prefix $What is all on the screen"
}

# Where windows may go beside the dock, against the glass's inner side.
function Assert-KeptClear([string]$Edge, $Glass) {
    $side = switch ($Edge) { 'bottom' { 'Bottom', 'Top' } 'top' { 'Top', 'Bottom' } 'left' { 'Left', 'Right' } 'right' { 'Right', 'Left' } }
    $script:keptAt = $null
    try {
        Wait-Until -TimeoutMs 4000 -What 'the work area' -Condition {
            $script:keptAt = (Get-WorkArea).($side[0])
            [math]::Abs($script:keptAt - $Glass.($side[1])) -le 1
        } | Out-Null
    } catch { }
    Assert ([math]::Abs($script:keptAt - $Glass.($side[1])) -le 1) "$script:prefix windows keep clear of the dock on the $Edge edge (work area $($side[0]) $script:keptAt, glass $($side[1]) $($Glass.($side[1])))"
}

function Test-DockEdges {
    if (-not $BenchDir) { Write-Host '== Dock on other edges: no bench build given, skipped'; return }
    $bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
    $file = Join-Path $script:DataDir 'settings.json'
    $was = Get-Content $file -Raw
    try {
        $settings = $was | ConvertFrom-Json
        $settings.widgets = [pscustomobject]@{
            items = @(
                [pscustomobject]@{ id = 1; kind = 'focus'; size = 'S'; x = 24; y = 24 }
                [pscustomobject]@{ id = 2; kind = 'weather'; size = 'S'; x = 204; y = 24 }
                [pscustomobject]@{ id = 3; kind = 'cpu'; size = 'S'; x = 384; y = 24 }
            )
            dock = @(1, 2, 3)
        }
        Set-Content -Path $file -Value ($settings | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM
        foreach ($tone in 'light', 'dark') {
            Set-Tone $tone
            foreach ($percent in 100, $Zoom) {
                Set-DisplayScale $percent
                foreach ($edge in 'top', 'left', 'right') {
                    $script:prefix = "$percent-$tone-edge-$edge"
                    Write-Host "== Dock on the $edge edge at $percent%, $tone"
                    # One edge that fails is one FAIL; the others still run.
                    try {
                        Set-DockEdge $edge
                        Save-DockOnEdge $bench $edge $percent
                    } catch { Assert $false "$script:prefix`: $($_.Exception.Message)" }
                }
            }
        }
        Set-Tone 'light'
        Set-DisplayScale 100
        Set-DockEdge 'bottom'
        Test-EdgeChange $bench
    } finally {
        Set-Content -Path $file -Value $was -Encoding utf8NoBOM -NoNewline
        Set-DisplayScale 100
    }
}

function Save-DockOnEdge([string]$Exe, [string]$Edge, [int]$Percent) {
    $scale = $Percent / 100
    $env:KALEO_TRAY_SAMPLE = New-TraySample 82 $false $false @{ state = 'connected'; name = 'Home'; bars = 4 } 64 $false $false 'en-GB' $false
    $at = Get-LogLength
    $run = Start-Dock $Exe 'renderer-limit'
    Remove-Item Env:\KALEO_TRAY_SAMPLE -ErrorAction SilentlyContinue
    $notepads = @()
    try {
        $dpi = [int]($Percent * 96 / 100)
        Wait-Until -TimeoutMs 15000 -What "display scale $Percent%" -Condition { [KaleoCi.Native]::GetDpiForWindow((Get-DockHwnd)) -eq $dpi } | Out-Null
        Wait-Until -TimeoutMs 10000 -What 'panels ready' -Condition { (Read-LogSince $at) -match 'panels ready' } | Out-Null
        $notepads = @((Start-Process notepad -PassThru), (Start-Process notepad -PassThru))
        [void](Wait-Button '^Notepad, 2 windows')
        [void](Wait-Button '^Focus ')
        Move-Pointer 0 0
        Start-Sleep -Milliseconds 800
        Assert ((Get-DockEdge) -eq $Edge) "$script:prefix the dock starts on the $Edge edge ($(Get-DockEdge))"
        Assert (-not (Test-TaskbarVisible)) "$script:prefix the taskbar is hidden"
        # The glass, not the window: that reaches the screen's edge, gap and all.
        $glass = Get-DockGlassRect
        $screen = Get-MonitorRect (Get-DockHwnd)
        $deep = if ($Edge -eq 'top') { $glass.Bottom - $glass.Top } else { $glass.Right - $glass.Left }
        Assert ([math]::Abs($deep - [math]::Round(62 * $scale)) -le 1) "$script:prefix the glass is 62 px deep ($deep px)"
        $off = switch ($Edge) { 'top' { $glass.Top - $screen.Top } 'left' { $glass.Left - $screen.Left } 'right' { $screen.Right - $glass.Right } }
        $win = Get-WindowRect (Get-DockHwnd)
        Assert ([math]::Abs($off - [math]::Round($script:EdgeGapDip * $scale)) -le 1) "$script:prefix the glass is $script:EdgeGapDip px from the edge at 100% ($off px; glass $($glass.Left),$($glass.Top)-$($glass.Right),$($glass.Bottom), dock window $($win.Left),$($win.Top)-$($win.Right),$($win.Bottom), screen $($screen.Left),$($screen.Top)-$($screen.Right),$($screen.Bottom))"
        Assert-KeptClear $Edge $glass
        # Never a verdict, only a note: what the dock's page measured of
        # itself in its window (KD-265). Run 51752052594 read 78 px deep
        # and 9 px from the right edge at 125%, where 10 is meant, and
        # these numbers were in the dock's log only.
        (Read-LogSince 0) -split "`n" | Where-Object { $_ -match 'dock: the page in its window' } | Select-Object -Last 1 | ForEach-Object { Write-Host "  $script:prefix log | $($_.Trim())" }
        Save-Region ($glass.Left - 24) ($glass.Top - 24) ($glass.Right + 24) ($glass.Bottom + 24) "$script:prefix-a-rest"

        $c = Get-Centre (Wait-Button '^Notepad, 2 windows')
        Move-Pointer $c.X $c.Y
        Wait-Until -TimeoutMs 4000 -What 'previews' -Condition { $p = Get-PreviewHwnd; $p -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($p) } | Out-Null
        Start-Sleep -Milliseconds 500
        Assert-OpensFrom $Edge (Get-PreviewHwnd) $glass $scale 'the previews'
        Save-Popup (Get-PreviewHwnd) 'b-previews'
        Move-Pointer 0 0
        Start-Sleep -Milliseconds 700

        $c = Get-Centre (Wait-Button '^Notepad, ')
        [void](Open-ContextMenu $c.X $c.Y)
        Start-Sleep -Milliseconds 300
        Assert-OpensFrom $Edge (Get-MenuWindow) $glass $scale "the app's menu"
        Save-Popup (Get-MenuWindow) 'c-app-menu'
        Send-Keys ([byte[]](0x1B))
        Move-Pointer 0 0
        Start-Sleep -Milliseconds 400

        $c = Get-Centre (Wait-Button '^Start$')
        Move-Pointer $c.X $c.Y
        Wait-Until -TimeoutMs 4000 -What 'the Start tooltip' -Condition { Test-FlyoutShown } | Out-Null
        Start-Sleep -Milliseconds 300
        Assert-OpensFrom $Edge (Get-FlyoutHwnd) $glass $scale 'the tooltip'
        Save-Popup (Get-FlyoutHwnd) 'd-tooltip'
        Move-Pointer 0 0
        Start-Sleep -Milliseconds 400

        try {
            Open-Search "the $Edge edge"
            Start-Sleep -Milliseconds 400
            Assert-OpensFrom $Edge (Get-SearchHwnd) $glass $scale 'search'
            Save-Search 'e-search'
        } finally { Close-Search }
        Start-Sleep -Milliseconds 400

        $c = Get-Centre (Wait-Button '^\d{1,2}:\d{2}, ')
        $since = Get-LogLength
        Send-Click $c.X $c.Y
        Wait-Until -TimeoutMs 5000 -What 'the clock panel' -Condition { ((Read-LogSince $since) -match 'panels: opened') -and (Test-PanelShown) } | Out-Null
        Move-Pointer 0 0
        Start-Sleep -Milliseconds 400
        Assert-OpensFrom $Edge (Get-PanelHwnd) $glass $scale "the clock's panel"
        Save-Popup (Get-PanelHwnd) 'f-clock'
        Send-Keys ([byte[]](0x1B))
        Start-Sleep -Milliseconds 400
    } catch {
        Assert $false "$script:prefix`: $($_.Exception.Message)"
        Get-DockButtons | ForEach-Object { Write-Host "  button: $($_.Current.Name)" }
        (Read-LogSince $at) -split "`n" | Where-Object { $_.Trim() } | Select-Object -Last 15 | ForEach-Object { Write-Host "  log | $($_.Trim())" }
    } finally {
        $notepads | Stop-Process -Force -ErrorAction SilentlyContinue
        Move-Pointer 0 0
        Stop-Dock $Exe $run.Process
    }
    Wait-Until -TimeoutMs 5000 -What 'the taskbar back after a quit' -Condition { Test-TaskbarVisible } | Out-Null
}

# Moved while it runs, round every edge and back: the glass and the space
# windows keep clear arrive together, and the old edge gives its space back.
function Test-EdgeChange([string]$Exe) {
    $script:prefix = 'edge-change'
    Write-Host '== The dock moved to each edge while it runs'
    $at = Get-LogLength
    $run = Start-Dock $Exe 'renderer-limit'
    try {
        [void](Wait-Button '^Start$')
        $full = Get-MonitorRect (Get-DockHwnd)
        foreach ($edge in 'left', 'top', 'right', 'bottom') {
            Set-DockEdge $edge
            Start-Sleep -Milliseconds 400
            Assert-KeptClear $edge (Get-DockWindowRect)
            $area = Get-WorkArea
            $taken = @('Left', 'Top', 'Right', 'Bottom' | Where-Object { $area.$_ -ne $full.$_ })
            Assert ($taken.Count -eq 1) "$script:prefix only the $edge edge keeps space for the dock (kept: $($taken -join ', '))"
            Assert (-not (Test-TaskbarVisible)) "$script:prefix the taskbar stays hidden on the $edge edge"
        }
        $log = Read-LogSince $at
        $paused = [regex]::Matches($log, 'the taskbar keeps coming back|the dock band keeps being moved')
        Assert ($paused.Count -eq 0) "$script:prefix moving the dock round never makes it stop hiding the taskbar or placing itself ($(@($paused | ForEach-Object Value | Select-Object -Unique) -join '; '))"
        if ($paused.Count) {
            $log -split "`n" | Where-Object { $_ -match 'taskbar|band|dock:|WARN' } | Select-Object -Last 60 | ForEach-Object { Write-Host "  log | $($_.Trim())" }
        }
    } catch {
        Assert $false "$script:prefix`: $($_.Exception.Message)"
    } finally { Stop-Dock $Exe $run.Process }
    Start-Sleep -Seconds 1
    Assert (Test-TaskbarVisible) "$script:prefix the taskbar is back after a quit"
}

# --- Windows' text size -----------------------------------------------------

# Settings, Accessibility, Text size: the value, then WM_SETTINGCHANGE to
# every window. 100 is no value at all, as on a PC where nobody touched it.
$script:textKey = 'HKCU:\Software\Microsoft\Accessibility'
function Set-TextSize([int]$Percent) {
    if ($Percent -eq 100) {
        Remove-ItemProperty -Path $script:textKey -Name TextScaleFactor -ErrorAction SilentlyContinue
    } else {
        if (-not (Test-Path $script:textKey)) { New-Item -Path $script:textKey -Force | Out-Null }
        Set-ItemProperty -Path $script:textKey -Name TextScaleFactor -Value $Percent -Type DWord
    }
    $result = [UIntPtr]::Zero
    [void][KaleoCi.Design]::SendMessageTimeoutW([IntPtr]0xFFFF, 0x001A, [UIntPtr]::Zero, 'Accessibility', 2, 5000, [ref]$result)
}

# Every button of a window that shows, and those of them that are not wholly
# inside it. UI Automation gives screen pixels, so a page drawn larger than
# its window shows here.
function Get-ButtonsIn([IntPtr]$Hwnd) {
    $win = Get-WindowRect $Hwnd
    $button = New-Object Windows.Automation.PropertyCondition($Uia::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
    foreach ($found in $Uia::FromHandle($Hwnd).FindAll($Tree::Descendants, $button)) {
        $r = $found.Current.BoundingRectangle
        # One that is scrolled out of view may have no place at all.
        if ($r.IsEmpty) { [pscustomobject]@{ Name = $found.Current.Name; In = $false; Right = $true; Width = 0; Height = 0; At = 'nowhere' }; continue }
        [pscustomobject]@{
            Name = $found.Current.Name
            Width = $r.Width
            Height = $r.Height
            # Cut at the side: no page of ours scrolls that way.
            Right = $r.Left -ge $win.Left - 1 -and $r.Right -le $win.Right + 1
            In = $r.Left -ge $win.Left - 1 -and $r.Right -le $win.Right + 1 -and $r.Top -ge $win.Top - 1 -and $r.Bottom -le $win.Bottom + 1
            At = "$([int]$r.Left),$([int]$r.Top)-$([int]$r.Right),$([int]$r.Bottom)"
        }
    }
}

# What must not grow: the dock's window and glass, its Start tile and its menu.
function Get-FixedSizes([string]$What) {
    $sizes = [ordered]@{}
    $frame = Get-DockWindowFrame
    $sizes['dock window'] = "$($frame.Right - $frame.Left) x $($frame.Bottom - $frame.Top)"
    $glass = Get-DockGlassRect
    $sizes['dock glass'] = if ($glass) { "$($glass.Right - $glass.Left) x $($glass.Bottom - $glass.Top)" } else { 'not found' }
    $start = (Wait-Button '^Start$').Current.BoundingRectangle
    $sizes['Start tile'] = "$([math]::Round($start.Width)) x $([math]::Round($start.Height))"
    $out = @(Get-ButtonsIn (Get-DockHwnd) | Where-Object { -not $_.In })
    $sizes['tiles cut'] = "$($out.Count)"
    $at = Get-DockEmptyPoint
    [void](Open-ContextMenu $at.X $at.Y)
    $menu = Get-WindowRect (Get-MenuWindow)
    $sizes['dock menu'] = "$($menu.Right - $menu.Left) x $($menu.Bottom - $menu.Top)"
    # Closed before anything else is clicked: a second right-click on a menu
    # that is still open closes it, as it should, and no new one comes
    # (KD-319). An Esc the menu didn't take is said, with the app's menu
    # lines, and sent once more.
    Start-Sleep -Milliseconds 300
    $esc = Get-LogLength
    Send-Keys ([byte[]](0x1B))
    $closed = { $w = Get-MenuWindow; $w -eq [IntPtr]::Zero -or -not [KaleoCi.Native]::IsWindowVisible($w) }
    try {
        Wait-Until -TimeoutMs 2000 -What 'the dock menu closing on Esc' -Condition $closed | Out-Null
    } catch {
        Assert $false "$script:prefix the dock menu closes on one Esc"
        (Read-LogSince $esc) -split "`n" | Where-Object { $_ -match 'menus:|keyboard' } | ForEach-Object { Write-Host "  app log: $_" }
        Send-Keys ([byte[]](0x1B))
        Wait-Until -TimeoutMs 2000 -What 'the dock menu closing on a second Esc' -Condition $closed | Out-Null
    }
    Write-Host "  $What`: $(($sizes.GetEnumerator() | ForEach-Object { "$($_.Key) $($_.Value)" }) -join '; ')"
    return $sizes
}

# A window of ours that is wide and tall as asked (at most the screen), with
# every button this text size must leave in view inside it.
function Assert-Reads([string]$Title, [double]$Scale, [double]$Width, [string[]]$InView, [string]$Name, [switch]$SmallScreen) {
    $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, $Title)
    if ($hwnd -eq [IntPtr]::Zero) { Assert $false "$script:prefix $Name is on screen"; return }
    $r = Get-WindowRect $hwnd
    $screen = Get-MonitorRect $hwnd
    $wide = [math]::Min($Width * $Scale, $screen.Right - $screen.Left)
    $got = $r.Right - $r.Left
    $size = "$got x $($r.Bottom - $r.Top)"
    if ($Name -like 'license*') { Assert ([math]::Abs($got - $wide) -le 2) "$script:prefix $Name is $([int]$wide) px wide ($size)" }
    else { Assert ($got -le $wide + 2 -and $got -ge [math]::Min($wide, $screen.Right - $screen.Left) - 26 * $Scale) "$script:prefix $Name is as wide as asked or as the screen ($size, asked $([int]$wide))" }
    Assert ($r.Left -ge $screen.Left -and $r.Top -ge $screen.Top -and $r.Right -le $screen.Right -and $r.Bottom -le $screen.Bottom) "$script:prefix $Name is all on the screen ($($r.Left),$($r.Top)-$($r.Right),$($r.Bottom))"
    $buttons = @(Get-ButtonsIn $hwnd)
    $cut = @($buttons | Where-Object { -not $_.Right } | ForEach-Object { "$($_.Name) at $($_.At)" })
    Assert ($buttons.Count -gt 0 -and $cut.Count -eq 0) "$script:prefix $Name`: none of its $($buttons.Count) buttons is cut at the side ($($cut -join '; '))"
    foreach ($want in $InView) {
        $one = $buttons | Where-Object { $_.Name -eq $want } | Select-Object -First 1
        Assert ($one -and $one.In) "$script:prefix $Name`: $want is in view ($(if ($one) { $one.At } else { 'not found' }))"
    }
    # The page's own scale: its close button is 32 by 32 in both windows. On
    # a small screen it grows as far as the page still fits.
    $close = $buttons | Where-Object { $_.Name -eq 'Close' } | Select-Object -First 1
    if ($close) {
        $least = if ($SmallScreen) { 32 } else { 32 * $Scale - 1.5 }
        Assert ($close.Width -ge $least -and $close.Width -le 32 * $Scale + 1.5 -and [math]::Abs($close.Width - $close.Height) -le 1.5) "$script:prefix $Name`: its close button is drawn at $([int]($Scale * 100))% ($([math]::Round($close.Width, 1)) x $([math]::Round($close.Height, 1)))"
    }
    Save-Region ($r.Left - 8) ($r.Top - 8) ($r.Right + 8) ($r.Bottom + 8) "$script:prefix-$Name"
}

function Open-FromDock([string]$Entry, [string]$Title) {
    $at = Get-DockEmptyPoint
    [void](Open-ContextMenu $at.X $at.Y)
    Invoke-MenuItem $Entry
    Wait-Until -TimeoutMs 10000 -What "the window '$Title'" -Condition {
        $w = [KaleoCi.Native]::FindWindowW([NullString]::Value, $Title)
        $w -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($w)
    } | Out-Null
    Move-Pointer 0 0
    Start-Sleep -Milliseconds 800
}

# Settings is open: its page Dock with the row Island (KD-419) in sight.
function Save-SettingsIsland {
    $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock settings')
    $named = { param([string]$Name) New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, $Name) }
    $page = $Uia::FromHandle($hwnd).FindAll($Tree::Descendants, (& $named 'Dock')) |
        Where-Object { $_.Current.ControlType -eq [Windows.Automation.ControlType]::Button } | Select-Object -First 1
    if ($null -eq $page) { Assert $false "$script:prefix settings-dock: the page Dock is in the list"; return }
    $page.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    $script:choice = $null
    try {
        Wait-Until -TimeoutMs 5000 -What 'the row Island' -Condition {
            $script:choice = $Uia::FromHandle($hwnd).FindFirst($Tree::Descendants, (& $named 'Automatic'))
            $null -ne $script:choice
        } | Out-Null
    } catch { Assert $false "$script:prefix settings-dock: the row Island is on the page Dock"; return }
    $scroll = $null
    if ($script:choice.TryGetCurrentPattern([Windows.Automation.ScrollItemPattern]::Pattern, [ref]$scroll)) { $scroll.ScrollIntoView() }
    Start-Sleep -Milliseconds 600
    $r = Get-WindowRect $hwnd
    $at = $script:choice.Current.BoundingRectangle
    Assert (-not $at.IsEmpty -and $at.Top -ge $r.Top -and $at.Bottom -le $r.Bottom) "$script:prefix settings-dock: the row Island is in sight ($([int]$at.Top)-$([int]$at.Bottom) in $($r.Top)-$($r.Bottom))"
    Save-Region ($r.Left - 8) ($r.Top - 8) ($r.Right + 8) ($r.Bottom + 8) "$script:prefix-settings-dock"
}

# KD-144: the dock, its menus and the desktop keep the monitor's scale
# whatever Windows' text size, as the taskbar does; the license window,
# Settings and Kaleo's questions grow with it, are never larger than the
# screen, and keep what there is to press in view. At a start with 150% and
# 200%, and changed while both windows are open. On a small screen too.
function Test-TextSize {
    Set-Tone 'light'
    Set-DisplayScale 100
    $license = @('Close', 'Activate', 'Buy a license', 'Contact support')
    $script:prefix = 'text-100'
    Set-TextSize 100
    $fixed = $null
    foreach ($percent in 100, 150, 200) {
        $script:prefix = "text-$percent"
        Write-Host "== Text size $percent% at the start"
        Set-TextSize $percent
        $at = Get-LogLength
        $run = Start-Dock $dock
        try {
            Wait-Until -TimeoutMs 10000 -What 'menus and tooltips ready' -Condition { (Read-LogSince $at) -match 'tooltips ready' } | Out-Null
            $said = (Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'page scale: starts' } | Select-Object -First 1
            Assert ("$said" -match "text_size=$($percent / 100)\b") "$script:prefix`: the app read Windows' text size ($("$said".Trim()))"
            $sizes = Get-FixedSizes "start at $percent%"
            if ($percent -eq 100) { $fixed = $sizes }
            else {
                foreach ($name in $fixed.Keys) { Assert ($sizes[$name] -eq $fixed[$name]) "$script:prefix $name`: $($sizes[$name]), as at 100%: $($fixed[$name])" }
                Save-Dock 'dock' 24
            }
            Open-FromDock 'Enter license key' 'Kaleo Dock license'
            Assert-Reads 'Kaleo Dock license' ($percent / 100) 440 $license 'license'
            Send-Keys @(0x1B)
            Open-FromDock 'Settings' 'Kaleo Dock settings'
            Assert-Reads 'Kaleo Dock settings' ($percent / 100) 960 @('Close', 'Minimise', 'General') 'settings'
            if ($percent -eq 100) { Save-SettingsIsland }
        } catch {
            Assert $false "$script:prefix`: $($_.Exception.Message)"
        } finally { Stop-Dock $dock $run.Process }
    }

    # The same two windows in Dark, at the same text sizes: until
    # KD-371 no picture showed Settings in Dark.
    foreach ($percent in 100, 150, 200) {
        $script:prefix = "text-$percent-dark"
        Write-Host "== Text size $percent% in Dark"
        Set-Tone 'dark'
        Set-KaleoTone 'dark'
        Set-TextSize $percent
        $at = Get-LogLength
        $run = Start-Dock $dock
        try {
            Wait-Until -TimeoutMs 10000 -What 'menus and tooltips ready' -Condition { (Read-LogSince $at) -match 'tooltips ready' } | Out-Null
            foreach ($window in @(
                    @{ Entry = 'Enter license key'; Title = 'Kaleo Dock license'; Width = 440; InView = $license; Name = 'license' },
                    @{ Entry = 'Settings'; Title = 'Kaleo Dock settings'; Width = 960; InView = @('Close', 'Minimise', 'General'); Name = 'settings' })) {
                Open-FromDock $window.Entry $window.Title
                if ($window.Name -eq 'settings') { Assert-SettingsTone $at 'Dark' }
                Assert-Reads $window.Title ($percent / 100) $window.Width $window.InView $window.Name
                Assert-CardReads (Get-WindowRect ([KaleoCi.Native]::FindWindowW([NullString]::Value, $window.Title))) 'dark' $window.Name
                if ($window.Name -eq 'settings' -and $percent -eq 100) { Save-SettingsIsland }
                Send-Keys @(0x1B)
            }
        } catch {
            Assert $false "$script:prefix`: $($_.Exception.Message)"
        } finally { Stop-Dock $dock $run.Process }
    }
    Set-Tone 'light'
    Set-KaleoTone 'auto'

    Write-Host '== Text size changed while the dock, Settings and the license window are open'
    Set-TextSize 100
    $run = Start-Dock $dock
    try {
        $script:prefix = 'text-live'
        Wait-DockScale 100
        Open-FromDock 'Settings' 'Kaleo Dock settings'
        Open-FromDock 'Enter license key' 'Kaleo Dock license'
        foreach ($percent in 150, 200, 100) {
            $script:prefix = "text-live-$percent"
            $since = Get-LogLength
            Set-TextSize $percent
            try {
                Wait-Until -TimeoutMs 10000 -What "the app told of $percent%" -Condition { (Read-LogSince $since) -match "page scale: the text size changed.*text_size=$($percent / 100)\b|text_size=$($percent / 100)\b.*the text size changed" } | Out-Null
            } catch { Assert $false "$script:prefix`: $($_.Exception.Message)" }
            Start-Sleep -Milliseconds 1200
            Assert-Reads 'Kaleo Dock license' ($percent / 100) 440 $license 'license'
            Assert-Reads 'Kaleo Dock settings' ($percent / 100) 960 @('Close', 'Minimise', 'General') 'settings'
            $sizes = Get-FixedSizes "changed to $percent%"
            foreach ($name in $fixed.Keys) { Assert ($sizes[$name] -eq $fixed[$name]) "$script:prefix $name`: $($sizes[$name]), as at 100%: $($fixed[$name])" }
        }
    } catch {
        Assert $false "$script:prefix`: $($_.Exception.Message)"
    } finally { Stop-Dock $dock $run.Process }

    # 200% on a laptop's screen: the license window is as tall as the screen
    # lets it be and its middle scrolls.
    $script:prefix = 'text-200-small-screen'
    Write-Host '== Text size 200% on 1280 x 720'
    Set-TextSize 200
    [void](Set-DisplayResolution 1280 720)
    $run = $null
    try {
        $run = Start-Dock $dock
        Start-Sleep -Seconds 2
        Open-FromDock 'Enter license key' 'Kaleo Dock license'
        $r = Get-WindowRect ([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock license'))
        # The dock's band is taken off the screen, so the room is less than 720.
        Assert-Reads 'Kaleo Dock license' (($r.Right - $r.Left) / 440) 440 $license 'license'
        Assert (($r.Right - $r.Left) -gt 660) "$script:prefix license still grew past 150% ($($r.Right - $r.Left) px wide)"
        Send-Keys @(0x1B)
        Open-FromDock 'Settings' 'Kaleo Dock settings'
        Assert-Reads 'Kaleo Dock settings' 2 960 @('Close', 'Minimise', 'General') 'settings' -SmallScreen
    } catch {
        Assert $false "$script:prefix`: $($_.Exception.Message)"
    } finally {
        if ($run) { Stop-Dock $dock $run.Process }
        [void](Set-DisplayResolution 1920 1080)
        Set-TextSize 100
    }
    Test-ToastTextSize
}

# Kaleo's questions show as toasts: 360 wide, times the text size.
function Test-ToastTextSize {
    if (-not $BenchDir) { Write-Host '== Toast at a text size: no bench build given, skipped'; return }
    $bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
    $script:prefix = 'text-150-toast'
    Write-Host '== A toast at text size 150%'
    Set-TextSize 150
    $at = Get-LogLength
    $run = Start-Dock $bench 'renderer-limit,toast-cue'
    try {
        Wait-Until -TimeoutMs 120000 -What 'the bench waiting for toast cues' -Condition { (Read-LogSince $at) -match 'bench: waiting for toast cues' } | Out-Null
        $since = Get-LogLength
        $cue = [Threading.EventWaitHandle]::OpenExisting('Local\KaleoBench.Toast')
        try { [void]$cue.Set() } finally { $cue.Dispose() }
        Wait-Until -TimeoutMs 30000 -What "the toast's box in the log" -Condition { (Read-LogSince $since) -match 'toast: box' } | Out-Null
        Start-Sleep -Milliseconds 500
        $line = @((Read-LogSince $since) -split "`n" | Where-Object { $_ -match 'toast: box' })[-1]
        if ("$line" -match 'left=(-?\d+) top=(-?\d+) right=(-?\d+) bottom=(-?\d+)') {
            $left = [int]$Matches[1]; $top = [int]$Matches[2]; $right = [int]$Matches[3]; $bottom = [int]$Matches[4]
            Assert ([math]::Abs(($right - $left) - 540) -le 2) "$script:prefix is 540 px wide ($($right - $left))"
            $win = Get-WindowRect ([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock toast'))
            Assert ($left -ge $win.Left -and $right -le $win.Right -and $top -ge $win.Top -and $bottom -le $win.Bottom) "$script:prefix is all inside its window ($left,$top-$right,$bottom in $($win.Left),$($win.Top)-$($win.Right),$($win.Bottom))"
            Save-Region ($left - 24) ($top - 24) ($right + 24) ($bottom + 24) $script:prefix
        } else { Assert $false "$script:prefix`: the toast's box in the log" }
    } catch {
        Assert $false "$script:prefix`: $($_.Exception.Message)"
    } finally {
        Stop-Dock $bench $run.Process
        Set-TextSize 100
    }
}

# --- Shots -----------------------------------------------------------------

$null = Install-Dock $Installer
$dock = Find-InstalledDock
$original = Get-DisplayResolution
[void](Set-DisplayResolution 1920 1080)
# The weather starts in the city the PC's time zone is named after. The
# runner is in UTC, which names none: New York's.
$zoneWas = "$(tzutil /g)".Trim()
tzutil /s 'Eastern Standard Time'
if ($LASTEXITCODE) { throw 'tzutil could not set Eastern Standard Time' }
$logStart = Get-LogLength
# The app keeps kaleo.log and kaleo.1.log, 1 MB each, and this job's log
# rolls over more than once: the popups' looks are gathered after every
# part, not read back from the start at the end. A line read twice is
# counted twice, which changes neither check.
$script:looks = [Collections.Generic.List[string]]::new()
$script:looksAt = $logStart
function Save-Looks {
    $now = Get-LogLength
    foreach ($line in ((Read-LogSince $script:looksAt) -split "`n")) {
        if ($line -match 'popup tone: picked') { $script:looks.Add($line) }
    }
    $script:looksAt = $now
}
[KaleoCi.IslandLooks]::Start($script:LogFile, $logStart)
# Shot as on a real PC: animation effects on, so the dock magnifies (the
# runner has them off, which the dock follows as reduced motion).
$animationWas = Get-AnimationEffects
Set-AnimationEffects $true
# Debug lines too: the tooltip's check reads where the core centred it.
$env:KALEO_LOG = 'debug'
Write-Host "Animation effects: $animationWas on this runner, now $(Get-AnimationEffects)"
try {
    foreach ($tone in 'light', 'dark') {
        Set-Tone $tone
        foreach ($percent in 100, $Zoom) {
            Set-DisplayScale $percent
            $script:prefix = "$percent-$tone"
            Write-Host "== $percent% over a $tone wallpaper"
            $at = Get-LogLength
            $run = Start-Dock $dock
            $dpi = [int]($percent * 96 / 100)
            Wait-Until -TimeoutMs 15000 -What "display scale $percent%" -Condition { [KaleoCi.Native]::GetDpiForWindow((Get-DockHwnd)) -eq $dpi } | Out-Null
            Wait-Until -TimeoutMs 10000 -What 'menus and tooltips ready' -Condition { (Read-LogSince $at) -match 'tooltips ready' } | Out-Null
            $registered = (Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'shortcut: focuses the dock' } | Select-Object -First 1
            $shortcut = if ($registered -match 'Ctrl\+Win\+Alt\+D') { [byte[]](0x11, 0x5B, 0x12, 0x44) } else { [byte[]](0x5B, 0x12, 0x44) }
            $apps = @(
                Start-Process (Join-Path $work 'Chat.exe') -ArgumentList "`"$work`"" -PassThru
                Start-Process notepad -PassThru
                Start-Process notepad -PassThru
                Start-Process (Join-Path $work 'Mail.exe') -ArgumentList "`"$work`"" -PassThru
            )
            try {
                $mail = Wait-Button '^Mail, 1 window'
                [void](Wait-Button '^Notepad, 2 windows')
                [void](Wait-Button '^Chat, 1 window')
                Move-Pointer 0 0
                # Notepad can open after Mail and take the front, so put Mail
                # in front, then check the dock follows Windows.
                $mailProcess = $apps[3]
                Wait-Until -TimeoutMs 5000 -What 'Mail window' -Condition { $mailProcess.Refresh(); $mailProcess.MainWindowHandle -ne [IntPtr]::Zero } | Out-Null
                Set-Front $mailProcess.MainWindowHandle
                Wait-Button '^Mail, 1 window, in front' | Out-Null
                Start-Sleep -Milliseconds 600
                Save-Dock 'a-rest-mail-in-front'
                # The glass's top, with the pointer away (on the dock, the
                # window's room for magnified icons shows too).
                $glassTop = (Get-DockWindowRect).Top
                if ($tone -eq 'light') {
                    Test-EdgeCrossings ($percent / 100)
                    Test-ClickAbove ($percent / 100)
                    # The clicks took the front: Mail goes back in front.
                    Set-Front $mailProcess.MainWindowHandle
                    Wait-Button '^Mail, 1 window, in front' | Out-Null
                    Start-Sleep -Milliseconds 300
                }

                # Magnify: the pointer on Mail, the spring settled, before
                # the previews' 400 ms.
                $c = Get-Centre (Wait-Button '^Mail, ')
                Move-Pointer $c.X $c.Y
                Start-Sleep -Milliseconds 300
                Save-Dock 'b-magnify' 48

                # Previews of Notepad's two windows.
                Move-Pointer 0 0
                Start-Sleep -Milliseconds 400
                $c = Get-Centre (Wait-Button '^Notepad, 2 windows')
                Move-Pointer $c.X $c.Y
                Wait-Until -TimeoutMs 4000 -What 'previews' -Condition {
                    $p = Get-PreviewHwnd
                    $p -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($p)
                } | Out-Null
                Start-Sleep -Milliseconds 500
                Save-Popup (Get-PreviewHwnd) 'c-previews'
                $card = Get-WindowRect (Get-PreviewHwnd)
                $gap = Get-FlyoutGap ($percent / 100)
                Write-Host "  $script:prefix previews: $($card.Left),$($card.Top)-$($card.Right),$($card.Bottom); glass top $glassTop"
                Assert ([math]::Abs($card.Bottom - ($glassTop - $gap)) -le 1) "$script:prefix previews end $gap px above the glass"
                Save-PreviewHoverAndPeek (Join-Path $work "wallpaper-$tone.bmp")
                Move-Pointer 0 0
                Start-Sleep -Milliseconds 700

                # Attention: Chat flashes while Mail is in front.
                New-Item -ItemType File -Force -Path (Join-Path $work 'Chat.flash') | Out-Null
                $chat = Wait-Button '^Chat, 1 window, wants attention' 5000
                Start-Sleep -Milliseconds 1100
                $c = Get-Centre $chat
                Save-Dock 'd-attention' 24 $c.X ([int](140 * $percent / 100))

                # The focus ring, straight after the shortcut: no key pressed
                # in the dock yet.
                Send-Keys $shortcut
                Wait-Until -TimeoutMs 3000 -What 'focus in the dock' -Condition {
                    $f = [Windows.Automation.AutomationElement]::FocusedElement
                    $null -ne $f -and $f.Current.Name -match '^Mail, '
                } | Out-Null
                Start-Sleep -Milliseconds 150
                $c = Get-Centre (Wait-Button '^Mail, ')
                Save-Dock 'e-focus-after-shortcut' 24 $c.X ([int](140 * $percent / 100))
                Send-Keys ([byte[]](0x1B))
                Start-Sleep -Milliseconds 400

                # The app menu, the window menu (Shift) and the dock's menu.
                $c = Get-Centre (Wait-Button '^Mail, ')
                [void](Open-ContextMenu $c.X $c.Y)
                Start-Sleep -Milliseconds 300
                Save-Popup (Get-MenuWindow) 'f-app-menu'
                try { Assert-MenuClearOfDock $glassTop (Get-FlyoutGap ($percent / 100)) "$script:prefix app" ; Assert $true "$script:prefix app menu clear of the dock" } catch { Assert $false "$_" }
                $m = Get-WindowRect (Get-MenuWindow)
                Assert ([Math]::Abs(($m.Left + $m.Right) / 2 - $c.X) -le 1) "$script:prefix app menu centred on its icon"
                Start-Sleep -Milliseconds 300
                Assert (-not (Test-FlyoutShown)) "$script:prefix no tooltip while the app menu is open"
                Send-Keys ([byte[]](0x1B))
                Start-Sleep -Milliseconds 400
                $c = Get-Centre (Wait-Button '^Notepad, ')
                [KaleoCi.Design]::keybd_event(0x10, 0, 0, [UIntPtr]::Zero)
                try { [void](Open-ContextMenu $c.X $c.Y) } finally { [KaleoCi.Design]::keybd_event(0x10, 0, 2, [UIntPtr]::Zero) }
                Start-Sleep -Milliseconds 300
                Save-Popup (Get-MenuWindow) 'g-window-menu'
                Send-Keys ([byte[]](0x1B))
                Start-Sleep -Milliseconds 400
                $at = Get-DockEmptyPoint
                [void](Open-ContextMenu $at.X $at.Y)
                Start-Sleep -Milliseconds 300
                Save-Popup (Get-MenuWindow) 'h-dock-menu'
                Send-Keys ([byte[]](0x1B))
                Start-Sleep -Milliseconds 400

                # The tooltip, name only: a click on Mail (in front: it
                # minimises) and the pointer stays, so no previews open.
                $c = Get-Centre (Wait-Button '^Mail, ')
                Move-Pointer $c.X $c.Y
                $tipAt = Get-LogLength
                Send-Click $c.X $c.Y
                Wait-Until -TimeoutMs 4000 -What 'the tooltip' -Condition { Test-FlyoutShown } | Out-Null
                Start-Sleep -Milliseconds 300
                Save-Popup (Get-FlyoutHwnd) 'i-tooltip-name'
                Assert-Tooltip 'tooltip' $glassTop ($percent / 100) $tipAt '^Mail$'
                # It goes as soon as the pointer leaves, and never shows
                # beside previews: Notepad's open on hover.
                Move-Pointer 0 0
                Start-Sleep -Milliseconds 150
                Assert (-not (Test-FlyoutShown)) "$script:prefix the tooltip goes when the pointer leaves"
                # The icons at rest first: a place read while they are
                # magnified is beside the icon once they settle (KD-683).
                Start-Sleep -Milliseconds 450
                $c = Get-Centre (Wait-Button '^Notepad, 2 windows')
                Move-Pointer $c.X $c.Y
                Wait-Until -TimeoutMs 4000 -What 'previews' -Condition {
                    $p = Get-PreviewHwnd
                    $p -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($p)
                } | Out-Null
                Start-Sleep -Milliseconds 600
                Assert (-not (Test-FlyoutShown)) "$script:prefix no tooltip while previews are open"
                # A click closes them; the name and window count show.
                $tipAt = Get-LogLength
                Send-Click $c.X $c.Y
                Wait-Until -TimeoutMs 4000 -What 'the tooltip with windows' -Condition { Test-FlyoutShown } | Out-Null
                Start-Sleep -Milliseconds 300
                Save-Popup (Get-FlyoutHwnd) 'j-tooltip-windows'
                Assert-Tooltip 'tooltip with windows' $glassTop ($percent / 100) $tipAt '^Notepad, 2 windows$'
                Move-Pointer 0 0
                Start-Sleep -Milliseconds 400
                # Start has a tooltip too, its name.
                $c = Get-Centre (Wait-Button '^Start$')
                $tipAt = Get-LogLength
                Move-Pointer $c.X $c.Y
                Wait-Until -TimeoutMs 4000 -What 'the Start tooltip' -Condition { Test-FlyoutShown } | Out-Null
                Start-Sleep -Milliseconds 300
                Save-Popup (Get-FlyoutHwnd) 'l-tooltip-start'
                Assert-Tooltip 'Start tooltip' $glassTop ($percent / 100) $tipAt '^Start$'
                Move-Pointer 0 0
                Start-Sleep -Milliseconds 400
                Test-Ghost 'Mail' ($percent / 100)
                Start-Sleep -Milliseconds 400
            } catch {
                Assert $false "$script:prefix`: $($_.Exception.Message)"
                Write-Host "  in front: $(Get-FrontDescription)"
                Get-DockButtons | ForEach-Object { Write-Host "  button: $($_.Current.Name)" }
                (Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'apps:' } | Select-Object -Last 15 | ForEach-Object { Write-Host "  log | $($_.Trim())" }
            } finally {
                $apps | Stop-Process -Force -ErrorAction SilentlyContinue
                Move-Pointer 0 0
                Stop-Dock $dock $run.Process
                Save-Looks
            }
        }
    }
    Test-WallpaperTone
    Save-Looks
    Test-FirstTone
    Save-Looks
    Test-KeptInk
    Save-Looks
    Test-PopupTone
    Save-Looks
    Test-BlackBlur
    Test-BlackBlurWindows
    Test-BlackBlurSwitcher
    Save-Looks
    Test-IslandTone
    Save-Looks
    Test-ToastTone
    Save-Looks
    Test-TransparencyOff
    Save-Looks
    Test-EnergySaver
    Test-SettingsSolid
    Save-Looks
    Test-TrayTiles
    Save-Looks
    Test-ControlCenter
    Save-Looks
    Test-SoundSign
    Save-Looks
    Test-HiddenIcons
    Save-Looks
    Test-Search
    Save-Looks
    Test-Switcher
    Save-Looks
    Test-MoreApps
    Save-Looks
    Test-Widgets
    Save-Looks
    Test-License
    Save-Looks
    Test-LicenseFound
    Save-Looks
    Test-DockEdges
    Save-Looks
    Test-LiveScale
    Save-Looks
    Test-TextSize
    Save-Looks
    # Every popup shown over the busy wallpapers kept its ink at 4.5:1 over
    # what it read behind it. An Island that helps its letters is judged by
    # what they read on the screen.
    $looks = $script:looks
    $helped = 'what="?island.* help=[1-9]'
    Write-Host "Popup looks picked: $(@($looks).Count)"
    Assert-IslandLooks @($looks | Where-Object { $_ -match $helped }) ([KaleoCi.IslandLooks]::Stop()) ([KaleoCi.IslandLooks]::Failed)
    foreach ($line in $looks) {
        if ($line -match $helped) { continue }
        if ($line -match 'worst=([\d.]+)') { Assert ([double]$Matches[1] -ge 4.5) "a popup's ink at $($Matches[1]):1 ($($line.Trim()))" }
    }
    Assert (@($looks).Count -gt 0) 'popups logged their looks'
} finally {
    Remove-Item Env:\KALEO_LOG -ErrorAction SilentlyContinue
    Set-AnimationEffects $animationWas
    Set-TextSize 100
    Set-DisplayScale 100
    [void](Set-DisplayResolution $original.Width $original.Height)
    tzutil /s $zoneWas
    Set-Tone 'light'
    Start-Sleep -Seconds 2
    Assert (Test-TaskbarVisible) 'the taskbar is back'
    (Read-LogSince $logStart) -split "`n" | Where-Object { $_ -match 'WARN|ERROR' } | Select-Object -Last 20 | ForEach-Object { Write-Host "  log | $($_.Trim())" }
    Write-Shots
}
$groups = @($script:glassNotJudged.Keys | ForEach-Object { "the glass of $($script:glassNotJudged[$_]) surfaces ($_)" })
if ($groups.Count) { $groups[-1] += '; still to be judged on a real PC: real PC list, lines 15, 28 and 77' }
$unjudged = @($script:notJudged) + $groups
if ($unjudged.Count) { Write-Host "::warning::Design shots: $($script:notJudged.Count) case(s) and $($groups.Count) group(s) of glass NOT JUDGED" }
Write-Host "Design shots: $script:failures failed, $($script:notJudged.Count) case(s) and $($groups.Count) group(s) of glass judged nothing$(if ($unjudged.Count) { ": $($unjudged -join '; ')" })"
if ($script:failures -gt 0) { throw "$script:failures check(s) failed" }
