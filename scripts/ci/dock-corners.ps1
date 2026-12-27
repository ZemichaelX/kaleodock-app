# "Corners" in Settings, Dock (KD-464) on a real Windows desktop at 125%:
# Slight, Rounded and Pill at S, M and L, on each edge, in each glass, all
# without a restart. Each time:
#   - the parts of the dock's window that take the pointer follow the round:
#     a click just outside a corner reaches what is behind the dock, one just
#     inside it the dock. Between the dock and the screen's edge the dock
#     keeps its corners: the pointer thrown there still finds it;
#   - what is seen just outside the round is the wallpaper with the dock's
#     shadow on it, no grey and nothing of the glass;
#   - the shadow was drawn again, and how long all of it took.
# Then Custom, by hand in Settings: its slider dragged fast from end to end,
# held at both ends and at two places between. The bar follows it, the file
# isn't written before the slider is let go, an arrow key moves it a pixel
# and a double-click takes it back to Rounded.
#
# Then the choice after a restart, and a settings file from before there was
# one, which gets Rounded.
#
# While the slider is dragged a player of our own (song_player.rs, no sound)
# has a song on and changes it, so the dock's Music tile draws as well.
#
# A sheet for each glass and edge has the bar's two ends in all nine looks,
# for the eye: they go to $OutDir and into the log as KALEO_SHOT lines.
# The test build shows glass on a runner, where the shipped one goes solid.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$BenchDir,
    [Parameter(Mandatory)] [string]$OutDir
)
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
Add-Type -AssemblyName System.Drawing
Add-Type -Namespace KaleoCi -Name CornerLook -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfoW(uint action, uint param, string value, uint flags);
[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, System.UIntPtr extra);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern System.IntPtr SendMessageTimeoutW(System.IntPtr hwnd, uint msg, System.UIntPtr wparam, string lparam, uint flags, uint timeout, out System.UIntPtr result);
'@

$Radii = @{
    slight = @{ s = 10; m = 12; l = 14 }
    rounded = @{ s = 18; m = 24; l = 30 }
    pill = @{ s = 24; m = 31; l = 38 }
}
$Depths = @{ s = 48; m = 62; l = 76 }
$Corners = 'slight', 'rounded', 'pill'
$Sizes = 's', 'm', 'l'
$AtOnceMs = 1000   # from the saved file to the new shape
$End = 200         # how much of each end a sheet shows, in pixels
$Around = 34       # and how much of what is round the dock

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$settingsFile = Join-Path $script:DataDir 'settings.json'
$script:failures = [Collections.Generic.List[string]]::new()
$script:notJudged = [Collections.Generic.List[string]]::new()
$script:judged = 0
$script:slowest = 0

