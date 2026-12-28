# The glitch watcher (docs/windows.md): records the screen frame by frame
# (Watch.cs, once per composed frame) while it repeats what the owner did,
# and judges every frame:
#   hover      a crossing of the dock's top edge right after each of five
#              starts, then 20 crossings, slow and fast, at icons, empty
#              glass, tray tiles and both ends, and 4 over a window's edge;
#   switching  20 switches between two apps (their dock icons, a click on
#              the other window, Alt+Tab), the pointer on the dock or not,
#              each followed by a crossing;
#   minimise   a window over the dock minimised and restored, from its dock
#              icon and by Windows, each followed by a crossing;
#   toast      a notification arriving;
#   tone       the dock's tone flipping (the wallpaper turns dark and back),
#              and the activation message sent to the dock at rest, each
#              followed by a crossing;
#   panels     every panel opened and closed 10 times, the pointer leaving
#              the tile and staying on it, and straight from one panel to
#              another;
#   tiles      in the dark tone with the tray down to its glyphs (as on the
#              owner's PC), each tile opened with the pointer left on it;
#   menus      File Explorer's tall menu right after the clock's short one,
#              six times (KD-438): its rows where they end in every frame;
#   left edge  the dock on the left, 20 crossings of its side;
#   opening    the notifications panel opened six times while Windows'
#              answer takes 600 ms and is long, then the Control Center,
#              the clock and Hidden icons (KD-416): each on the screen
#              within 100 ms of the press, one card, one size (a list's
#              first opening may go to its own once), its bottom edge still
#              in every frame, its foot, head and shadow where it stands;
#   late       Kaleo's Alt+Tab, six times, laid out after its 250 ms ran
#              out (KD-439): Windows' own is there, ours in no frame.
# A frame fails when it shows a caption Windows drew on the dock (its title
# or its close button, matched against the caption Windows draws on this
# screen for a window of the old shape, or the red close button), a resize
# cursor over the dock's glass, panel content that is another panel's or
# not the panel's own once shown, a panel going from hidden to shown (or
# back) in one frame, a panel changing after it was shown, an open tray
# tile with no glyph, or an open tile not in the open look (Figma Panel =
# Open: the 2 px accent ring, the glyph in ink). Frames that fail are saved as PNGs and printed into
# the log (PNG64 lines) beside the frame before them. Frames are grabbed
# from the band the dock and its panels use, as fast as the runner allows.
# -Expect corners: only the dock's top corners on six starts, failing
# unless the pale bar (KD-007) is seen: run on 8fb183a, which has it.
# -Expect clean: fail on any glitch. -Expect caught: fail unless glitches 1,
# 3 and 4 are seen (run on the build the owner recorded, to show the
# watcher sees them); glitch 2 is judged the same way, and a warning says so
# when the runner doesn't produce it (see the verdict).
# -Expect rows: only the notifications panel's list, three openings: never
# empty from its first frame on (KD-640).
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$BenchDir,
    [Parameter(Mandatory)] [string]$Name,
    [Parameter(Mandatory)] [string]$OutDir,
    [Parameter(Mandatory)] [ValidateSet('clean', 'caught', 'corners', 'rows')] [string]$Expect
)
$ErrorActionPreference = 'Stop'
. $PSScriptRoot/Kaleo.ps1
. $PSScriptRoot/Win32.ps1
Add-Type -AssemblyName System.Drawing
Add-Type -Path (Join-Path $PSScriptRoot 'Frames.cs'), (Join-Path $PSScriptRoot 'Probe.cs'), (Join-Path $PSScriptRoot 'Still.cs'), (Join-Path $PSScriptRoot 'Watch.cs'), (Join-Path $PSScriptRoot 'BellRows.cs')
. $PSScriptRoot/BellRows.ps1
Add-Type -Namespace KaleoCi -Name Keys -MemberDefinition @'
[DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, System.UIntPtr extra);
[DllImport("user32.dll")] public static extern bool ShowWindow(System.IntPtr hwnd, int cmd);
[DllImport("user32.dll")] public static extern bool MoveWindow(System.IntPtr hwnd, int x, int y, int w, int h, bool repaint);
[DllImport("user32.dll")] public static extern System.IntPtr GetForegroundWindow();
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(System.IntPtr hwnd);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern System.IntPtr SendMessageTimeoutW(System.IntPtr hwnd, uint msg, System.UIntPtr wparam, string lparam, uint flags, uint timeout, out System.UIntPtr result);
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

# --- Captions on the dock ---------------------------------------------------

# The best caption match in a frame (title or close button, inactive or
# active caption) and the red pixels at the dock window's top.
function Get-DockLook($Rec, $Shot) {
    $r = $Shot.Rects[0]
    $first = if ($Shot.RegionKinds[0] -ge 2) { $Shot.Regions[0].Top } else { 0 }
    $best = 0.0; $what = ''
    foreach ($c in $script:captions) {
        $score = [KaleoCi.Watch]::CaptionScore($Shot.Pixels, $Rec.Width, $Rec.Height, $r.Left - $Rec.X, $r.Top - $Rec.Y, $first, $c)
        foreach ($k in 0, 1) {
            if ($score[$k] -gt $best) {
                $best = $score[$k]
                $what = "$(@('close button', 'title')[$k]) of the $(if ($c.Active) { 'active' } else { 'inactive' }) caption"
            }
        }
    }
    $depth = if ($script:captions.Count) { $script:captions[0].Top } else { [int](24 * $script:scale) }
    [pscustomobject]@{
        Score = $best; What = $what
        Red = [KaleoCi.Watch]::Red($Shot.Pixels, $Rec.Width, $r.Left - $Rec.X, $r.Top - $Rec.Y, $r.Right - $Rec.X, $r.Top - $Rec.Y + $depth)
    }
}

# Whether the pointer is on what the dock draws and takes: inside its
# window and its region (the glass and magnified icons).
function Test-OnDock($Shot) {
    $r = $Shot.Rects[0]
    if ($Shot.X -lt $r.Left -or $Shot.X -ge $r.Right -or $Shot.Y -lt $r.Top -or $Shot.Y -ge $r.Bottom) { return $false }
    if ($Shot.RegionKinds[0] -lt 2) { return $true }
    $g = $Shot.Regions[0]
    return ($Shot.Y - $r.Top) -ge $g.Top -and ($Shot.Y - $r.Top) -lt $g.Bottom -and ($Shot.X - $r.Left) -ge $g.Left -and ($Shot.X - $r.Left) -lt $g.Right
}

$script:edgeCursors = [Collections.Generic.Dictionary[string, int]]::new()
$script:captionPeak = [Collections.Generic.Dictionary[string, double]]::new()
function Test-DockFrames([string]$Scenario, $Rec, $Shots, $Rest, [double]$Floor = 0) {
    $box = @(($script:frame.Left - 8), ($script:frame.Top - 24), ($script:frame.Right + 8), ($script:frame.Bottom))
    $dock = (Get-DockHwnd).ToInt64()
    $peak = 0.0; $best = -1
    for ($i = 0; $i -lt $Shots.Count; $i++) {
        $s = $Shots[$i]
        if ([KaleoCi.Probe]::IsResizeCursor($s.Cursor)) {
            if ((Test-OnDock $s) -or $s.Under -eq $dock) {
                Found 'resize cursor' $Scenario "$($s.Cursor) at $($s.X),$($s.Y), over the dock" $Rec $Shots $i $box
            } else {
                # Another window's own edge, under the dock's clear room.
                $key = "$($s.Cursor) over $([KaleoCi.Probe]::ClassOf([IntPtr]$s.Under)) '$([KaleoCi.Probe]::TitleOf([IntPtr]$s.Under))'"
                $seen = 0
                [void]$script:edgeCursors.TryGetValue($key, [ref]$seen)
                $script:edgeCursors[$key] = $seen + 1
            }
        }
        $look = Get-DockLook $Rec $s
        if ($look.Score -gt $peak) { $peak = $look.Score; $best = $i }
        $red = $look.Red - $Rest.Red
        # A caption drawn into the dock's surface shows faintly, blended
        # with what is behind, so it matches the reference less than fully:
        # 787ee74's, seen on the runner, matches 0.43. The glass's rim over
        # a light backdrop, the closest thing to it without one, 0.14.
        if ($look.Score -ge (0.3 + $Floor) -or $red -gt 12) {
            Found 'caption' $Scenario "the $($look.What) matches $($look.Score.ToString('0.00')), $red red pixels; region $($s.RegionKinds[0]) $($s.Regions[0].Left),$($s.Regions[0].Top)-$($s.Regions[0].Right),$($s.Regions[0].Bottom)" $Rec $Shots $i $box
        }
    }
    $was = 0.0
    $key = $Scenario -replace ' \(.*$', ''
    [void]$script:captionPeak.TryGetValue($key, [ref]$was)
    $script:captionPeak[$key] = [Math]::Max($was, $peak)
    # The closest frame to a caption in each scenario, for the record.
    if ($best -ge 0 -and $peak -gt $was -and $peak -ge 0.3) {
        Write-Crop $Rec $Shots[$best] $box[0] $box[1] $box[2] $box[3] "closest-caption-$($key -replace '\W+', '-')"
    }
}

# Records the dock's area while $Act runs, then judges every frame.
function Watch-Dock([string]$Scenario, [scriptblock]$Act, [int]$AfterMs = 400) {
    $top = [Math]::Max(0, $script:frame.Top - [int](24 * $script:scale))
    $rec = New-Recorder 0 $top $script:screenW ($script:screenH - $top) 600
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

# One slow crossing of the top edge at $X, down to the glass and back: what
# shows anything a moment before left painted in the dock's surface.
# KD-007: Windows' classic inactive caption, painted in the dock window's
# own surface while it was set up and never painted over, showed as a pale
# bar along the top edge, past the rounded corners: GDI writes alpha 0, so
# the compositor adds it to what is behind. At the glass's two top corners,
# outside the rounded edge (1.5 px clear of it for the rim's smoothing),
# nothing may be brighter than the backdrop by more than a hint: the shadow
# only darkens. Judged at rest, the pointer away, right after a start.
$script:backdropColour = [Drawing.Color]::FromArgb(0xD8, 0xD4, 0xCC)
function Test-Corners([string]$Scenario) {
    # The glass is found through the page's accessibility tree, which can
    # miss it for a moment: one look found none on f591cbd7's run, and was
    # counted as a pale bar without a word. It looks again for up to 2 s;
    # still none is a finding of its own, and says so.
    $glass = $null
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while (-not ($glass = Get-DockGlassRect) -and $clock.ElapsedMilliseconds -lt 2000) { Start-Sleep -Milliseconds 100 }
    if (-not $glass) {
        $found.Add([pscustomobject]@{ Kind = 'corner'; Scenario = $Scenario; What = 'no glass to look at' })
        Note "  - corner in $Scenario`: no glass to look at (the dock's glass is not in its accessibility tree after 2 s)"
        return
    }
    if ($clock.ElapsedMilliseconds -ge 100) { Note "  - corner in $Scenario`: the glass was found after $($clock.ElapsedMilliseconds) ms" }
    $r = 24 * $script:scale
    $left = $script:frame.Left; $top = $script:frame.Top
    $width = $script:frame.Right - $left
    $height = [int][math]::Ceiling($glass.Top + $r) - $top
    if ($height -le 0) { return }
    $bitmap = Get-ScreenBitmap $left $top $width $height
    try {
        $bright = 0; $worst = 0; $at = ''
        # The left corner from the window's left edge to the arc's centre,
        # the right one from its centre to the window's right edge.
        $corners = @(
            @{ Cx = $glass.Left + $r; From = $left; To = [int][math]::Ceiling($glass.Left + $r) },
            @{ Cx = $glass.Right - $r; From = [int][math]::Floor($glass.Right - $r); To = $script:frame.Right - 1 }
        )
        $cy = $glass.Top + $r
        foreach ($c in $corners) {
            for ($sy = $top; $sy -lt $top + $height; $sy++) {
                for ($sx = $c.From; $sx -le $c.To; $sx++) {
                    $dx = $sx + 0.5 - $c.Cx; $dy = $sy + 0.5 - $cy
                    if ([math]::Sqrt($dx * $dx + $dy * $dy) -le $r + 1.5) { continue }
                    $p = $bitmap.GetPixel($sx - $left, $sy - $top)
                    $d = [math]::Max([int]$p.R - $script:backdropColour.R, [math]::Max([int]$p.G - $script:backdropColour.G, [int]$p.B - $script:backdropColour.B))
                    if ($d -gt 24) { $bright++ }
                    if ($d -gt $worst) { $worst = $d; $at = "$sx,$sy $(Format-Colour $p)" }
                }
            }
        }
        if ($bright -ge 3) {
            $found.Add([pscustomobject]@{ Kind = 'corner'; Scenario = $Scenario; What = "$bright px at the top corners brighter than the backdrop, by up to $worst (at $at)" })
            Note "  - corner in $Scenario`: $bright px brighter than the backdrop by up to $worst (at $at)"
            if ($script:pngs -lt 60) {
                $script:pngs++
                $path = Join-Path $OutDir "corners-$($script:pngs).png"
                $bitmap.Save($path, [Drawing.Imaging.ImageFormat]::Png)
                $text = [Convert]::ToBase64String([IO.File]::ReadAllBytes($path))
                $parts = [math]::Ceiling($text.Length / 3000)
                for ($i = 0; $i -lt $parts; $i++) {
                    Write-Host "PNG64 $($Name -replace '\W+', '-')-corners-$($script:pngs) $($i + 1)/$parts $($text.Substring($i * 3000, [math]::Min(3000, $text.Length - $i * 3000)))"
                }
            }
        } else {
            Write-Host "corners in $Scenario`: clear (largest step over the backdrop $worst)"
        }
    } finally { $bitmap.Dispose() }
}

# The pale bar of KD-007 on any of Kaleo's windows: what Windows painted
# across the top of the window's own surface. Every surface is rounded by
# at least 8 px, so the 3x3 px at each top corner of its window are
# outside it and show the backdrop. Brighter than the backdrop there is
# Windows' painting.
function Test-SurfaceCorners([IntPtr]$Hwnd, [string]$Scenario) {
    if ($Hwnd -eq [IntPtr]::Zero -or -not [KaleoCi.Native]::IsWindowVisible($Hwnd)) {
        $found.Add([pscustomobject]@{ Kind = 'watcher stopped'; Scenario = $Scenario; What = 'the window was not showing' })
        Note "  - $Scenario`: the window was not showing"
        return
    }
    $w = Get-WindowRect $Hwnd
    $left = [Math]::Max(0, $w.Left); $top = [Math]::Max(0, $w.Top)
    $right = [Math]::Min($script:screenW, $w.Right)
    $width = $right - $left
    if ($width -lt 8) { return }
    $bitmap = Get-ScreenBitmap $left $top $width 3
    try {
        $bright = 0; $worst = 0; $at = ''
        foreach ($x0 in @(0, ($width - 3))) {
            for ($y = 0; $y -lt 3; $y++) {
                for ($x = $x0; $x -lt $x0 + 3; $x++) {
                    $p = $bitmap.GetPixel($x, $y)
                    $d = [math]::Max([int]$p.R - $script:backdropColour.R, [math]::Max([int]$p.G - $script:backdropColour.G, [int]$p.B - $script:backdropColour.B))
                    if ($d -gt 24) { $bright++ }
                    if ($d -gt $worst) { $worst = $d; $at = "$($left + $x),$($top + $y) $(Format-Colour $p)" }
                }
            }
        }
    } finally { $bitmap.Dispose() }
    if ($bright -ge 3) {
        $found.Add([pscustomobject]@{ Kind = 'corner'; Scenario = $Scenario; What = "$bright px at the top corners brighter than the backdrop, by up to $worst (at $at)" })
        Note "  - corner in $Scenario`: $bright px brighter than the backdrop by up to $worst (at $at)"
    } else {
        Write-Host "corners in $Scenario`: clear (largest step over the backdrop $worst)"
    }
}

function Send-Cue([string]$Name) {
    $script:cue = $null
    Wait-Until -TimeoutMs 5000 -What "the bench cue $Name" -Condition {
        try { $script:cue = [Threading.EventWaitHandle]::OpenExisting("Local\$Name"); $true } catch { $false }
    } | Out-Null
    try { [void]$script:cue.Set() } finally { $script:cue.Dispose() }
}

# Whether a build's bench offers a cue at all. 787ee74's bench came
# before the toast and Do Not Disturb cues.
function Test-CueOffered([string]$Name) {
    try { [Threading.EventWaitHandle]::OpenExisting("Local\$Name").Dispose(); $true } catch { $false }
}

function Wait-Shown([string]$Title, [int]$TimeoutMs = 10000) {
    $script:shownHwnd = [IntPtr]::Zero
    Wait-Until -TimeoutMs $TimeoutMs -What "the window $Title showing" -Condition {
        $script:shownHwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, $Title)
        $script:shownHwnd -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($script:shownHwnd)
    } | Out-Null
    return $script:shownHwnd
}