function Assert([bool]$Condition, [string]$What) {
    $script:judged++
    if (-not $Condition) { Write-Host "  FAIL $What"; $script:failures.Add($What) }
}
function Write-NotJudged([string]$What) { Write-Host "  NOT JUDGED $What"; $script:notJudged.Add($What) }
function Get-Dock { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock') }

function Set-Settings([scriptblock]$Change) {
    $now = Get-Content $settingsFile -Raw | ConvertFrom-Json
    & $Change $now
    Set-Content -Path $settingsFile -Value ($now | ConvertTo-Json -Depth 12) -Encoding utf8NoBOM
}
function Set-DockLook([string]$Size, $Corner) {
    Set-Settings {
        param($s)
        $s.dock | Add-Member -NotePropertyName size -NotePropertyValue $Size -Force
        $s.dock | Add-Member -NotePropertyName corners -NotePropertyValue $Corner -Force
    }
}

# A light wallpaper without a grey in it, as large as the screen: what is
# seen beside a corner is held against the picture itself.
function Set-Wallpaper {
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
    foreach ($name in 'AppsUseLightTheme', 'SystemUsesLightTheme', 'EnableTransparency') { Set-ItemProperty -Path $key -Name $name -Value 1 -Type DWord }
    $result = [UIntPtr]::Zero
    [void][KaleoCi.CornerLook]::SendMessageTimeoutW([IntPtr]0xFFFF, 0x001A, [UIntPtr]::Zero, 'ImmersiveColorSet', 2, 5000, [ref]$result)
    $path = Join-Path ([IO.Path]::GetTempPath()) 'kaleo-corners.bmp'
    $script:wallpaper = New-Object Drawing.Bitmap 1920, 1200
    $g = [Drawing.Graphics]::FromImage($script:wallpaper)
    $whole = New-Object Drawing.Rectangle 0, 0, 1920, 1200
    $g.FillRectangle((New-Object Drawing.Drawing2D.LinearGradientBrush($whole, [Drawing.ColorTranslator]::FromHtml('#F6C667'), [Drawing.ColorTranslator]::FromHtml('#8CC9F2'), 30.0)), $whole)
    $g.Dispose()
    $script:wallpaper.Save($path, [Drawing.Imaging.ImageFormat]::Bmp)
    [void][KaleoCi.CornerLook]::SystemParametersInfoW(0x0014, 0, $path, 3) # SPI_SETDESKWALLPAPER
    Start-Sleep -Seconds 3
}

# The points to ask about, for a glass with corners of $Radius: at each
# corner away from the screen's edge one just outside the round and one just
# inside it, on its diagonal; and the two corners of the band at the edge.
function Get-CornerPoints([string]$Edge, $Glass, $Band, [int]$Radius) {
    $on = $Radius * (1 - [math]::Sqrt(0.5))
    $outside = [int][math]::Floor($on) - 3
    $inside = [int][math]::Ceiling($on) + 1
    $far = switch ($Edge) {
        'bottom' { @('left', 'top'), @('right', 'top') }
        'top' { @('left', 'bottom'), @('right', 'bottom') }
        'left' { @('right', 'top'), @('right', 'bottom') }
        'right' { @('left', 'top'), @('left', 'bottom') }
    }
    foreach ($corner in $far) {
        $at = {
            param($rect, [int]$by)
            [pscustomobject]@{
                X = if ($corner[0] -eq 'left') { $rect.Left + $by } else { $rect.Right - 1 - $by }
                Y = if ($corner[1] -eq 'top') { $rect.Top + $by } else { $rect.Bottom - 1 - $by }
            }
        }
        $name = "$($corner[1]) $($corner[0])"
        if ($outside -ge 0) { [pscustomobject]@{ Name = "outside $name"; At = (& $at $Glass $outside); Docks = $false } }
        [pscustomobject]@{ Name = "inside $name"; At = (& $at $Glass $inside); Docks = $true }
    }
    $edgePoints = switch ($Edge) {
        'bottom' { @(($Band.Left + 1), ($Band.Bottom - 2)), @(($Band.Right - 2), ($Band.Bottom - 2)) }
        'top' { @(($Band.Left + 1), ($Band.Top + 1)), @(($Band.Right - 2), ($Band.Top + 1)) }
        'left' { @(($Band.Left + 1), ($Band.Top + 1)), @(($Band.Left + 1), ($Band.Bottom - 2)) }
        'right' { @(($Band.Right - 2), ($Band.Top + 1)), @(($Band.Right - 2), ($Band.Bottom - 2)) }
    }
    foreach ($point in $edgePoints) {
        [pscustomobject]@{ Name = 'the band at the screen edge'; At = [pscustomobject]@{ X = $point[0]; Y = $point[1] }; Docks = $true }
    }
}

function Get-Radius([string]$Corner, [string]$Size, $Glass, [string]$Edge) {
    $deep = if ($Edge -in 'bottom', 'top') { $Glass.Bottom - $Glass.Top } else { $Glass.Right - $Glass.Left }
    # Custom is a share of the bar's depth, in thousandths ('custom:290').
    $dip = if ($Corner -match '^custom:(\d+)$') { [int]$Matches[1] * $Depths[$Size] / 1000 } else { $Radii[$Corner][$Size] }
    # As kaleo_core::appbar::to_px rounds: up.
    $radius = [int][math]::Ceiling($dip * (Get-DisplayScale))
    return [math]::Min($radius, [int][math]::Floor($deep / 2))
}

# The points that don't answer as they should, now.
function Get-Wrong([string]$Edge, [string]$Size, [string]$Corner) {
    $glass = Get-DockGlassRect
    $band = Get-DockWindowRect
    if ($null -eq $glass -or $null -eq $band) { return @('the dock') }
    $dock = Get-Dock
    $radius = Get-Radius $Corner $Size $glass $Edge
    @(Get-CornerPoints $Edge $glass $band $radius | Where-Object { ((Get-WindowAtPoint $_.At.X $_.At.Y) -eq $dock) -ne $_.Docks } |
        ForEach-Object { "$($_.Name) ($($_.At.X), $($_.At.Y))" })
}

# Nothing but the wallpaper, darkened by the shadow at the most, just
# outside the round.
function Assert-Clean([string]$Edge, [string]$Size, [string]$Corner, [string]$What) {
    $glass = Get-DockGlassRect
    $radius = Get-Radius $Corner $Size $glass $Edge
    foreach ($point in Get-CornerPoints $Edge $glass (Get-DockWindowRect) $radius | Where-Object { -not $_.Docks }) {
        $seen = Get-ScreenPixel $point.At.X $point.At.Y
        $plain = $script:wallpaper.GetPixel($point.At.X, $point.At.Y)
        $same = $true
        foreach ($channel in 'R', 'G', 'B') {
            if ($seen.$channel -gt $plain.$channel + 8 -or $seen.$channel -lt $plain.$channel * 0.7 - 8) { $same = $false }
        }
        Assert $same "${What}: $($point.Name) shows $(Format-Colour $seen), the wallpaper there is $(Format-Colour $plain)"
    }
}

function Get-Crop([string]$Edge, [bool]$First) {
    $glass = Get-DockGlassRect
    $screen = Get-MonitorRect (Get-Dock)
    $left, $top, $width, $height = if ($Edge -in 'bottom', 'top') {
        $(if ($First) { $glass.Left - $Around } else { $glass.Right + $Around - $End }), ($glass.Top - $Around), $End, ($glass.Bottom - $glass.Top + 2 * $Around)
    } else {
        ($glass.Left - $Around), $(if ($First) { $glass.Top - $Around } else { $glass.Bottom + $Around - $End }), ($glass.Right - $glass.Left + 2 * $Around), $End
    }
    $left = [math]::Max($left, $screen.Left); $top = [math]::Max($top, $screen.Top)
    $width = [math]::Min($width, $screen.Right - $left); $height = [math]::Min($height, $screen.Bottom - $top)
    return Get-ScreenBitmap $left $top $width $height
}

# One look: set while the dock runs, judged, and photographed.
function Test-Look([string]$Glass, [string]$Edge, [string]$Size, [string]$Corner, $Sheet, [int]$Row, [int]$Column) {
    $what = "$Glass, $Edge, $($Size.ToUpperInvariant()), $Corner"
    $from = Get-LogLength
    $before = (Get-Content $settingsFile -Raw | ConvertFrom-Json).dock
    $clock = [Diagnostics.Stopwatch]::StartNew()
    Set-DockLook $Size $Corner
    $took = $null
    while ($clock.ElapsedMilliseconds -lt 4000) {
        if ((Get-Wrong $Edge $Size $Corner).Count -eq 0) { $took = $clock.ElapsedMilliseconds; break }
        Start-Sleep -Milliseconds 40
    }
    if ($null -eq $took) { Assert $false "${what}: the pointer's parts don't follow the round: $((Get-Wrong $Edge $Size $Corner) -join ', ')" }
    else {
        $script:slowest = [math]::Max($script:slowest, $took)
        Assert ($took -le $AtOnceMs) "${what}: in place after $took ms, over $AtOnceMs ms"
    }
    # The shadow and the page have the same change to draw.
    Start-Sleep -Milliseconds 350
    if ($before.size -ne $Size -or $before.corners -ne $Corner) {
        Assert ((Read-LogSince $from) -match 'shadow drawn') "${what}: the shadow wasn't drawn again"
    }
    Assert-Clean $Edge $Size $Corner $what
    foreach ($first in $true, $false) {
        $crop = Get-Crop $Edge $first
        $side = if ($first) { 0 } else { 1 }
        $x, $y = if ($Edge -in 'bottom', 'top') { ($Column * 2 * ($End + 8) + $side * ($End + 8)), ($Row * 180 + 20) } else { (($Column * 3 + $Row) * 180), ($side * ($End + 8) + 20) }
        $Sheet.DrawImage($crop, $x, $y, $crop.Width, $crop.Height)
        if ($first) { $Sheet.DrawString("$Corner $($Size.ToUpperInvariant())", $script:font, [Drawing.Brushes]::Black, $x, ($y - 18)) }
        $crop.Dispose()
    }
}

# An element of the Settings window, once it is there and at rest.
function Wait-InSettings([string]$Name, $Type) {
    $both = New-Object Windows.Automation.AndCondition(
        (New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::NameProperty, $Name)),
        (New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::ControlTypeProperty, $Type)))
    $before = $null
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt 8000) {
        $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock settings')
        $found = if ($hwnd -ne [IntPtr]::Zero) { [Windows.Automation.AutomationElement]::FromHandle($hwnd).FindFirst([Windows.Automation.TreeScope]::Descendants, $both) }
        $rect = if ($found) { $found.Current.BoundingRectangle }
        if ($null -ne $rect -and -not $rect.IsEmpty -and $rect -eq $before) { return $found }
        $before = $rect
        Start-Sleep -Milliseconds 150
    }
    throw "Settings has no '$Name' to use"
}
function Send-Click($Element) {
    $r = $Element.Current.BoundingRectangle
    Move-Pointer ([int]($r.X + $r.Width / 2)) ([int]($r.Y + $r.Height / 2))
    [KaleoCi.Native]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
    [KaleoCi.Native]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
}