Add-Type -Namespace KaleoCi -Name Under -MemberDefinition @'
[StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassNameW(System.IntPtr hwnd, System.Text.StringBuilder name, int max);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowTextW(System.IntPtr hwnd, System.Text.StringBuilder text, int max);
[DllImport("user32.dll")] public static extern System.IntPtr GetWindow(System.IntPtr hwnd, uint cmd);
[DllImport("user32.dll")] public static extern System.IntPtr GetTopWindow(System.IntPtr parent);
[DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT point);
[DllImport("user32.dll")] public static extern bool GetPhysicalCursorPos(out POINT point);
[DllImport("user32.dll")] public static extern System.IntPtr GetThreadDpiAwarenessContext();
[DllImport("user32.dll")] public static extern int GetAwarenessFromDpiAwarenessContext(System.IntPtr context);
[DllImport("user32.dll")] public static extern uint GetDpiForSystem();
'@

# A window in words, for a red's log: its class and title, where it is,
# whether it shows, the styles that decide whether it takes a click, and
# the box of its clip (in its own pixels), if it has one.
function Get-WindowWords([IntPtr]$Hwnd) {
    if ($Hwnd -eq [IntPtr]::Zero) { return 'no window' }
    $class = New-Object Text.StringBuilder 128
    [void][KaleoCi.Under]::GetClassNameW($Hwnd, $class, 128)
    $title = New-Object Text.StringBuilder 128
    [void][KaleoCi.Under]::GetWindowTextW($Hwnd, $title, 128)
    $r = Get-WindowRect $Hwnd
    $ex = [KaleoCi.Native]::GetWindowLongW($Hwnd, -20) # GWL_EXSTYLE
    $styles = @()
    if ($ex -band 0x8) { $styles += 'topmost' }
    if ($ex -band 0x20) { $styles += 'click-through' }
    if ($ex -band 0x80000) { $styles += 'layered' }
    if ($ex -band 0x8000000) { $styles += 'no-activate' }
    $box = New-Object KaleoCi.Native+RECT
    $kind = [KaleoCi.Native]::GetWindowRgnBox($Hwnd, [ref]$box)
    $clip = switch ($kind) {
        0 { 'no clip' }
        1 { 'clipped to nothing' }
        default { "clip box $($box.Left),$($box.Top)-$($box.Right),$($box.Bottom)$(if ($kind -eq 3) { ' (several parts)' })" }
    }
    return "'$class' '$title' at $($r.Left),$($r.Top)-$($r.Right),$($r.Bottom), $(if ([KaleoCi.Native]::IsWindowVisible($Hwnd)) { 'shown' } else { 'hidden' }), $(if ($styles) { $styles -join ' ' } else { 'no such styles' }), $clip"
}

# Why a click at a point of the dock did not reach it: what this script's
# own coordinates are worth (a process that is not per-monitor aware gets
# scaled ones after a live scale change), the dock's window and clip, the
# window Windows finds at the point, and what lies over the point from
# the top down.
function Write-ClickDiagnosis([int]$X, [int]$Y) {
    try {
        $awareness = [KaleoCi.Under]::GetAwarenessFromDpiAwarenessContext([KaleoCi.Under]::GetThreadDpiAwarenessContext())
        $logical = New-Object KaleoCi.Under+POINT
        $physical = New-Object KaleoCi.Under+POINT
        [void][KaleoCi.Under]::GetCursorPos([ref]$logical)
        [void][KaleoCi.Under]::GetPhysicalCursorPos([ref]$physical)
        Note "    this script: DPI awareness $awareness (0 none, 1 system, 2 per monitor), system DPI $([KaleoCi.Under]::GetDpiForSystem()); the pointer is at $($logical.X),$($logical.Y), in real pixels $($physical.X),$($physical.Y)"
        $dock = Get-DockHwnd
        $dockRect = Get-WindowRect $dock
        Note "    the dock: $(Get-WindowWords $dock); DPI $([KaleoCi.Native]::GetDpiForWindow($dock)); the point in its own pixels is $($X - $dockRect.Left),$($Y - $dockRect.Top)"
        $point = New-Object KaleoCi.Native+POINT
        $point.X = $X; $point.Y = $Y
        $raw = [KaleoCi.Native]::WindowFromPoint($point)
        $root = [KaleoCi.Native]::GetAncestor($raw, 2) # GA_ROOT
        Note "    at the point: $(Get-WindowWords $root)$(if ($raw -ne $root) { "; inside it $(Get-WindowWords $raw)" })"
        $owner = [KaleoCi.Under]::GetWindow($root, 4) # GW_OWNER
        if ($owner -ne [IntPtr]::Zero) { Note "    its owner: $(Get-WindowWords $owner)" }
        Note '    over the point, from the top:'
        $listed = 0
        $hwnd = [KaleoCi.Under]::GetTopWindow([IntPtr]::Zero)
        for ($i = 0; $i -lt 600 -and $hwnd -ne [IntPtr]::Zero -and $listed -lt 8; $i++) {
            $r = Get-WindowRect $hwnd
            if ([KaleoCi.Native]::IsWindowVisible($hwnd) -and $X -ge $r.Left -and $X -lt $r.Right -and $Y -ge $r.Top -and $Y -lt $r.Bottom) {
                $listed++
                Note "      $listed. $(Get-WindowWords $hwnd)$(if ($hwnd -eq $dock) { '  <- the dock' })"
            }
            $hwnd = [KaleoCi.Under]::GetWindow($hwnd, 2) # GW_HWNDNEXT
        }
    } catch { Note "    (no diagnosis: $_)" }
}

# A menu opened on File Explorer's icon, checked, and closed.
function Test-MenuCorners([string]$Scenario) {
    $icon = Get-DockButton '^File Explorer'
    $clickedAt = Get-LogLength
    Send-Click $icon.X $icon.Y $true
    try { $menu = Wait-Shown 'Kaleo Dock menu' }
    catch {
        # Whether the right-click reached the dock, so a red says whether
        # it is the check or the app.
        $dock = Get-WindowRect (Get-DockHwnd)
        $under = Get-WindowAtPoint $icon.X $icon.Y
        Note "  no menu in ${Scenario}: right-click at $($icon.X),$($icon.Y) on $($icon.Name) ($($icon.Left),$($icon.Top) $($icon.Width)x$($icon.Height)); dock window $($dock.Left),$($dock.Top)-$($dock.Right),$($dock.Bottom); the window there is the dock: $($under -eq (Get-DockHwnd))"
        foreach ($line in ((Read-LogSince $clickedAt) -split "`n" | Where-Object { $_ -match 'menu|click|pointer|scale|dpi' } | Select-Object -First 20)) { Note "    $line" }
        Write-ClickDiagnosis $icon.X $icon.Y
        throw
    }
    # Its open animation is opacity and scale: the window's corners are
    # judged once it has settled.
    Start-Sleep -Milliseconds 500
    Test-SurfaceCorners $menu $Scenario
    Send-Keys @(0x1B)
    Start-Sleep -Milliseconds 400
}

# A tall menu right after a short one, from the screen (KD-438): both are
# drawn in one window, and a page that hasn't its new size yet has the rows
# somewhere else. File Explorer's menu opens after the clock's, and every
# frame of it has to be between what was there before and what it ends as:
# a row that stands anywhere else for a frame leaves that range.
function Watch-MenuAfterMenu([int]$N) {
    $scenario = "a tall menu after a short one, $N"
    $clock = Get-SteadyButton '^\d{1,2}:\d{2}, '
    $icon = Get-SteadyButton '^File Explorer'
    Send-Click $clock.X $clock.Y $true
    $short = Get-WindowRect (Wait-Shown 'Kaleo Dock menu')
    Start-Sleep -Milliseconds 500
    Send-Keys @(0x1B)
    # Away from the icon: resting on it, its caption would be on the film.
    Move-Pointer 5 5
    Start-Sleep -Milliseconds 700
    $at = Get-LogLength
    $rec = New-Recorder 0 0 $screenW $screenH 200
    try {
        $rec.Start()
        Start-Sleep -Milliseconds 100
        Send-Click $icon.X $icon.Y $true
        $grabbed = $rec.Shots.Count
        Start-Sleep -Milliseconds 1200
        $shots = $rec.Finish()
        $script:rates.Add($rec.Rate())
        $last = $shots.Count - 1
        $end = Get-PanelBox $shots[$last]
        if (-not $grabbed -or $last -le $grabbed -or $null -eq $end) { throw "NOT JUDGED: $scenario`: no menu on the film, or no frame from before the press" }
        if ($end[3] - $end[1] -lt 1.5 * ($short.Bottom - $short.Top)) { throw "NOT JUDGED: $scenario`: $($end[3] - $end[1]) px after $($short.Bottom - $short.Top), not much taller" }
        $first = $grabbed
        while ($first -lt $last) {
            $box = Get-PanelBox $shots[$first]
            if ($box -and $box[3] - $box[1] -gt 2) { break }
            $first++
        }
        $seen = @($shots[$first..$last] | Where-Object { $_.At - $shots[$first].At -lt 300 }).Count
        if ($seen -lt 5) { throw "NOT JUDGED: $scenario`: $seen frames of the menu's first 300 ms" }
        # Inside its rim.
        $rim = [int](8 * $script:scale)
        $w = [int][Math]::Floor(($end[2] - $end[0] - 2 * $rim) / $block) * $block
        $h = [int][Math]::Floor(($end[3] - $end[1] - 2 * $rim) / $block) * $block
        $look = { param($shot) , [KaleoCi.Watch]::Blocks($shot.Pixels, $rec.Width, $end[0] + $rim - $rec.X, $end[1] + $rim - $rec.Y, $w, $h, $block) }
        $ground = & $look $shots[$grabbed - 1]
        $settled = & $look $shots[$last]
        $crop = @(($end[0] - 20), ($end[1] - 20), ($end[2] + 20), ($end[3] + 20))
        $worst = 0.0; $wrong = 0; $worstAt = $first
        for ($i = $first; $i -lt $last; $i++) {
            $now = & $look $shots[$i]
            $off = 0.0
            for ($k = 0; $k -lt $now.Length; $k++) {
                $off = [Math]::Max($off, [Math]::Max([Math]::Min($ground[$k], $settled[$k]) - $now[$k], $now[$k] - [Math]::Max($ground[$k], $settled[$k])))
            }
            if ($off -gt 24) { $wrong++ }
            if ($off -gt $worst) { $worst = $off; $worstAt = $i }
        }
        $log = Read-LogSince $at
        $took = [regex]::Match($log, '(?m)menus: revealed\b.*\bms=(\d+)').Groups[1].Value
        if ($log -match 'menus: revealed before the UI answered') { Found 'menu late' $scenario 'its page did not say it was drawn in time' $rec $shots $first $crop }
        if ($wrong) { Found 'menu jump' $scenario "its rows stand elsewhere in $wrong frames, worst $(($shots[$worstAt].At - $shots[$first].At).ToString('0')) ms after its first (off by $($worst.ToString('0')) of 255)" $rec $shots $worstAt $crop }
        Note "- $scenario`: $($end[3] - $end[1]) px after $($short.Bottom - $short.Top), $($last - $first + 1) frames at $($rec.Rate().ToString('0')) fps, drawn off by at most $($worst.ToString('0')), on the screen $(if ($took) { "$took ms after it was asked for by the app's log" } else { "after a time this build doesn't log" })"
        if ($N -eq 1) { Write-Crop $rec $shots[$last] $crop[0] $crop[1] $crop[2] $crop[3] 'menu-after-menu' }
    } finally { $rec.Dispose() }
    Send-Keys @(0x1B)
    Move-Pointer 5 5
    Start-Sleep -Milliseconds 500
}

function Set-AppTone([string]$Tone) {
    $light = if ($Tone -eq 'light') { 1 } else { 0 }
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
    Set-ItemProperty -Path $key -Name AppsUseLightTheme -Value $light -Type DWord
    Set-ItemProperty -Path $key -Name SystemUsesLightTheme -Value $light -Type DWord
    $result = [UIntPtr]::Zero
    [void][KaleoCi.Keys]::SendMessageTimeoutW([IntPtr]0xFFFF, 0x001A, [UIntPtr]::Zero, 'ImmersiveColorSet', 2, 5000, [ref]$result)
}

function Watch-Crossing([string]$Scenario, [int]$X) {
    Send-PointerTo $X ($script:frame.Top - [int](60 * $script:scale))
    Start-Sleep -Milliseconds 300
    [void](Watch-Dock $Scenario {
            $step = [Math]::Max(1, [int](2 * $script:scale))
            for ($y = $script:frame.Top - [int](30 * $script:scale); $y -le $script:band.Top + [int](12 * $script:scale); $y += $step) {
                Send-PointerTo $X $y
                [Threading.Thread]::Sleep(6)
            }
            Start-Sleep -Milliseconds 200
            for ($y = $script:band.Top + [int](12 * $script:scale); $y -ge $script:frame.Top - [int](30 * $script:scale); $y -= $step) {
                Send-PointerTo $X $y
                [Threading.Thread]::Sleep(6)
            }
        })
}

# One crossing of a side dock's edge at $Y, from the screen onto the glass
# and back. Only the dock and the screen beside it are grabbed. Its window
# is narrow, so a strip of a caption is too, and an icon at its top end
# could match one by its shape alone: a frame is judged by how much more
# it matches than the dock at rest ($Floor), and the crossings keep off
# the icons there (the magnify would move them).
function Watch-SideCrossing([string]$Scenario, [int]$Y, [bool]$Fast) {
    $scale = $script:scale
    $left = (Get-DockEdge) -eq 'left'
    $out = if ($left) { $script:frame.Right + [int](30 * $scale) } else { $script:frame.Left - [int](30 * $scale) }
    $in = if ($left) { $script:band.Right - [int](12 * $scale) } else { $script:band.Left + [int](12 * $scale) }
    $step = [Math]::Sign($in - $out) * $(if ($Fast) { [int](8 * $scale) } else { 1 })
    Send-PointerTo $out $Y
    Start-Sleep -Milliseconds 300
    $from = [Math]::Max(0, $script:frame.Left - [int](48 * $scale))
    $to = [Math]::Min($script:screenW, $script:frame.Right + [int](48 * $scale))
    $rec = New-Recorder $from 0 ($to - $from) $script:screenH 600
    try {
        $rest = Get-DockLook $rec $rec.Take()
        $rec.Start()
        for ($x = $out; ($in - $x) * $step -ge 0; $x += $step) {
            Send-PointerTo $x $Y
            if (-not $Fast) { [Threading.Thread]::Sleep(6) }
        }
        Start-Sleep -Milliseconds 200
        for ($x = $in; ($x - $out) * $step -ge 0; $x -= $step) {
            Send-PointerTo $x $Y
            if (-not $Fast) { [Threading.Thread]::Sleep(6) }
        }
        Start-Sleep -Milliseconds 400
        $shots = $rec.Finish()
        $script:rates.Add($rec.Rate())
        Test-DockFrames $Scenario $rec $shots $rest $rest.Score
        return $rest.Score
    } finally { $rec.Dispose() }
}

# The dock going to the opposite edge ("Position" in Settings) while a strip
# across the middle of the screen is recorded, so both edges are in every
# frame: it slides off the old edge, and nothing of it shows until it slides
# in from the new one. An edge is compared with itself without the dock:
# the new one in the first frame, the old one in the last.
function Watch-EdgeChange([string]$From, [string]$To) {
    $scenario = "edge change, $From to $To"
    $sides = @{ left = 0; top = 1; right = 2; bottom = 3 }
    $wide = [int](40 * $script:scale)
    $rec = if ($From -in 'left', 'right') {
        New-Recorder 0 ([int](($script:screenH - $wide) / 2)) $script:screenW $wide 600
    } else {
        New-Recorder ([int](($script:screenW - $wide) / 2)) 0 $wide $script:screenH 600
    }
    try {
        $rec.Start()
        Start-Sleep -Milliseconds 200
        Set-DockEdge $To
        Start-Sleep -Milliseconds 500
        $shots = $rec.Finish()
        $script:rates.Add($rec.Rate())
        $first = $shots[0].Pixels; $last = $shots[$shots.Count - 1].Pixels
        $depth = [int](200 * $script:scale)
        $old = [int[]]@($shots | ForEach-Object { [KaleoCi.Watch]::Reach($_.Pixels, $last, $rec.Width, $rec.Height, $sides[$From], $depth) })
        $now = [int[]]@($shots | ForEach-Object { [KaleoCi.Watch]::Reach($_.Pixels, $first, $rec.Width, $rec.Height, $sides[$To], $depth) })
        if ($old[0] -eq 0 -or $now[-1] -eq 0) { throw "the dock was not seen on both edges (at first $($old[0]) px on the $From, at last $($now[-1]) px on the $To)" }
        foreach ($wrong in [KaleoCi.Watch]::EdgeChange($old, $now, 2)) {
            $at, $what = $wrong -split '\|', 2
            Found 'edge change' $scenario $what $rec $shots ([int]$at) @(0, 0, $script:screenW, $script:screenH)
        }
        $off = @($old | Where-Object { $_ -gt 0 -and $_ -lt $old[0] }).Count
        $in = @($now | Where-Object { $_ -gt 0 -and $_ -lt $now[-1] }).Count
        $none = @(0..($old.Count - 1) | Where-Object { $old[$_] -eq 0 -and $now[$_] -eq 0 }).Count
        Note "- ${scenario}: $($shots.Count) frames, $off sliding off, $none with no dock, $in sliding in"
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

function Get-OpenLook($Rec, $Shot, $Tile) {
    [KaleoCi.Watch]::OpenLook($Shot.Pixels, $Rec.Width, $Tile.Left - $Rec.X, $Tile.Top - $Rec.Y, $Tile.Width, $Tile.Height)
}

# The glyph's ink: in the tile's own box, or the glyph's where the tile
# has more than its glyph (the sound tile's slider).
function Get-Ink($Rec, $Shot, $Tile) {
    $g = if ($Tile.Glyph) { $Tile.Glyph } else { $Tile }
    [KaleoCi.Watch]::Ink($Shot.Pixels, $Rec.Width, $g.Left - $Rec.X, $g.Top - $Rec.Y, $g.Width, $g.Height)
}

# Records the panels' area while $Act runs and judges it against the
# panels' settled looks: $From is the panel shown before (or $null), $To
# the one that should be shown after (or $null when it closes).
#   pop      a panel going from hidden to shown, or back, between two frames;
#   content  another panel's look fits a frame better than $From's and
#            $To's (stale content), or $To, once all but shown, isn't its
#            own settled look;
#   changed  $To changing after it was shown as settled;
#   glyph    the open tile's glyph gone while $To is shown.
function Watch-Panel([string]$Scenario, $From, $To, [scriptblock]$Act, [int]$Ms = 900) {
    $a = $script:panelArea
    $rec = New-Recorder $a[0] $a[1] ($a[2] - $a[0]) ($a[3] - $a[1]) 200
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
        $each = [ordered]@{}
        foreach ($key in $script:panels.Keys) { $each[$key] = Get-Blocks $script:panelRec $script:panels[$key].Shot $box }
        $mine = @(@($From, $To) | Where-Object { $_ } | ForEach-Object { $_.Label })
        $empty = Get-Blocks $script:panelRec $script:emptyShot $box
        $crop = @(($box[0] - 8), ($box[1] - 8), ($box[2] + 8), ($script:frame.Bottom))
        $prev = $null
        $shownAt = -1
        $trace = [Collections.Generic.List[string]]::new()
        $glyphless = $false
        for ($i = 0; $i -lt $shots.Count; $i++) {
            $blocks = Get-Blocks $rec $shots[$i] $box
            $fit = [KaleoCi.Watch]::Explain($blocks, $empty, [double[][]]$looks)
            $left = $fit[$fit.Length - 1]
            $c = $fit[0..($fit.Length - 2)]
            $trace.Add((($c | ForEach-Object { $_.ToString('0.00') }) -join '/') + " r" + $left.ToString('0.00'))
            # Which single panel fits this frame best, of those it shows.
            $bestKey = $null; $bestLeft = 9.0; $mineLeft = 9.0
            foreach ($key in $each.Keys) {
                $one = [KaleoCi.Watch]::Explain($blocks, $empty, [double[][]]@(, $each[$key]))
                if ($one[0] -lt 0.3) { continue }
                if ($one[1] -lt $bestLeft) { $bestLeft = $one[1]; $bestKey = $key }
                if ($mine -contains $key) { $mineLeft = [Math]::Min($mineLeft, $one[1]) }
            }
            if ($bestKey -and -not ($mine -contains $bestKey) -and $bestLeft + 0.05 -lt $mineLeft) {
                Found 'panel content' $Scenario "the $bestKey panel fits this frame (left over $($bestLeft.ToString('0.00')), the expected $($mineLeft.ToString('0.00')); looks $($trace[$i]))" $rec $shots $i $crop
            }
            $target = if ($To) { $c[$c.Count - 1] } else { -1 }
            if ($To -and $target -gt 0.9 -and $left -gt 0.25) {
                Found 'panel content' $Scenario "the $($To.Label) panel, all but shown, isn't its own look (looks $($trace[$i]))" $rec $shots $i $crop
            }
            if ($prev) {
                for ($k = 0; $k -lt $c.Count; $k++) {
                    if ([Math]::Abs($c[$k] - $prev[$k]) -gt 0.85) {
                        Found 'panel pop' $Scenario "panel $k went from $($prev[$k].ToString('0.00')) to $($c[$k].ToString('0.00')) shown in one frame" $rec $shots $i $crop
                    }
                }
            }
            if ($To -and $shownAt -lt 0 -and $target -gt 0.95 -and $left -lt 0.12) { $shownAt = $i }
            elseif ($shownAt -ge 0 -and $left -gt 0.2) {
                Found 'panel changed' $Scenario "the panel changed after it was shown (looks $($trace[$i]))" $rec $shots $i $crop
            }
            if ($To -and $target -gt 0.9 -and -not $glyphless) {
                $ink = Get-Ink $rec $shots[$i] $To.Tile
                if ($ink -lt 0.04) {
                    $glyphless = $true
                    $t = $To.Tile
                    Found 'tile glyph' $Scenario "the open $($To.Label) tile has ink $($ink.ToString('0.000')), closed $($To.ClosedInk.ToString('0.000'))" $rec $shots $i @(($t.Left - $t.Width), ($t.Top - $t.Height), ($t.Left + 2 * $t.Width), ($t.Top + 2 * $t.Height))
                }
            }
            $prev = $c
        }
        # The tile whose panel is shown, in its last frame: the accent ring
        # of the open look (Figma Panel = Open) on all three sides sampled.
        if ($To -and $shownAt -ge 0 -and $shots.Count) {
            $last = $shots.Count - 1
            $look = Get-OpenLook $rec $shots[$last] $To.Tile
            if ($look[0] -lt 3) {
                $t = $To.Tile
                Found 'tile look' $Scenario "the open $($To.Label) tile has $($look[0]) of 3 ring samples" $rec $shots $last @(($t.Left - $t.Width), ($t.Top - $t.Height), ($t.Left + 2 * $t.Width), ($t.Top + 2 * $t.Height))
            }
        }
        if (-not $script:traced.Contains($Scenario)) {
            [void]$script:traced.Add($Scenario)
            Note "  - $Scenario, $($shots.Count) frames at $($rec.Rate().ToString('0')) fps: $($trace -join ' | ')"
        }
    } finally { $rec.Dispose() }
}

# A backdrop in another colour over the one that is there, which stays. They
# go by the same name, so its colour on the screen says that it has come.
function Add-Backdrop([string]$Colour) {
    $over = Start-Backdrop $Colour
    $want = [Drawing.ColorTranslator]::FromHtml($Colour)
    $rec = New-Recorder 8 200 8 8 1
    try {
        Wait-Until -TimeoutMs 15000 -What "the $Colour backdrop on the screen" -Condition {
            $p = $rec.Take().Pixels
            [Math]::Abs($p[0] - $want.B) + [Math]::Abs($p[1] - $want.G) + [Math]::Abs($p[2] - $want.R) -lt 12
        } | Out-Null
    } catch {
        $over | Stop-Process -Force -ErrorAction SilentlyContinue
        throw
    } finally { $rec.Dispose() }
    Move-Pointer 5 5
    Start-Sleep -Milliseconds 500
    return $over
}

# What is wrong with a panel's place over the frames of one opening.
# $Boxes: the card's box per frame (left, top, right, bottom), or $null while
# it isn't revealed. $MayChange: it may go to another size once, from its
# bottom edge.
function Get-PanelJumps([object[]]$Boxes, [bool]$MayChange) {
    $was = $null; $sizes = 0
    for ($i = 0; $i -lt $Boxes.Count; $i++) {
        $b = $Boxes[$i]
        if ($null -eq $b -or ($b[3] - $b[1]) -le 2) {
            if ($was) { [pscustomobject]@{ Frame = $i; What = 'the card is gone while the panel is open' }; $was = $null }
            continue
        }
        if ($was) {
            if ($b[3] -ne $was[3] -or $b[0] -ne $was[0] -or $b[2] -ne $was[2]) {
                [pscustomobject]@{ Frame = $i; What = "the card moved from $($was -join ',') to $($b -join ',')" }
            } elseif ($b[1] -ne $was[1]) {
                $sizes++
                if (-not $MayChange -or $sizes -gt 1) {
                    [pscustomobject]@{ Frame = $i; What = "the card went from $($was[3] - $was[1]) to $($b[3] - $b[1]) px tall" }
                }
            }
        }
        $was = $b
    }
}

# How a card that grows gets there, read from the pixels (KD-416): where its
# top edge is drawn in each frame from the one before its clip changes, for
# 700 ms. A strip in the card's left padding, where nothing of its content
# is, is compared row by row (2 px) with the desktop before and the card at
# the end. Gives the line to print, or why it can't be told.
function Read-Glide($Rec, $Shots, [object[]]$Boxes, [int]$First) {
    $no = { param($why) [pscustomobject]@{ Judged = $false; Line = $why } }
    $last = $Shots.Count - 1
    $from = $First
    while ($from -lt $last -and $Boxes[$from + 1] -and $Boxes[$from + 1][1] -eq $Boxes[$First][1]) { $from++ }
    if ($from -ge $last) { return & $no 'its clip never changed' }
    $old = $Boxes[$from]; $new = $Boxes[$last]
    $clip = $Shots[$from + 1].At
    $rows = [int][Math]::Floor(($old[1] - $new[1]) / 2)
    if ($rows -lt 20) { return & $no "it went from $($old[3] - $old[1]) to $($new[3] - $new[1]) px, too little to read" }
    $x = $new[0] + 3 - $Rec.X; $y = $new[1] - $Rec.Y
    if ($x -lt 0 -or $y -lt 0 -or $x + 6 -gt $Rec.Width -or $y + 2 * $rows -gt $Rec.Height) { return & $no 'it is past the recorded screen' }
    # Three columns of three colours a row.
    $look = { param($shot) , [KaleoCi.Watch]::Blocks($shot.Pixels, $Rec.Width, $x, $y, 6, 2 * $rows, 2) }
    $before = & $look $Shots[$from]
    $after = & $look $Shots[$last]
    $clear = @(for ($r = 0; $r -lt $rows; $r++) {
            $far = 0.0
            for ($k = 9 * $r; $k -lt 9 * $r + 9; $k++) { $far += [Math]::Abs($before[$k] - $after[$k]) }
            if ($far -ge 54) { $r }
        })
    if ($clear.Count -lt 0.8 * $rows) { return & $no "the card is too like what is behind it ($($clear.Count) of $rows rows told apart)" }
    $read = [Collections.Generic.List[object]]::new()
    $frames = 0
    for ($i = $from; $i -le $last -and $Shots[$i].At - $clip -le 700; $i++) {
        $frames++
        $now = & $look $Shots[$i]
        # Rows that are the card's already: the split with the fewest wrong.
        $card = @(foreach ($r in $clear) {
                $a = 0.0; $b = 0.0
                for ($k = 9 * $r; $k -lt 9 * $r + 9; $k++) { $b += [Math]::Abs($now[$k] - $before[$k]); $a += [Math]::Abs($now[$k] - $after[$k]) }
                $a -lt $b
            })
        $wrong = @($card | Where-Object { -not $_ }).Count
        $best = $wrong; $at = 0
        for ($c = 0; $c -lt $card.Count; $c++) {
            if ($card[$c]) { $wrong++ } else { $wrong-- }
            if ($wrong -lt $best) { $best = $wrong; $at = $c + 1 }
        }
        if ($best -gt 0.1 * $card.Count) { continue }
        $top = if ($at -lt $clear.Count) { $clear[$at] } else { -1 }
        $read.Add([pscustomobject]@{ At = $Shots[$i].At - $clip; Row = $top })
    }
    if ($read.Count -lt 0.8 * $frames) { return & $no "its edge could be read in $($read.Count) of $frames frames" }
    # The rounded corner starts a few rows down, the same at every height.
    $corner = $clear[0]
    foreach ($f in $read) {
        $f | Add-Member Tall $(if ($f.Row -lt 0) { $old[3] - $old[1] } else { $new[3] - $new[1] - 2 * ($f.Row - $corner) })
    }
    $start = $read[0].Tall; $end = $read[$read.Count - 1].Tall
    if ($end -lt $new[3] - $new[1] - 4) { return & $no "it was drawn $end px tall at the end, its clip is $($new[3] - $new[1])" }
    $moved = -1.0; $since = 0.0; $still = 0.0; $there = -1.0
    for ($i = 1; $i -lt $read.Count; $i++) {
        if ($read[$i].Tall -eq $read[$i - 1].Tall) { continue }
        if ($moved -lt 0) { $moved = $read[$i].At } else { $still = [Math]::Max($still, $read[$i].At - $since) }
        $since = $read[$i].At
        # Its last 5 % take half the time, a pixel or two a frame.
        if ($read[$i].Tall -ge $start + 0.95 * ($end - $start)) { $there = $read[$i].At; break }
    }
    $heights = @($read | ForEach-Object { $_.Tall } | Select-Object -Unique).Count
    $each = @($read | Where-Object { $_.At -le $there + 200 } | ForEach-Object { "$($_.At.ToString('0')):$($_.Tall)" }) -join ' '
    return [pscustomobject]@{ Judged = $true; Line = "$heights different heights, first moved $($moved.ToString('0')) ms after the clip, 95 % there at $($there.ToString('0')) ms, stood still at most $($still.ToString('0')) ms on the way, recorder $($Rec.Rate().ToString('0')) fps; ms:px $each" }
}

# Records a panel as it opens and judges every frame of its first second and
# a half, from the screen: when its card is first there, where the card and
# its shadow are, and whether what is drawn stands where the card is. $Kind
# is the panel's name in the app's log; the notifications panel's list comes
# 600 ms late (slow-notes). What can't be told is said as NOT JUDGED and is
# red (it throws).
function Watch-Opening([string]$Kind, [int]$N, $Tile) {
    $scenario = "$Kind panel, opening $N"
    $late = $Kind -eq 'Notifications'
    # A list that has never been open doesn't know its size yet.
    $mayChange = $N -eq 1 -and $Kind -in 'Notifications', 'Hidden'
    Move-Pointer $Tile.X $Tile.Y
    Start-Sleep -Milliseconds 300
    $at = Get-LogLength
    $rec = New-Recorder 0 0 $screenW $screenH 300
    try {
        $rec.Start()
        Start-Sleep -Milliseconds 100
        Send-Click $Tile.X $Tile.Y
        $grabbed = $rec.Shots.Count
        Move-Pointer 5 5
        Start-Sleep -Milliseconds 1900
        $shots = $rec.Finish()
        $script:rates.Add($rec.Rate())
        if (-not $grabbed -or $shots.Count -le $grabbed) { throw "NOT JUDGED: $scenario`: no frame from before the press" }
        # The last frame before the press: at most one frame too early.
        $pressed = $shots[$grabbed - 1].At
        $log = Read-LogSince $at
        if ($log -notmatch "panels: shown.*kind=$Kind") { throw "NOT JUDGED: $scenario`: the app didn't say it showed the panel" }
        $answered = ''
        if ($late) {
            $answer = [regex]::Match($log, '(?m)^.*notifications: the list was read.*read=true.*$').Value
            $ms = [regex]::Match($answer, '\bms=(\d+)').Groups[1].Value
            $groups = [regex]::Match($answer, 'groups=(\d+)').Groups[1].Value
            if (-not $ms -or [int]$ms -lt 600 -or -not $groups -or [int]$groups -lt 10) {
                throw "NOT JUDGED: $scenario`: Windows' answer was to come 600 ms late with 10 groups or more (ms '$ms', groups '$groups')"
            }
            $answered = "; Windows' answer after $ms ms, $groups groups"
        }
        $boxes = @(foreach ($shot in $shots) { , (Get-PanelBox $shot) })
        $last = $shots.Count - 1
        $end = $boxes[$last]
        if ($null -eq $end -or $end[3] - $end[1] -le 2) { throw "NOT JUDGED: $scenario`: the panel was not open in the last frame" }
        $first = $grabbed
        while ($first -lt $last -and ($null -eq $boxes[$first] -or $boxes[$first][3] - $boxes[$first][1] -le 2)) { $first++ }
        # Frames of the wait itself: without them nothing was seen of it.
        $waiting = @($shots[$first..$last] | Where-Object { $_.At - $shots[$first].At -lt 450 }).Count
        if ($waiting -lt 8 -or $shots[$last].At - $pressed -lt 1500) {
            throw "NOT JUDGED: $scenario`: $waiting frames of the panel's first 450 ms, the last one $($shots[$last].At - $pressed) ms after the press"
        }
        $crop = @(($end[0] - 40), ($end[1] - 40), ($end[2] + 40), ($end[3] + 40))
        $frameMs = 1000 / [Math]::Max(1, $rec.Rate())
        $shownIn = $shots[$first].At - $pressed
        if ($shownIn -gt 100 + $frameMs) { Found 'panel late' $scenario "its card is on the screen $($shownIn.ToString('0')) ms after the press (at most 100)" $rec $shots $first $crop }
        # The film is a frame of 50 ms coarse; the app's own times, from the
        # click to the panel shown, and what of it went where (KD-428).
        $times = [regex]::Match($log, "(?m)panels: shown.*kind=$Kind ms=(\d+) queued=(\d+) read=(-?\d+) page=(-?\d+) relooked=(\w+)")
        if (-not $times.Success) { throw "NOT JUDGED: $scenario`: the app's log doesn't say how long the panel took" }
        $took = [int]$times.Groups[1].Value
        $parts = "$took ms by the app's log (queued $($times.Groups[2].Value), the screen read by $($times.Groups[3].Value), the page drawn by $($times.Groups[4].Value)$(if ($times.Groups[5].Value -eq 'true') { ', then in another look' }))"
        if ($took -gt 100) { Found 'panel late' $scenario "it showed $parts after the click (at most 100)" $rec $shots $first $crop }
        # In its own tone from its first frame (KD-428): as it fades in, the
        # card's bare left padding is between what was there before and what
        # it ends as. In another tone first it would leave that range. Past
        # its bright rim, which stands up to 5 px further in as it opens.
        $edge = { param($shot) , [KaleoCi.Watch]::Blocks($shot.Pixels, $rec.Width, $end[0] + [int](8 * $script:scale) - $rec.X, $end[3] - 64 - $rec.Y, 4, 24, 2) }
        $ground = & $edge $shots[$grabbed - 1]
        $settled = & $edge $shots[$last]
        $strange = 0.0; $strangeAt = $first
        for ($i = $first; $i -le $last -and $shots[$i].At - $shots[$first].At -lt 420; $i++) {
            $now = & $edge $shots[$i]
            for ($k = 0; $k -lt $now.Length; $k++) {
                $past = [Math]::Max([Math]::Min($ground[$k], $settled[$k]) - $now[$k], $now[$k] - [Math]::Max($ground[$k], $settled[$k]))
                if ($past -gt $strange) { $strange = $past; $strangeAt = $i }
            }
        }
        if ($strange -gt 24) { Found 'panel tone' $scenario "its card shows in another tone before its own (off by $($strange.ToString('0')) of 255)" $rec $shots $strangeAt $crop }
        foreach ($jump in @(Get-PanelJumps $boxes[$first..$last] $mayChange)) {
            Found 'panel jump' $scenario $jump.What $rec $shots ($first + $jump.Frame) $crop
        }
        # Once it has faded in: its foot at the card's bottom in every
        # frame, and its head at the top and its shadow beside it wherever
        # it has the size it ends with. The card is where its shape is.
        $h = [int][Math]::Floor(40 * $script:scale / $block) * $block
        $wide = [int][Math]::Floor(($end[2] - $end[0] - 32) / $block) * $block
        $tallest = [int][Math]::Floor(($end[3] - $end[1]) / $block) * $block
        $footTop = $end[3] - $h - [int](8 * $script:scale)
        $places = @(@{ What = 'foot'; X = $end[0] + 16; Y = $footTop; W = $wide; H = $h }
            @{ What = 'shadow by its foot'; X = $end[0] - 24; Y = $footTop; W = 16; H = $h })
        # The first opening of a list may glide: its head is on its way.
        if (-not $mayChange) {
            $places += @{ What = 'head'; X = $end[0] + 16; Y = $end[1] + [int](8 * $script:scale); W = $wide; H = $h }
            $places += @{ What = 'shadow'; X = $end[0] - 24; Y = $end[1]; W = 16; H = $tallest }
        }
        $worst = 0.0
        foreach ($place in $places) {
            if ($place.X -lt $rec.X -or $place.Y -lt $rec.Y -or $place.X + $place.W -gt $rec.X + $rec.Width -or $place.Y + $place.H -gt $rec.Y + $rec.Height) {
                throw "NOT JUDGED: $scenario`: its $($place.What) is past the recorded screen"
            }
            $look = { param($shot) [KaleoCi.Watch]::Blocks($shot.Pixels, $rec.Width, $place.X - $rec.X, $place.Y - $rec.Y, $place.W, $place.H, $block) }
            $settled = & $look $shots[$last]
            for ($i = $first; $i -lt $last; $i++) {
                if ($shots[$i].At - $shots[$first].At -lt 420) { continue }
                $now = & $look $shots[$i]
                $off = 0.0
                for ($k = 0; $k -lt $now.Length; $k++) { $off = [Math]::Max($off, [Math]::Abs($now[$k] - $settled[$k])) }
                $worst = [Math]::Max($worst, $off)
                if ($off -gt 24) { Found 'panel jump' $scenario "the card's $($place.What) isn't drawn where the card is (off by $($off.ToString('0')) of 255)" $rec $shots $i $crop }
            }
        }
        $tall = @($boxes[$first..$last] | Where-Object { $_ } | ForEach-Object { $_[3] - $_[1] } | Select-Object -Unique)
        Note "- $scenario`: on the screen $($shownIn.ToString('0')) ms after the press, $parts$answered; $($last - $first + 1) frames at $($rec.Rate().ToString('0')) fps, card $($tall -join ' then ') px tall, drawn off by at most $($worst.ToString('0'))"
        if ($late -and $N -eq 1) {
            # Numbers to judge by hand: a slow runner alone isn't red.
            $glide = Read-Glide $rec $shots $boxes $first
            if ($glide.Judged) { Note "- $scenario, how it grew: $($glide.Line)" }
            else { Found 'panel glide' $scenario "NOT JUDGED: $($glide.Line)" $rec $shots $last $crop }
        }
        # Its waiting rows: 300 ms after its first frame, half way to Windows'
        # answer. Any frame rate, so by the clock.
        $rows = $first
        while ($rows -lt $last -and $shots[$rows + 1].At - $shots[$first].At -le 300) { $rows++ }
        if ($late -and $N -le 2) { Write-Crop $rec $shots[$rows] $crop[0] $crop[1] $crop[2] $crop[3] "late-list-$N-waiting" }
        if ($N -eq 1) { Write-Crop $rec $shots[$last] $crop[0] $crop[1] $crop[2] $crop[3] "opening-$Kind" }
    } finally { $rec.Dispose() }
    Send-Click $Tile.X $Tile.Y
    Move-Pointer 5 5
    Start-Sleep -Milliseconds 900
}

# The notifications panel's list as it opens, Windows' answer 600 ms late: in
# no frame from the panel's first one on may the card be empty where the quiet
# rows and then the list stand (KD-640). Only a strip of the card is grabbed,
# from its empty padding over the list's left half, so more frames are seen.
# $Card: the panel's box, read from an earlier opening; its left and its
# bottom edge are the same in every one.
function Watch-BellList([int]$N, $Tile, [int[]]$Card) {
    $scenario = "The bell's list, opening $N"
    $s = $script:scale
    # Under the heading and over the foot of the smallest card, 480 px tall.
    $x = $Card[0] + [int](8 * $s); $y = $Card[3] - [int](424 * $s)
    $wide = [int](208 * $s); $high = [int](200 * $s)
    Move-Pointer $Tile.X $Tile.Y
    Start-Sleep -Milliseconds 300
    $at = Get-LogLength
    $rec = New-Recorder $x $y $wide $high 600
    try {
        $rec.Start()
        Start-Sleep -Milliseconds 100
        Send-Click $Tile.X $Tile.Y
        $grabbed = $rec.Shots.Count
        Move-Pointer 5 5
        Start-Sleep -Milliseconds 1900
        $shots = $rec.Finish()
        $script:rates.Add($rec.Rate())
        if (-not $grabbed -or $shots.Count -le $grabbed) { throw "NOT JUDGED: no frame from before the press" }
        $answer = [regex]::Match((Read-LogSince $at), '(?m)^.*notifications: the list was read.*read=true.*$').Value
        $ms = [regex]::Match($answer, '\bms=(\d+)').Groups[1].Value
        $groups = [regex]::Match($answer, 'groups=(\d+)').Groups[1].Value
        if (-not $ms -or [int]$ms -lt 600 -or -not $groups -or [int]$groups -lt 10) {
            throw "NOT JUDGED: Windows' answer was to come 600 ms late with 10 groups or more (ms '$ms', groups '$groups')"
        }
        $first = $grabbed
        while ($first -lt $shots.Count) {
            $box = Get-PanelBox $shots[$first]
            if ($null -ne $box -and $box[3] - $box[1] -gt 2) { break }
            $first++
        }
        if ($first -eq $shots.Count) { throw "NOT JUDGED: the panel was not seen open" }
        $frames = @($shots[$first..($shots.Count - 1)])
        $end = Get-PanelBox $frames[$frames.Count - 1]
        if ($null -eq $end -or $end[0] -ne $Card[0] -or $end[3] -ne $Card[3]) { throw "NOT JUDGED: the card ends at '$($end -join ',')', not where it was read ($($Card -join ','))" }
        $read = Read-BellList $frames $wide $high ([int](5 * $s)) ([int](10 * $s))
        Note "- $scenario`: $($read.Looked) frames looked at ($($rec.Rate().ToString('0')) fps, at most $($read.Step.ToString('0')) ms apart where the list comes; $($read.Fading) more before them as the panel fades in, by $($read.FadedBy.ToString('0')) ms), LOWEST $($read.Lowest.Stands.ToString('0.0')) of 255 at $($read.Lowest.At.ToString('0')) ms (empty is under $($read.Limit)); quiet rows $($read.Rows.ToString('0.0')), list $($read.List.ToString('0.0')); Windows' answer after $ms ms, $groups groups; $($read.Empty.Count) frames empty"
        Note "  ms:stands out $($read.Series)"
        # The lowest frame, the one before it and the settled list.
        $k = $read.Lowest.Frame
        Write-Png $frames[[Math]::Max(0, $k - 1)].Pixels $wide $high "bell-$N-before-lowest"
        Write-Png $frames[$k].Pixels $wide $high "bell-$N-lowest"
        Write-Png $frames[$frames.Count - 1].Pixels $wide $high "bell-$N-list"
        if ($read.Empty.Count) {
            $gone = $read.Empty
            $found.Add([pscustomobject]@{ Kind = 'panel empty'; Scenario = $scenario; What = "nothing on the card in $($gone.Count) frames, from $($gone[0].At.ToString('0')) to $($gone[$gone.Count - 1].At.ToString('0')) ms" })
            Note "  - RED: nothing stands on the card in $($gone.Count) frames, from $($gone[0].At.ToString('0')) to $($gone[$gone.Count - 1].At.ToString('0')) ms after the panel's first one"
        }
    } finally {
        # Shut for the next one, also when this one couldn't be judged.
        $now = Get-PanelBox $rec.Take()
        $rec.Dispose()
        if ($null -ne $now) { Send-Click $Tile.X $Tile.Y }
        Move-Pointer 5 5
        Start-Sleep -Milliseconds 900
    }
}

# Kaleo's Alt+Tab with the UI thread held up for 300 ms once the page has
# laid it out (alt-tab-late): by then the keys are Windows', whose own
# switcher is on the screen, and ours must not show in any frame (KD-439).
# Holding only the page back would show nothing: a free UI thread has closed
# ours by then. What the app logged is judged too, as a card that is there
# for a few milliseconds can fall between two frames.
function Watch-LateSwitcher([int]$N, [IntPtr]$Front, [IntPtr]$Before) {
    $scenario = "Alt+Tab too late, $N"
    foreach ($window in $Before, $Front) {
        # An input of its own first, so Windows lets the front change.
        [KaleoCi.Native]::mouse_event(0x0001, 0, 0, 0, [UIntPtr]::Zero)
        [void][KaleoCi.Keys]::SetForegroundWindow($window)
        Start-Sleep -Milliseconds 400
        if ([KaleoCi.Keys]::GetForegroundWindow() -ne $window) { throw "NOT JUDGED: $scenario`: a window did not come to the front to start from" }
    }
    $at = Get-LogLength
    $rec = New-Recorder 0 0 $screenW $screenH 300
    try {
        $rec.Start()
        Start-Sleep -Milliseconds 100
        [KaleoCi.Keys]::keybd_event(0x12, 0, 0, [UIntPtr]::Zero)
        try {
            [KaleoCi.Keys]::keybd_event(0x09, 0, 0, [UIntPtr]::Zero)
            [KaleoCi.Keys]::keybd_event(0x09, 0, 2, [UIntPtr]::Zero)
            Start-Sleep -Milliseconds 1300
            $shots = $rec.Finish()
        } finally { [KaleoCi.Keys]::keybd_event(0x12, 0, 2, [UIntPtr]::Zero) }
        $script:rates.Add($rec.Rate())
        Start-Sleep -Milliseconds 700
        $log = Read-LogSince $at
        if ($log -notmatch 'shortcuts: Alt\+Tab windows=') { throw "NOT JUDGED: $scenario`: the app didn't take the Tab" }
        if ($log -notmatch 'Alt\+Tab went to Windows') { throw "NOT JUDGED: $scenario`: Windows wasn't given the keys" }
        $on = @(for ($i = 0; $i -lt $shots.Count; $i++) {
                $box = Get-PanelBox $shots[$i]
                if ($box -and $box[3] - $box[1] -gt 2) { $i }
            })
        if ($on.Count) {
            $box = Get-PanelBox $shots[$on[0]]
            Found 'switcher late' $scenario "Kaleo's is on the screen in $($on.Count) frames, with the keys given to Windows" $rec $shots $on[0] @(($box[0] - 20), ($box[1] - 20), ($box[2] + 20), ($box[3] + 20))
        }
        $logged = $log -match 'shortcuts: Alt\+Tab shown'
        if ($logged -and -not $on.Count) { Found 'switcher late' $scenario "the app logs that Kaleo's showed, with the keys given to Windows" $rec $shots ($shots.Count - 1) @(0, 0, $screenW, $screenH) }
        # The Tab the hook sent went to Windows: its Alt+Tab goes back.
        $front = [KaleoCi.Keys]::GetForegroundWindow()
        if ($front -ne $Before) { throw "NOT JUDGED: $scenario`: Windows' own Alt+Tab did not bring the window before forward" }
        Note "- $scenario`: ours in $($on.Count) of $($shots.Count) frames at $($rec.Rate().ToString('0')) fps, shown by the app's log: $logged; Windows' own went to the window before"
        if ($N -eq 1) { Write-Crop $rec $shots[$shots.Count - 1] 0 0 $screenW $screenH 'late-switcher-windows-own' }
    } finally { $rec.Dispose() }
}

# Records a tile while it is clicked and the pointer stays on it, and
# judges its glyph in every frame once its panel is shown.
function Watch-Tile([string]$Scenario, $Tile, [double]$ClosedInk) {
    $x = $Tile.Left - $Tile.Width; $y = $Tile.Top - $Tile.Height
    $rec = New-Recorder $x $y (3 * $Tile.Width) (3 * $Tile.Height) 120
    try {
        $rec.Start()
        Send-Click $Tile.X $Tile.Y
        Start-Sleep -Milliseconds 900
        $shots = $rec.Finish()
        $script:rates.Add($rec.Rate())
        $inks = [Collections.Generic.List[string]]::new()
        $looks = [Collections.Generic.List[string]]::new()
        $flagged = $false
        for ($i = 0; $i -lt $shots.Count; $i++) {
            if (-not $shots[$i].Shown[1]) { continue }
            $ink = Get-Ink $rec $shots[$i] $Tile
            $inks.Add($ink.ToString('0.00'))
            # Ink is the share of the tile's middle that stands apart from its
            # own fill: a glyph in any colour on any fill counts, a glyph the
            # colour of its fill doesn't.
            if (-not $flagged -and $ink -lt 0.04) {
                $flagged = $true
                Found 'tile glyph' $Scenario "the open tile has ink $($ink.ToString('0.000')), closed $($ClosedInk.ToString('0.000')), the pointer on it" $rec $shots $i @($x, $y, ($x + 3 * $Tile.Width), ($y + 3 * $Tile.Height))
            }
            # Once its panel is on screen, the open look (Figma Panel = Open):
            # the accent ring on all three sides sampled, and the glyph in ink
            # (on a glyph-only tile, where the glyph is all there is).
            if (-not $flagged -and $i -ge $shots.Count - 10) {
                $look = Get-OpenLook $rec $shots[$i] $Tile
                $looks.Add("ring $($look[0]) sat $($look[1].ToString('0.00'))")
                $glyphOnly = $Tile.Width -le 1.3 * $Tile.Height
                if ($look[0] -lt 3 -or ($glyphOnly -and $look[1] -gt 0.3)) {
                    $flagged = $true
                    Found 'tile look' $Scenario "the open tile has $($look[0]) of 3 ring samples and glyph saturation $($look[1].ToString('0.00')), the pointer on it" $rec $shots $i @($x, $y, ($x + 3 * $Tile.Width), ($y + 3 * $Tile.Height))
                }
            }
        }
        if (-not $script:traced.Contains($Scenario)) {
            [void]$script:traced.Add($Scenario)
            Note "  - $Scenario, ink while open (closed $($ClosedInk.ToString('0.00'))): $($inks -join ' '); look at the end: $($looks -join ', ')"
        }
    } finally { $rec.Dispose() }
}

function Write-Settings([string]$Size, [string[]]$Pins = @(), [string]$Edge = '') {
    $pinned = @($Pins | ForEach-Object {
            @{ name = [IO.Path]::GetFileNameWithoutExtension($_); identity = @{ exe = $_ }; launch = @{ kind = 'exe'; path = $_ } }
        })
    $json = @{
        version = 4; taskbar = @{ mode = 'full' }; dock = @{ size = $Size; reserveSpace = $true }
        apps = @{ pinned = $pinned; importedTaskbarPins = $true }
    }
    if ($Edge) { $json.dock.edge = $Edge }
    $json = $json | ConvertTo-Json -Depth 6
    New-Item -ItemType Directory -Force -Path $script:DataDir | Out-Null
    Set-Content -Path (Join-Path $script:DataDir 'settings.json') -Value $json -Encoding utf8NoBOM
}

# A wallpaper of one colour (what the dock's tone reads), saved and broadcast.
Add-Type -Namespace KaleoCi -Name Paper -MemberDefinition '[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfoW(uint action, uint param, string value, uint flags);'
function Set-Paper([string]$Colour) {
    $paper = Join-Path $OutDir "paper-$($Colour.TrimStart('#')).bmp"
    $bitmap = New-Object Drawing.Bitmap 64, 64
    $g = [Drawing.Graphics]::FromImage($bitmap)
    $g.Clear([Drawing.ColorTranslator]::FromHtml($Colour))
    $g.Dispose()
    $bitmap.Save($paper, [Drawing.Imaging.ImageFormat]::Bmp)
    $bitmap.Dispose()
    [void][KaleoCi.Paper]::SystemParametersInfoW(0x14, 0, $paper, 3) # SPI_SETDESKWALLPAPER
}

# A dock button's box once it holds still: the tray lays out (and a tile
# can still be easing in) after its name is there, and a box read
# mid-way is smaller and off to one side.
function Get-SteadyButton([string]$Pattern, [int]$TimeoutMs = 10000) {
    $last = Get-DockButton $Pattern $TimeoutMs
    for ($i = 0; $i -lt 20; $i++) {
        Start-Sleep -Milliseconds 150
        $now = Get-DockButton $Pattern $TimeoutMs
        if ($now.Left -eq $last.Left -and $now.Top -eq $last.Top -and $now.Width -eq $last.Width -and $now.Height -eq $last.Height) { return $now }
        $last = $now
    }
    return $last
}

# The tray's tiles: where to click, and the box whose ink is the glyph.
function Get-Tiles {
    $tiles = [ordered]@{
        battery = Get-SteadyButton '^Battery '
        wifi = Get-SteadyButton '^Wi-Fi'
        clock = Get-SteadyButton '^\d{1,2}:\d{2}, '
    }
    # The sound tile opens from its own padding, right of the slider. Its
    # box is the whole tile (40 px high, 12 px padding and a 1 px border
    # round the mute button, which overhangs the padding by 4 px, and the
    # slider), so the open look's ring check finds the tile's own edge;
    # its glyph's ink is the mute button's.
    # Down to its glyph it has no slider.
    try {
        $mute = Get-SteadyButton '^(Mute|Unmute) ' 3000
        $slider = Get-SteadyButton '^(Speakers|Headphones) volume$' 3000
        $s = $script:scale
        $left = $mute.Left - [int](9 * $s)
        $right = $slider.Left + $slider.Width + [int](13 * $s)
        $top = $slider.Y - [int](20 * $s)
        $tiles['sound'] = [pscustomobject]@{
            X = $slider.Left + $slider.Width + [int](4 * $s); Y = $slider.Y
            Left = $left; Top = $top; Width = $right - $left; Height = [int](40 * $s); Name = 'sound'
            Glyph = $mute
        }
    } catch { Write-Host "no sound tile with a slider: $($_.Exception.Message)" }
    foreach ($key in $tiles.Keys) {
        $t = $tiles[$key]
        Write-Host "tile $key at $($t.Left),$($t.Top) $($t.Width)x$($t.Height)"
    }
    return $tiles
}

function Send-Keys([byte[]]$Down) {
    foreach ($k in $Down) { [KaleoCi.Keys]::keybd_event($k, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 30 }
    # A copy: Reverse turns the caller's own array round, and its next press with it.
    $up = [byte[]]$Down.Clone()
    [array]::Reverse($up)
    foreach ($k in $up) { [KaleoCi.Keys]::keybd_event($k, 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 30 }
}

$paperWas = (Get-ItemProperty 'HKCU:\Control Panel\Desktop' -Name WallPaper -ErrorAction SilentlyContinue).WallPaper
$animationWas = Get-AnimationEffects
Set-AnimationEffects $true
$backdrop = $null
$apps = @()
$script:rates = [Collections.Generic.List[double]]::new()
$script:traced = [Collections.Generic.HashSet[string]]::new()
try {
    Note "## $Name"
    $null = Install-Dock $Installer
    Remove-Item (Join-Path $script:DataDir 'settings.json') -ErrorAction SilentlyContinue
    $backdrop = Start-Backdrop '#D8D4CC'
    function Start-Watched([string]$More = '') {
    # A new start is a new popups' window.
    $script:popup = [IntPtr]::Zero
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
    # quiet-auto and toast-cue let the surfaces' corners be checked on the
    # Island and a toast; a build without them ignores them.
    $run = Start-Dock (Join-Path $BenchDir 'kaleo-dock-bench.exe') "renderer-limit,quiet-auto,toast-cue$More"
    Remove-Item Env:\KALEO_TRAY_SAMPLE, Env:\KALEO_CONTROL_SAMPLE, Env:\KALEO_BLUR, Env:\KALEO_LOG -ErrorAction SilentlyContinue
    Wait-Until -TimeoutMs 15000 -What 'panels ready' -Condition { (Read-LogSince $at) -match 'panels ready' } | Out-Null
    Move-Pointer 5 5
    Start-Sleep -Milliseconds 800
    return $run
    }
    $run = Start-Watched

    $script:screenW = [KaleoCi.Native]::GetSystemMetrics(0)
    $script:screenH = [KaleoCi.Native]::GetSystemMetrics(1)
    $script:scale = Get-DisplayScale
    $scale = $script:scale
    $script:frame = Get-DockWindowFrame
    $script:band = Get-DockWindowRect
    $icon = Get-DockButton '^File Explorer'
    $tiles = Get-Tiles
    $empty = [int](($icon.X + $tiles.battery.X) / 2)
    Note "Screen $($screenW)x$($screenH) at $([int]($scale * 100))%; dock window $($frame.Left),$($frame.Top)-$($frame.Right),$($frame.Bottom); glass from $($band.Top)"

    # What Windows draws as the caption of a window of the old shape, this
    # size, this title, on this screen: what the watcher looks for. Painted
    # on a throwaway window above the dock, away from everything watched.
    $script:captions = @([KaleoCi.Watch]::PaintCaptions($frame.Left, [int](40 * $scale), $frame.Right - $frame.Left, $frame.Bottom - $frame.Top, 'Kaleo Dock'))
    if (-not $script:captions.Count) { throw 'Windows did not paint a reference caption' }
    foreach ($c in $script:captions) {
        Write-Png $c.Pixels $c.Width $c.Top "reference-caption-$(if ($c.Active) { 'active' } else { 'inactive' })"
    }
    Note "Reference caption: $($script:captions[0].Top) px tall over a $($script:captions[0].Width) px window, inactive and active (PNGs reference-caption-*)"

    if ($Expect -eq 'corners') {
        # Only the dock's top corners, on six starts.
        Test-Corners 'corners, right after a start'
        for ($n = 0; $n -lt 5; $n++) {
            Stop-Dock (Join-Path $BenchDir 'kaleo-dock-bench.exe') $run.Process
            $run = Start-Watched
            Test-Corners 'corners, right after a start'
        }
    } elseif ($Expect -eq 'rows') {
        # Only the notifications panel's list. Once to read where its card
        # is, then a new start, so that the first opening is a first one.
        $over = $null
        try {
            Note ''
            Note "### $Name, the bell's list as it opens, Windows' notifications 600 ms late"
            $over = Add-Backdrop '#2060C0'
            foreach ($round in 'read', 'judge') {
                Stop-Dock (Join-Path $BenchDir 'kaleo-dock-bench.exe') $run.Process
                Write-Settings 'm' @('cmd', 'notepad' | ForEach-Object { Join-Path $env:SystemRoot "System32\$_.exe" }) 'bottom'
                $run = Start-Watched ',slow-notes=600'
                $script:scale = Get-DisplayScale
                $tile = Get-SteadyButton '^Notifications(,|$)'
                if ($round -eq 'read') {
                    Send-Click $tile.X $tile.Y
                    Move-Pointer 5 5
                    Start-Sleep -Milliseconds 2000
                    $rec = New-Recorder 8 200 8 8 1
                    try { $card = Get-PanelBox $rec.Take() } finally { $rec.Dispose() }
                    if ($null -eq $card) { throw "NOT JUDGED: the panel didn't open" }
                    Note "The card stands at $($card -join ',')."
                } else {
                    for ($n = 1; $n -le 3; $n++) {
                        try { Watch-BellList $n $tile $card } catch { Stopped "The bell's list, opening $n" $_ }
                    }
                }
            }
        } catch { Stopped "the bell's list" $_ } finally {
            if ($over) { $over | Stop-Process -Force -ErrorAction SilentlyContinue }
        }
    } else {
    try {
        # 1. Hover: 20 crossings of the top edge.
        Note ''
        Note "### $Name, hover"
        # Right after a start: what Windows painted while the window was set
        # up is still in its surface, until the page draws over it.
        Test-Corners 'corners, right after a start'
        for ($n = 0; $n -lt 5; $n++) {
            Stop-Dock (Join-Path $BenchDir 'kaleo-dock-bench.exe') $run.Process
            $run = Start-Watched
            Test-Corners 'corners, right after a start'
            Watch-Crossing 'hover, right after a start' @($icon.X, $empty)[$n % 2]
        }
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
        # A window's bottom edge where a snapped window's is, at the glass
        # top: the pointer crossing there sees that window's own resize
        # cursor above the glass (as above Windows' taskbar), never one on
        # the dock.
        $edge = Start-Process notepad.exe -PassThru
        Wait-Until -TimeoutMs 10000 -What 'Notepad window' -Condition { $edge.Refresh(); $edge.MainWindowHandle -ne [IntPtr]::Zero } | Out-Null
        [void][KaleoCi.Keys]::MoveWindow($edge.MainWindowHandle, $icon.X - [int](150 * $scale), $band.Top - [int](300 * $scale), [int](400 * $scale), [int](300 * $scale), $true)
        Start-Sleep -Milliseconds 600
        for ($n = 0; $n -lt 4; $n++) {
            Send-PointerTo $icon.X ($band.Top - [int](40 * $scale))
            Start-Sleep -Milliseconds 300
            [void](Watch-Dock 'hover, a window edge at the glass' {
                    for ($y = $band.Top - [int](12 * $scale); $y -le $band.Top + [int](12 * $scale); $y++) {
                        Send-PointerTo $icon.X $y
                        [Threading.Thread]::Sleep(12)
                    }
                    for ($y = $band.Top + [int](12 * $scale); $y -ge $band.Top - [int](12 * $scale); $y--) {
                        Send-PointerTo $icon.X $y
                        [Threading.Thread]::Sleep(12)
                    }
                })
        }
        $edge | Stop-Process -Force -ErrorAction SilentlyContinue
        if ($script:edgeCursors.Count) {
            Note "  - resize cursors under the dock's clear room (other windows' own edges, not the dock): $(($script:edgeCursors.GetEnumerator() | ForEach-Object { "$($_.Key) x$($_.Value)" }) -join '; ')"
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
            # The owner's next move: the pointer back across the dock's top.
            Watch-Crossing 'switching, then a crossing' $hold.X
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
            Watch-Crossing 'minimise, then a crossing' $hold.X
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
        $flips = @(@{ Colour = '#15171C'; Hover = $false }, @{ Colour = '#ECE8E0'; Hover = $true }, @{ Colour = '#15171C'; Hover = $true }, @{ Colour = '#ECE8E0'; Hover = $false })
        foreach ($flip in $flips) {
            if ($flip.Hover) { Send-PointerTo $icon.X $icon.Y } else { Move-Pointer 5 5 }
            Start-Sleep -Milliseconds 500
            $since = Get-LogLength
            [void](Watch-Dock "tone to $($flip.Colour)$(if ($flip.Hover) { ', pointer on the dock' })" {
                    Set-Paper $flip.Colour
                    Start-Sleep -Milliseconds 2000
                })
            $line = if ((Read-LogSince $since) -match 'tone: (picked|unchanged)[^\r\n]*') { $Matches[0] } else { 'no tone line' }
            Note "  - wallpaper $($flip.Colour): $line"
            Watch-Crossing 'tone, then a crossing' $icon.X
        }
        # What Windows sends a window whose active state changes (and what
        # the window library sends the dock itself when it sets the tone),
        # with the pointer away; then the pointer comes across the top.
        $dockHwnd = Get-DockHwnd
        for ($n = 0; $n -lt 4; $n++) {
            Move-Pointer 5 5
            Start-Sleep -Milliseconds 300
            [void](Watch-Dock 'activation message at rest' {
                    [void][KaleoCi.Probe]::NcActivate($dockHwnd, $true)
                    Start-Sleep -Milliseconds 300
                    [void][KaleoCi.Probe]::NcActivate($dockHwnd, $false)
                    Start-Sleep -Milliseconds 300
                })
            Watch-Crossing 'activation message, then a crossing' @($icon.X, $empty)[$n % 2]
        }
        Move-Pointer 5 5
        Start-Sleep -Milliseconds 800
    } catch { Stopped 'tone' $_ }

    try {
        # 5. Panels. First each one's settled look (opened, given 1.5 s).
        Note ''
        Note "### $Name, panels"
        $script:panelRec = New-Recorder 0 0 $screenW $screenH 1
        $script:emptyShot = $panelRec.Take()
        $script:panels = [ordered]@{}
        $area = $null
        foreach ($key in $tiles.Keys) {
            $tile = $tiles[$key]
            $closedInk = Get-Ink $panelRec $emptyShot $tile
            Send-Click $tile.X $tile.Y
            Move-Pointer 5 5
            Start-Sleep -Milliseconds 1500
            $shot = $panelRec.Take()
            $box = Get-PanelBox $shot
            if (-not $box) {
                Note "- the $key panel did not open from a click at $($tile.X),$($tile.Y); left out"
                continue
            }
            $panels[$key] = [pscustomobject]@{ Label = $key; Tile = $tile; Shot = $shot; Box = $box; ClosedInk = $closedInk }
            $area = Join-Box $area @(($box[0] - 8), ($box[1] - 8), ($box[2] + 8), $box[3])
            $area = Join-Box $area @(($tile.Left - $tile.Width), ($tile.Top - $tile.Height), ($tile.Left + 2 * $tile.Width), ($tile.Top + 2 * $tile.Height))
            Note "- $key panel at $($box -join ','); tile ink closed $($closedInk.ToString('0.000')), open $((Get-Ink $panelRec $shot $tile).ToString('0.000'))"
            Write-Crop $panelRec $shot ($box[0] - 8) ($box[1] - 8) ($box[2] + 8) $frame.Bottom "settled-$key"
            Send-Click $tile.X $tile.Y
            Move-Pointer 5 5
            Start-Sleep -Milliseconds 900
        }
        if (-not $area) { throw 'no panel opened' }
        $script:panelArea = @([Math]::Max(0, $area[0]), [Math]::Max(0, $area[1]), [Math]::Min($screenW, $area[2]), [Math]::Min($screenH, [Math]::Max($area[3], $frame.Bottom)))
        Note "- recorded area $($panelArea -join ',')"
        for ($rep = 0; $rep -lt 10; $rep++) {
            foreach ($key in $panels.Keys) {
                $p = $panels[$key]
                Watch-Panel "open $key" $null $p { Send-Click $p.Tile.X $p.Tile.Y; Move-Pointer 5 5 }
                Watch-Panel "close $key" $p $null { Send-Click $p.Tile.X $p.Tile.Y; Move-Pointer 5 5 } 700
            }
        }
        # The pointer stays on the tile, as a person's does after a click.
        for ($rep = 0; $rep -lt 3; $rep++) {
            foreach ($key in $panels.Keys) {
                $p = $panels[$key]
                Watch-Panel "open $key, pointer stays" $null $p { Send-Click $p.Tile.X $p.Tile.Y }
                Watch-Panel "close $key, pointer stays" $p $null { Send-Click $p.Tile.X $p.Tile.Y } 700
                Move-Pointer 5 5
                Start-Sleep -Milliseconds 300
            }
        }
        $keys = @($panels.Keys)
        for ($i = 0; $i -lt $keys.Count; $i++) {
            foreach ($j in 1, 2) {
                $from = $panels[$keys[$i]]; $to = $panels[$keys[($i + $j) % $keys.Count]]
                if ($from.Label -eq $to.Label) { continue }
                Send-Click $from.Tile.X $from.Tile.Y
                Move-Pointer 5 5
                Start-Sleep -Milliseconds 1200
                Watch-Panel "switch $($from.Label) to $($to.Label)" $from $to { Send-Click $to.Tile.X $to.Tile.Y; Move-Pointer 5 5 } 1100
                Send-Click $to.Tile.X $to.Tile.Y
                Move-Pointer 5 5
                Start-Sleep -Milliseconds 900
            }
        }
    } catch { Stopped 'panels' $_ }

    try {
        # 6. The owner's tray: dark tone, the tiles down to their glyphs
        # (a large dock and more apps than fit), each tile opened with the
        # pointer left on it.
        Note ''
        Note "### $Name, tiles in the dark tone, glyphs only"
        Set-Paper '#15171C'
        # Settings are read at start: quit, write a large dock with more
        # pinned apps than fit beside the full tiles, start again.
        Stop-Dock (Join-Path $BenchDir 'kaleo-dock-bench.exe') $run.Process
        # The settings from before, File Explorer's pin and all, for the
        # scenarios after this one.
        $script:settingsBefore = Get-Content (Join-Path $script:DataDir 'settings.json') -Raw -ErrorAction SilentlyContinue
        $pins = @('cmd', 'notepad', 'charmap', 'mspaint', 'write', 'calc', 'mstsc', 'msinfo32', 'taskmgr', 'osk', 'magnify', 'dxdiag', 'perfmon', 'resmon', 'winver', 'cleanmgr', 'control', 'sndvol') |
            ForEach-Object { Join-Path $env:SystemRoot "System32\$_.exe" } | Where-Object { Test-Path $_ }
        Write-Settings 'l' $pins
        $run = Start-Watched
        Start-Sleep -Milliseconds 1500
        $script:frame = Get-DockWindowFrame
        $script:band = Get-DockWindowRect
        Note "- $($pins.Count) apps pinned, size L"
        $dark = Get-Tiles
        $script:panelRec = New-Recorder 0 0 $screenW $screenH 1
        $rest = $panelRec.Take()
        foreach ($key in 'battery', 'wifi') {
            $t = $dark[$key]
            Note "- $key tile $($t.Width)x$($t.Height) ($(if ($t.Width -le 1.3 * $t.Height) { 'glyph only' } else { 'full tile' }))"
            $closedInk = Get-Ink $panelRec $rest $t
            for ($rep = 0; $rep -lt 5; $rep++) {
                Watch-Tile "open $key, dark, pointer stays" $t $closedInk
                Send-Click $t.X $t.Y
                Move-Pointer 5 5
                Start-Sleep -Milliseconds 700
            }
        }
    } catch { Stopped 'tiles' $_ }

    # 7. The pale bar (KD-007) on the other surfaces: a menu, a toast and
    # the Island, then again after a theme change and a scale change.
    try {
        Note ''
        Note "### $Name, the top corners of every surface"
        Stop-Dock (Join-Path $BenchDir 'kaleo-dock-bench.exe') $run.Process
        # The tiles scenario pinned 17 test apps in place of the taskbar's
        # pins; the menu's corners are judged on File Explorer's menu.
        if ($script:settingsBefore) {
            Set-Content -Path (Join-Path $script:DataDir 'settings.json') -Value $script:settingsBefore -Encoding utf8NoBOM -NoNewline
        }
        $at = Get-LogLength
        $run = Start-Watched
        $script:frame = Get-DockWindowFrame
        $script:band = Get-DockWindowRect
        Test-Corners 'corners, dock'
        Test-MenuCorners 'corners, menu'
        if ($Expect -eq 'clean') {
            try { for ($n = 1; $n -le 6; $n++) { Watch-MenuAfterMenu $n } } catch { Stopped 'a tall menu after a short one' $_ }
        }
        # Only an older build's run, where the corners are not judged
        # (-Expect caught), may go on without the cues; this build's never.
        if ($Expect -eq 'caught' -and -not (Test-CueOffered 'KaleoBench.Toast')) {
            Note "  $Name's bench has no toast or Do Not Disturb cue: its toast and Island corners are not looked at"
        } else {
            Send-Cue 'KaleoBench.Toast'
            $toast = Wait-Shown 'Kaleo Dock toast'
            Start-Sleep -Milliseconds 500
            Test-SurfaceCorners $toast 'corners, toast'
            # The dock drops a Do Not Disturb switch made before Windows has
            # said how it stands; on a runner that has taken 40 s.
            Wait-Until -TimeoutMs 120000 -What 'quiet: ready' -Condition { (Read-LogSince $at) -match 'quiet: ready' } | Out-Null
            Send-Cue 'KaleoBench.QuietAuto.On'
            $island = Wait-Shown 'Kaleo Dock Island' 30000
            Start-Sleep -Milliseconds 800
            Test-SurfaceCorners $island 'corners, Island'
            Send-Cue 'KaleoBench.QuietAuto.Off'
            Start-Sleep -Milliseconds 800
        }

        Note '- theme change: apps and Windows dark'
        $toneWas = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' -Name AppsUseLightTheme -ErrorAction SilentlyContinue).AppsUseLightTheme
        try {
            Set-AppTone 'dark'
            Start-Sleep -Seconds 2
            Test-Corners 'corners, dock after a theme change'
            Test-MenuCorners 'corners, menu after a theme change'
        } finally { Set-AppTone $(if ($toneWas -eq 0) { 'dark' } else { 'light' }) }
        Start-Sleep -Seconds 1

        Note '- scale change: 100% to 125%, live'
        try {
            Set-DisplayScale 125
            Start-Sleep -Seconds 4
            # The system DPI of this process stays what it was at its start;
            # the dock window's own is the live one.
            $script:scale = [KaleoCi.Native]::GetDpiForWindow((Get-DockHwnd)) / 96.0
            $script:frame = Get-DockWindowFrame
            $script:band = Get-DockWindowRect
            Note "  dock window $($frame.Left),$($frame.Top)-$($frame.Right),$($frame.Bottom) at $([int]($script:scale * 100))%"
            # The backdrop must still be where it was: grown over the dock
            # and past the screen it is a full-screen app to Windows, and
            # the dock steps aside for it (KD-136).
            $under = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI backdrop')
            if ($under -ne [IntPtr]::Zero) {
                $place = Get-WindowRect $under
                $whole = [KaleoCi.Native]::GetSystemMetrics(0) * [KaleoCi.Native]::GetSystemMetrics(1)
                $covers = ($place.Right - $place.Left) * ($place.Bottom - $place.Top) -ge $whole
                Note "  the backdrop is at $($place.Left),$($place.Top)-$($place.Right),$($place.Bottom)$(if ($covers) { ': it covers the whole screen, so the dock steps aside for it' })"
            }
            Test-Corners 'corners, dock after a scale change'
            Test-MenuCorners 'corners, menu after a scale change'
        } finally {
            Set-DisplayScale 100
            Start-Sleep -Seconds 3
            # The system DPI of this process stays what it was at its start;
            # the dock window's own is the live one.
            $script:scale = [KaleoCi.Native]::GetDpiForWindow((Get-DockHwnd)) / 96.0
            $script:frame = Get-DockWindowFrame
            $script:band = Get-DockWindowRect
        }
    } catch { Stopped 'surface corners' $_ }

    # 8. The dock on the left edge: the same crossings of its side. The
    # recorded build knows no other edge.
    if ($Expect -eq 'clean') {
        try {
            Note ''
            Note "### $Name, hover on the left edge"
            Stop-Dock (Join-Path $BenchDir 'kaleo-dock-bench.exe') $run.Process
            Write-Settings 'm' @('cmd', 'notepad', 'taskmgr', 'winver', 'charmap' | ForEach-Object { Join-Path $env:SystemRoot "System32\$_.exe" }) 'left'
            $run = Start-Watched
            if ((Get-DockEdge) -ne 'left') { throw "the dock is on the '$(Get-DockEdge)' edge" }
            $script:frame = Get-DockWindowFrame
            $script:band = Get-DockWindowRect
            $script:captions = @([KaleoCi.Watch]::PaintCaptions([int]($screenW / 2), [int](40 * $scale), $frame.Right - $frame.Left, $frame.Bottom - $frame.Top, 'Kaleo Dock'))
            if (-not $script:captions.Count) { throw 'Windows did not paint a reference caption' }
            $last = Get-DockButton '^charmap'
            $battery = Get-DockButton '^Battery '
            $clock = Get-DockButton '^\d{1,2}:\d{2}, '
            $ys = @($last.Y, [int](($last.Y + $battery.Y) / 2), $battery.Y, $clock.Y)
            $most = 0.0
            for ($n = 0; $n -lt 20; $n++) {
                $score = Watch-SideCrossing "hover, left edge $(if ($n % 2) { 'fast' } else { 'slow' })" $ys[$n % $ys.Count] (($n % 2) -eq 1)
                $most = [Math]::Max($most, $score)
            }
            Note "- the dock at rest on the left edge matches a caption by at most $($most.ToString('0.00')); frames are judged from there"
        } catch { Stopped 'hover, left edge' $_ }

        # 9. The dock going from edge to edge while it runs. Windows moves
        # the windows on the desktop as the work area changes; the backdrop
        # must not follow (Still.cs), or its end is taken for the dock's.
        try {
            Note ''
            Note "### $Name, from edge to edge"
            $under = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI backdrop')
            $was = [KaleoCi.Still]::State($under)
            [void][KaleoCi.Still]::Push($under, 70)
            $held = [KaleoCi.Still]::State($under)
            if (-not $held[0] -or $held[1] -le $was[1] -or $held[2] -gt $was[2]) {
                throw "the backdrop does not keep its place (held $($held[0]), refused $($was[1]) then $($held[1]) moves, stood elsewhere $($was[2]) then $($held[2]) times), so its end could be taken for the dock's"
            }
            Move-Pointer 5 5
            Start-Sleep -Milliseconds 500
            foreach ($pair in @('left', 'right'), @('top', 'bottom')) {
                if ((Get-DockEdge) -ne $pair[0]) { Set-DockEdge $pair[0]; Start-Sleep -Milliseconds 500 }
                for ($n = 0; $n -lt 3; $n++) {
                    Watch-EdgeChange $pair[0] $pair[1]
                    Watch-EdgeChange $pair[1] $pair[0]
                }
            }
            $now = [KaleoCi.Still]::State($under)
            Note "- the backdrop meanwhile: refused $($now[1] - $held[1]) moves, stood elsewhere $($now[2] - $held[2]) times"
        } catch { Stopped 'edge change' $_ }

        # 10. Every panel as it opens, the notifications panel while
        # Windows takes its time (KD-416).
        try {
            Note ''
            Note "### $Name, the panels as they open, Windows' notifications 600 ms late"
            Stop-Dock (Join-Path $BenchDir 'kaleo-dock-bench.exe') $run.Process
            Write-Settings 'm' @('cmd', 'notepad' | ForEach-Object { Join-Path $env:SystemRoot "System32\$_.exe" }) 'bottom'
            $run = Start-Watched ',slow-notes=600'
            $script:scale = Get-DisplayScale
            # Each on its own: one that can't be judged leaves the others.
            foreach ($panel in @(
                    @{ Kind = 'Notifications'; Tile = '^Notifications(,|$)'; Times = 6 }
                    @{ Kind = 'Control'; Tile = '^Wi-Fi'; Times = 3 }
                    @{ Kind = 'Clock'; Tile = '^\d{1,2}:\d{2}, '; Times = 3 }
                    @{ Kind = 'Hidden'; Tile = '^Show hidden icons$'; Times = 3 })) {
                try {
                    $tile = Get-SteadyButton $panel.Tile
                    for ($n = 1; $n -le $panel.Times; $n++) {
                        # The list grows in its first opening. On the light
                        # backdrop its Clear card is all but that colour, and
                        # on a dark one it turns Dark: its edge can't be read
                        # (KD-429). A strong blue takes thick glass, and is
                        # another look than the light one before and after.
                        $over = $null
                        try {
                            if ($panel.Kind -eq 'Notifications' -and $n -eq 1) { $over = Add-Backdrop '#2060C0' }
                            Watch-Opening $panel.Kind $n $tile
                        } finally {
                            if ($over) {
                                $over | Stop-Process -Force -ErrorAction SilentlyContinue
                                [void]$over.WaitForExit(5000)
                                Start-Sleep -Milliseconds 500
                            }
                        }
                    }
                } catch { Stopped "$($panel.Kind) panel opening" $_ }
            }
        } catch { Stopped 'panels opening' $_ }

        # 11. Kaleo's Alt+Tab, ready only when Windows has the keys (KD-439).
        try {
            Note ''
            Note "### $Name, Kaleo's Alt+Tab laid out too late"
            Stop-Dock (Join-Path $BenchDir 'kaleo-dock-bench.exe') $run.Process
            Write-Settings 'm' @('cmd', 'notepad' | ForEach-Object { Join-Path $env:SystemRoot "System32\$_.exe" }) 'bottom'
            $file = Join-Path $script:DataDir 'settings.json'
            $settings = Get-Content $file -Raw | ConvertFrom-Json
            $settings | Add-Member -NotePropertyName shortcuts -NotePropertyValue ([pscustomobject]@{ altTab = $true }) -Force
            $settings | ConvertTo-Json -Depth 6 | Set-Content $file -Encoding utf8NoBOM
            $at = Get-LogLength
            $run = Start-Watched ',alt-tab-late=300'
            if ((Read-LogSince $at) -notmatch "shortcuts: Kaleo's Alt\+Tab is on") { throw "NOT JUDGED: Kaleo's Alt+Tab is not on" }
            $apps = @((Start-Process notepad.exe -PassThru), (Start-Process charmap.exe -PassThru))
            foreach ($p in $apps) { Wait-Until -TimeoutMs 10000 -What "$($p.ProcessName)'s window" -Condition { $p.Refresh(); $p.MainWindowHandle -ne [IntPtr]::Zero } | Out-Null }
            Start-Sleep -Milliseconds 1000
            for ($n = 1; $n -le 6; $n++) {
                $pair = if ($n % 2) { 0, 1 } else { 1, 0 }
                try { Watch-LateSwitcher $n $apps[$pair[0]].MainWindowHandle $apps[$pair[1]].MainWindowHandle } catch { Stopped "Alt+Tab too late, $n" $_ }
            }
        } catch { Stopped 'Alt+Tab too late' $_ }
    }
    }
} catch {
    Note "watcher stopped: $($_.Exception.Message) at line $($_.InvocationInfo.ScriptLineNumber)"
    $found.Add([pscustomobject]@{ Kind = 'watcher stopped'; Scenario = 'setup'; What = $_.Exception.Message })
} finally {
    $apps | Stop-Process -Force -ErrorAction SilentlyContinue
    $dockExe = Get-Process kaleo-dock-bench -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($dockExe) { Start-Process -FilePath $dockExe.Path -ArgumentList '--quit' -Wait }
    if ($backdrop) { $backdrop | Stop-Process -Force -ErrorAction SilentlyContinue }
    if ($paperWas) { [void][KaleoCi.Paper]::SystemParametersInfoW(0x14, 0, $paperWas, 3) }
    Set-AnimationEffects $animationWas
}

# The verdict, by the owner's four glitches.
$rates = @($script:rates | Sort-Object)
$median = if ($rates.Count) { $rates[[int]($rates.Count / 2)] } else { 0 }
Note ''
Note "### $Name, verdict"
Note ''
Note "Frames grabbed at a median $($median.ToString('0')) a second (lowest $(if ($rates.Count) { $rates[0].ToString('0') } else { 0 }))."
Note "Best caption match per scenario (0 to 1, flagged from 0.3): $(($script:captionPeak.GetEnumerator() | ForEach-Object { "$($_.Key) $($_.Value.ToString('0.00'))" }) -join '; ')."
Note ''
Note '| Glitch | Frames | Where |'
Note '|---|---|---|'
$groups = [ordered]@{
    '1. frame or resize cursor on hover' = { $_.Scenario -like 'hover*' }
    '2. caption on switching, minimising, a toast or a tone flip' = { $_.Kind -eq 'caption' -and $_.Scenario -notlike 'hover*' }
    '3. panel content, pop or late change' = { $_.Kind -like 'panel*' }
    "Kaleo's Alt+Tab over Windows' own (KD-439)" = { $_.Kind -eq 'switcher late' }
    '4. open tile with no glyph' = { $_.Kind -eq 'tile glyph' }
    'open tile not in the open look (ring, ink glyph)' = { $_.Kind -eq 'tile look' }
    '5. pale bar at the top corners (KD-007)' = { $_.Kind -eq 'corner' }
    'a menu whose rows stand elsewhere at first (KD-438)' = { $_.Kind -like 'menu*' }
    '6. the dock on the wrong edge while it moves' = { $_.Kind -eq 'edge change' }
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
if ($Expect -eq 'rows') {
    $empty = @($found | Where-Object { $_.Kind -eq 'panel empty' }).Count
    $unread = @($found | Where-Object { $_.Kind -eq 'watcher stopped' }).Count
    Write-Host "KD-640 on $Name`: $empty of 3 openings with an empty list, $unread NOT JUDGED: $(if ($empty) { 'RED' } elseif ($unread) { 'NOT JUDGED' } else { 'GREEN' })"
    exit $(if ($empty -or $unread) { 1 } else { 0 })
}
if ($Expect -eq 'corners') {
    $corners = '5. pale bar at the top corners (KD-007)'
    if ($seen[$corners] -eq 0 -or $seen['other']) {
        Write-Host "::error::the corner check did not see the pale bar on $Name$(if ($seen['other']) { ' (and it stopped early)' })"
        exit 1
    }
    exit 0
}
if ($Expect -eq 'clean' -and $found.Count) {
    Write-Host "::error::$Name shows $($found.Count) glitch frames"
    exit 1
}
if ($Expect -eq 'caught') {
    # GitHub's runner paints 787ee74's caption only before the first
    # crossing after a start (group 1); switching and minimising there have
    # never brought it back, as they did on the owner's PC. Every one of
    # those frames is still judged; none seen is said, not passed over.
    $two = '2. caption on switching, minimising, a toast or a tone flip'
    if ($seen[$two] -eq 0) { Write-Host "::warning::$Name`: the runner did not bring the caption back on switching or minimising" }
    $look = 'open tile not in the open look (ring, ink glyph)'
    $corners = '5. pale bar at the top corners (KD-007)'
    # 787ee74 knows no edge but the bottom.
    $edges = '6. the dock on the wrong edge while it moves'
    $menus = 'a menu whose rows stand elsewhere at first (KD-438)'
    $missed = @($groups.Keys | Where-Object { $_ -ne 'other' -and $_ -ne $menus -and $_ -ne $edges -and $_ -ne $two -and $_ -ne $look -and $_ -ne $corners -and $seen[$_] -eq 0 })
    if ($missed.Count -or $seen['other']) {
        Write-Host "::error::the watcher did not see on $Name`: $($missed -join '; ')$(if ($seen['other']) { ' (and it stopped early)' })"
        exit 1
    }
}