# Waits for the bar to have the corners the slider says; the slider's value.
function Assert-Follows($Slider, [string]$What) {
    $sw = [Diagnostics.Stopwatch]::StartNew()
    do {
        $share = [int]$Slider.GetCurrentPattern([Windows.Automation.RangeValuePattern]::Pattern).Current.Value
        $wrong = Get-Wrong 'bottom' 'm' "custom:$share"
        if ($wrong.Count -eq 0) { break }
        Start-Sleep -Milliseconds 40
    } while ($sw.ElapsedMilliseconds -lt $AtOnceMs)
    Assert ($wrong.Count -eq 0) "${What}: the bar doesn't follow the slider at ${share}: $($wrong -join ', ')"
    return $share
}
function Start-Music {
    $script:musicLog = Join-Path $OutDir 'song-player.txt'
    $start = [Diagnostics.ProcessStartInfo]::new((Join-Path (Resolve-Path $BenchDir) 'song-player.exe'))
    $start.ArgumentList.Add($script:musicLog)
    $start.RedirectStandardInput = $true
    $start.UseShellExecute = $false
    $script:music = [Diagnostics.Process]::Start($start)
    Wait-Until -TimeoutMs 10000 -What 'the player' -Condition { (Test-Path $script:musicLog) -and (Read-FileFrom $script:musicLog 0) -match '(?m) ready\s*$' } | Out-Null
    foreach ($line in 'open', 'at 0 200000', 'song 1') { $script:music.StandardInput.WriteLine($line) }
    $script:music.StandardInput.Flush()
    Start-Sleep -Milliseconds 800
    return $script:music
}
function Get-SavedCorners { (Get-Content $settingsFile -Raw | ConvertFrom-Json).dock.corners }

function Test-Custom {
    Set-Settings { param($s) $s.glass.style = 'clear' }
    Set-DockEdge 'bottom'
    Set-DockLook 'm' 'rounded'
    Start-Sleep -Seconds 1
    $at = Get-DockEmptyPoint
    [void](Open-ContextMenu $at.X $at.Y)
    Invoke-MenuItem 'Settings'
    $page = @([Windows.Automation.ControlType]::Button, [Windows.Automation.ControlType]::RadioButton, [Windows.Automation.ControlType]::Slider)
    Send-Click (Wait-InSettings 'Dock' $page[0])
    Send-Click (Wait-InSettings 'Custom' $page[1])
    $slider = Wait-InSettings 'How round the corners are' $page[2]
    $share = Assert-Follows $slider 'Custom, just chosen'
    Assert ($share -eq 387) "Custom begins at Rounded, where the bar was ($share)"

    $r = $slider.Current.BoundingRectangle
    $css = $r.Height / 24
    $y = [int]($r.Y + $r.Height / 2)
    $placeOf = { param([int]$Of) [int]($r.X + 9 * $css + ($r.Width - 18 * $css) * ($Of - 64) / 436) }
    # A song every 600 ms, from before the drag to after it.
    $music = Start-Music
    foreach ($song in 1..12) { $music.StandardInput.WriteLine("in $(($song - 1) * 600) song $song") }
    $music.StandardInput.Flush()
    $playing = [Diagnostics.Stopwatch]::StartNew()
    $from = Get-LogLength
    $written = (Get-Item $settingsFile).LastWriteTimeUtc
    Move-Pointer (& $placeOf 387) $y
    [KaleoCi.Native]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
    # Three times there and back, each way in about a third of a second.
    foreach ($way in 1..6) {
        foreach ($step in 0..40) {
            $part = if ($way % 2) { $step / 40 } else { 1 - $step / 40 }
            Send-PointerTo (& $placeOf (64 + 436 * $part)) $y
            Start-Sleep -Milliseconds 8
        }
    }
    $done = @((Read-FileFrom $script:musicLog 0) -split "`n" | Where-Object { $_ -match ' song \d+' }).Count
    Write-Host "  dragged there and back for $($playing.ElapsedMilliseconds) ms, $done song(s) in that time"
    if ($done -lt 2) { Write-NotJudged 'the drag while music plays: the player changed no song' }
    $seen = @()
    foreach ($stop in 64, 130, 290, 500) {
        Send-PointerTo (& $placeOf $stop) $y
        Start-Sleep -Milliseconds 300
        $share = Assert-Follows $slider "held at $stop"
        $seen += $share
        Assert ([math]::Abs($share - $stop) -le 8) "the slider held at $stop says $share"
        Save-Look "corners-custom-$stop" "custom:$share"
    }
    Assert ((Get-Item $settingsFile).LastWriteTimeUtc -eq $written) 'the file was written while the slider was still held'
    Assert ($seen[0] -eq 64 -and $seen[3] -eq 500) "the slider's ends are 64 and 500 ($($seen -join ', '))"
    Send-PointerTo (& $placeOf 290) $y
    Start-Sleep -Milliseconds 200
    [KaleoCi.Native]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 700
    $share = Assert-Follows $slider 'let go'
    Assert ((Get-SavedCorners).custom -eq $share) "let go at ${share}: the file has $(Get-SavedCorners | ConvertTo-Json -Compress)"
    $drawn = [regex]::Matches((Read-LogSince $from), 'shadow drawn').Count
    Assert ($drawn -ge 1) 'the shadow was drawn again at the end of the drag'
    Assert-Clean 'bottom' 'm' "custom:$share" 'let go'

    foreach ($flags in 0, 2) { [KaleoCi.CornerLook]::keybd_event(0x25, 0, ($flags -bor 1), [UIntPtr]::Zero) } # Left
    Start-Sleep -Milliseconds 700
    $next = Assert-Follows $slider 'the left arrow'
    Assert ($next -lt $share -and $next -ge $share - 24) "the left arrow takes it a pixel down ($share to $next)"
    Move-Pointer (& $placeOf 200) $y
    foreach ($press in 1..2) {
        [KaleoCi.Native]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
        [KaleoCi.Native]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
        Start-Sleep -Milliseconds 60
    }
    Start-Sleep -Milliseconds 700
    $share = Assert-Follows $slider 'a double-click'
    Assert ($share -eq 387 -and (Get-SavedCorners).custom -eq 387) "a double-click takes it back to Rounded ($share)"
}

# The bar's two ends, side by side.
function Save-Look([string]$Name, [string]$Corner) {
    $picture = New-Object Drawing.Bitmap (2 * ($End + 8)), 180
    $sheet = [Drawing.Graphics]::FromImage($picture)
    $sheet.Clear([Drawing.ColorTranslator]::FromHtml('#F2EFE8'))
    foreach ($first in $true, $false) {
        $crop = Get-Crop 'bottom' $first
        $sheet.DrawImage($crop, $(if ($first) { 0 } else { $End + 8 }), 20, $crop.Width, $crop.Height)
        $crop.Dispose()
    }
    $sheet.DrawString($Corner, $script:font, [Drawing.Brushes]::Black, 0, 2)
    $sheet.Dispose()
    $picture.Save((Join-Path $OutDir "$Name.png"), [Drawing.Imaging.ImageFormat]::Png)
    $picture.Dispose()
}

function Write-Shots {
    Get-ChildItem $OutDir -Filter '*.png' | Sort-Object Name | ForEach-Object {
        $data = [Convert]::ToBase64String([IO.File]::ReadAllBytes($_.FullName))
        $size = 12000
        $count = [Math]::Ceiling($data.Length / $size)
        for ($i = 0; $i -lt $count; $i++) {
            Write-Host "KALEO_SHOT $($_.BaseName) $($i + 1)/$count $($data.Substring($i * $size, [Math]::Min($size, $data.Length - $i * $size)))"
        }
    }
}

$original = Get-DisplayResolution
$script:font = New-Object Drawing.Font 'Segoe UI', 9
$bench = Join-Path (Resolve-Path $BenchDir) 'kaleo-dock-bench.exe'
$words = 'renderer-limit,glass-anyway'
$script:music = $null
try {
    # The installed dock starts once, so the settings file is there; then the
    # bench build runs on it with Music in the dock, for the tiles' corners.
    $installed = Install-Dock $Installer
    $run = Start-Dock $installed
    Stop-Dock $installed $run.Process
    Set-Settings {
        param($s)
        $s | Add-Member -Force -NotePropertyName widgets -NotePropertyValue ([pscustomobject]@{
                items = @([pscustomobject]@{ id = 1; kind = 'nowPlaying'; size = 'M'; x = 24; y = 24 })
                dock = @(1)
            })
    }
    [void](Set-DisplayResolution 1920 1200)
    Set-DisplayScale 125
    Set-Wallpaper
    $run = Start-Dock $bench $words
    Move-Pointer 960 600
    Start-Sleep -Seconds 3
    Assert ([math]::Abs((Get-DisplayScale) - 1.25) -lt 0.01) "the screen is at 125% ($(Get-DisplayScale))"
    foreach ($glass in 'clear', 'prism', 'frost', 'solid') {
        Set-Settings { param($s) $s.glass.style = $glass }
        Start-Sleep -Milliseconds 1200
        foreach ($edge in 'bottom', 'top', 'left', 'right') {
            Write-Host "== $glass, $edge"
            Set-DockEdge $edge
            Start-Sleep -Milliseconds 800
            $wide, $high = if ($edge -in 'bottom', 'top') { (6 * ($End + 8)), 560 } else { 1620, (2 * ($End + 8) + 24) }
            $picture = New-Object Drawing.Bitmap $wide, $high
            $sheet = [Drawing.Graphics]::FromImage($picture)
            $sheet.Clear([Drawing.ColorTranslator]::FromHtml('#F2EFE8'))
            try {
                foreach ($row in 0..2) { foreach ($column in 0..2) { Test-Look $glass $edge $Sizes[$row] $Corners[$column] $sheet $row $column } }
            } finally {
                $sheet.Dispose()
                $picture.Save((Join-Path $OutDir "corners-$glass-$edge.png"), [Drawing.Imaging.ImageFormat]::Png)
                $picture.Dispose()
            }
        }
    }
    Write-Host "  slowest from the saved file to the new shape: $script:slowest ms (limit $AtOnceMs)"

    Write-Host '== Custom, by hand in Settings'
    Test-Custom

    Write-Host '== after a restart'
    Set-DockLook 'm' ([pscustomobject]@{ custom = 130 })
    Start-Sleep -Seconds 1
    Stop-Dock $bench $run.Process
    $run = Start-Dock $bench $words
    Start-Sleep -Seconds 3
    $wrong = Get-Wrong 'bottom' 'm' 'custom:130'
    Assert ($wrong.Count -eq 0) "Custom after a restart: $($wrong -join ', ')"
    Set-DockLook 'm' 'slight'
    Start-Sleep -Seconds 1
    Stop-Dock $bench $run.Process
    $run = Start-Dock $bench $words
    Start-Sleep -Seconds 3
    $wrong = Get-Wrong 'bottom' 'm' 'slight'
    Assert ($wrong.Count -eq 0) "Slight after a restart: $($wrong -join ', ')"

    Write-Host '== a settings file from before there was a choice'
    Stop-Dock $bench $run.Process
    Set-Settings { param($s) $s.version = 19; $s.dock.PSObject.Properties.Remove('corners') }
    $run = Start-Dock $bench $words
    Start-Sleep -Seconds 3
    $wrong = Get-Wrong 'bottom' 'm' 'rounded'
    Assert ($wrong.Count -eq 0) "an older file gets Rounded: $($wrong -join ', ')"
    Stop-Dock $bench $run.Process
} catch {
    Assert $false $_.Exception.Message
    Write-Host $_.ScriptStackTrace
    (Read-LogSince 0) -split "`n" | Where-Object { $_ -match 'dock|shadow' } | Select-Object -Last 30 | ForEach-Object { Write-Host "  log | $($_.Trim())" }
} finally {
    [KaleoCi.Native]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero) # never left held
    if ($script:music -and -not $script:music.HasExited) { $script:music.Kill() }
    Stop-LeftDocks
    Set-DisplayScale 100
    [void](Set-DisplayResolution $original.Width $original.Height)
    Write-Shots
}
foreach ($line in $script:failures) { Write-Host "FAILED: $line" }
$sheets = @(Get-ChildItem $OutDir -Filter 'corners-*.png').Count
if ($sheets -lt 20) { Write-NotJudged "$(20 - $sheets) of 20 sheets weren't taken" }
if ($script:failures.Count -or $script:notJudged.Count) {
    throw "$($script:failures.Count) of $script:judged check(s) failed; $($script:notJudged.Count) NOT JUDGED: $($script:notJudged -join '; ')"
}
Write-Host "The bar's corners: $script:judged checks passed, 20 sheets to look at; 0 NOT JUDGED"
