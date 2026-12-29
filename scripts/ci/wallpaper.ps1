# A Scene's wallpaper on a real Windows desktop, with the made-up pictures
# (crates/core/src/wallpapers/test): the real keys switch the Scenes, each
# shows its own picture, and the user's own is back at Alt+0 and after every
# way out: quit, End task, a crash, a start that hangs, both processes
# killed and the next start, and uninstall; also with a slideshow, and with
# one while a second screen is away (made up, in the journal). Windows itself
# says what is up (IDesktopWallpaper). The taskbar never waits for
# it. Exits non-zero on any failure.
#
# The installer comes first, as users get it: with the owner's wallpapers
# from the release a Scene shows its real one. The rest runs the measurement
# build in its place, which reads the list beside the pictures: first with an
# empty one, where a Scene changes and says nothing, then the made-up ones.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$BenchDir,
    [Parameter(Mandatory)] [string]$OutDir
)
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
. "$PSScriptRoot\FullWindow.ps1"
. "$PSScriptRoot\Toast.ps1"
. "$PSScriptRoot\Memory.ps1"
Add-Type -AssemblyName System.Drawing
Add-Type -Path (Join-Path $PSScriptRoot 'Walls.cs')
Add-Type -Namespace KaleoCi -Name WallKeys -MemberDefinition @'
[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, System.UIntPtr extra);
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(System.IntPtr hwnd);
[DllImport("user32.dll")] public static extern System.IntPtr GetForegroundWindow();
'@
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

$SettingsFile = Join-Path $script:DataDir 'settings.json'
$WatchdogLog = Join-Path $script:DataDir 'logs\watchdog.log'
$Pictures = Join-Path $PSScriptRoot '..\..\crates\core\src\wallpapers\test' | Resolve-Path
$Fit = 3
# For the cases that judge the dock's text: this runner's screen is 4:3 and
# the pictures are 16:9, so Fit leaves a black bar right behind the dock,
# and pale text is right there over a light picture too.
$Fill = 4
# Scenes that leave Do Not Disturb alone: its answers can take minutes here.
$Numbers = @{ chill = 4; code = 6; game = 2 }

# The user's own pictures, away from Kaleo's folders.
$Mine = Join-Path $env:RUNNER_TEMP 'my-pictures'
New-Item -ItemType Directory -Force -Path (Join-Path $Mine 'slides') | Out-Null
$Own = Join-Path $Mine 'own.jpg'
$Other = Join-Path $Mine 'other.jpg'
$Gone = Join-Path $Mine 'gone.jpg'
$Slides = Join-Path $Mine 'slides'
function New-Picture([string]$Path, [string]$Colour) {
    $bitmap = [Drawing.Bitmap]::new(640, 360)
    $drawing = [Drawing.Graphics]::FromImage($bitmap)
    $drawing.Clear([Drawing.ColorTranslator]::FromHtml($Colour))
    $drawing.Dispose()
    $bitmap.Save($Path, [Drawing.Imaging.ImageFormat]::Jpeg)
    $bitmap.Dispose()
}
New-Picture $Own '#3A5A40'
New-Picture $Other '#5A3A52'
New-Picture (Join-Path $Slides 'one.jpg') '#274060'
New-Picture (Join-Path $Slides 'two.jpg') '#604027'

$results = [System.Collections.Generic.List[object]]::new()
# A case that could not be judged here is no pass: it says NOT JUDGED in
# place of PASS, and the last line counts those and names them.
function Skip-Case([string]$Why) {
    Write-Host "  NOT JUDGED: $Why"
    $script:unjudged = $Why
}
$script:InkWrong = [System.Collections.Generic.List[string]]::new()
function Record([string]$Name, [scriptblock]$Body) {
    Write-Host "::group::$Name"
    $script:unjudged = $null
    $script:InkWrong.Clear()
    $clock = [Diagnostics.Stopwatch]::StartNew()
    try {
        try { & $Body } catch { $script:InkWrong.Add("$_") }
        if ($script:InkWrong.Count) { throw "$($script:InkWrong.Count) wrong: $($script:InkWrong -join '; ')" }
        $result = if ($script:unjudged) { 'NOT JUDGED' } else { 'pass' }
        $results.Add([pscustomobject]@{ Test = $Name; Result = $result; Detail = "$script:unjudged" })
        Write-Host "$($result.ToUpperInvariant()) $Name ($([int]$clock.Elapsed.TotalSeconds) s)"
    } catch {
        $results.Add([pscustomobject]@{ Test = $Name; Result = 'FAIL'; Detail = "$_" })
        Write-Host "::error::FAIL $Name : $_"
        foreach ($log in $script:LogFile, $WatchdogLog) {
            if (Test-Path $log) { Get-Content $log -Tail 25 | ForEach-Object { Write-Host "  $(Split-Path $log -Leaf): $_" } }
        }
    } finally {
        Remove-Item Env:\KALEO_CI_WALLPAPER_STALL -ErrorAction SilentlyContinue
        Get-Process kaleo-dock -ErrorAction SilentlyContinue | Stop-Process -Force
        Start-Sleep -Milliseconds 500
        if (Test-Path $script:Watchdog) { Start-Process -FilePath $script:Watchdog -ArgumentList '--restore' -Wait -NoNewWindow }
        Write-Host '::endgroup::'
    }
}
function Assert([bool]$Condition, [string]$Message) { if (-not $Condition) { throw $Message } }

function Read-Settings { try { Get-Content $SettingsFile -Raw | ConvertFrom-Json } catch { $null } }
function Set-SceneOn($Scene) {
    $settings = Read-Settings
    $settings.scenes.on = $Scene
    Set-Content -Path $SettingsFile -Value ($settings | ConvertTo-Json -Depth 12) -Encoding utf8NoBOM
}

function Send-SceneKey([int]$Number) {
    $key = [byte](0x30 + $Number)
    [KaleoCi.WallKeys]::keybd_event(0x12, 0, 0, [UIntPtr]::Zero)
    [KaleoCi.WallKeys]::keybd_event($key, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 30
    [KaleoCi.WallKeys]::keybd_event($key, 0, 2, [UIntPtr]::Zero)
    [KaleoCi.WallKeys]::keybd_event(0x12, 0, 2, [UIntPtr]::Zero)
}

# What Windows shows, in a word: a Scene's, or its path.
function Get-Up {
    $slides = [KaleoCi.Walls]::Slides()
    if ($slides) { return "slides $slides" }
    $file = [KaleoCi.Walls]::File()
    # A colour alone, or a picture whose file is gone.
    if (-not $file) { return '(no picture)' }
    if ((Split-Path $file -Leaf) -match '^(\w+)-01-test-1-\d+x\d+\.jpg$') { return $Matches[1] }
    return $file
}
function Wait-Up([string]$Wanted, [int]$TimeoutMs = 15000) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $seen = [System.Collections.Generic.List[string]]::new()
    while ($clock.ElapsedMilliseconds -lt $TimeoutMs) {
        $up = Get-Up
        if (-not $seen.Contains($up)) { $seen.Add($up) }
        if ($up -eq $Wanted) {
            Write-Host "  up after $($clock.ElapsedMilliseconds) ms: $Wanted (seen: $($seen -join ', '))"
            return $seen
        }
        Start-Sleep -Milliseconds 20
    }
    throw "Windows should show $Wanted within $TimeoutMs ms; seen: $($seen -join ', ')"
}
# Whether Windows really runs the slideshow: its next picture comes up when
# Windows is asked for it. Windows names a slideshow some ms before its first
# picture is up. Until then that one would look like a turn, and Windows may
# refuse the next one (0x8000FFFF, in 12 of 160 tries with no Kaleo there,
# for 32 ms at most). So the first is waited for, a refusal is said and asked
# again, and only another picture of the slideshow's counts.
function Test-SlidesRun {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while (-not ($first = [KaleoCi.Walls]::File()) -or (Split-Path $first) -ne $Slides) {
        if ($clock.ElapsedMilliseconds -ge 10000) {
            Write-Host "  the slideshow is on and shows none of its pictures after $($clock.ElapsedMilliseconds) ms: $first"
            return $false
        }
        Start-Sleep -Milliseconds 20
    }
    Write-Host "  the slideshow's first picture was up after $($clock.ElapsedMilliseconds) ms"
    $clock.Restart()
    $refused = 0
    while ($true) {
        try { [KaleoCi.Walls]::NextSlide(); break }
        catch {
            $refused++
            if ($refused -eq 1) { Write-Host "  Windows refuses the next picture: $_" }
            if ($clock.ElapsedMilliseconds -ge 5000) {
                Write-Host "  Windows still refused after $($clock.ElapsedMilliseconds) ms, asked $refused times"
                return $false
            }
            Start-Sleep -Milliseconds 20
        }
    }
    if ($refused) { Write-Host "  Windows took it after $($clock.ElapsedMilliseconds) ms, refused $refused times" }
    $clock.Restart()
    while ($clock.ElapsedMilliseconds -lt 10000) {
        $file = [KaleoCi.Walls]::File()
        if ($file -and $file -ne $first -and (Split-Path $file) -eq $Slides) {
            Write-Host "  the slideshow turned from $first to $file after $($clock.ElapsedMilliseconds) ms"
            return $true
        }
        Start-Sleep -Milliseconds 50
    }
    Write-Host "  the slideshow did not turn: $first, then $file"
    return $false
}
# Says what Windows names, and what is on the screen beside the widgets,
# each time one of them changes.
function Watch-Named([string]$When, [int]$Ms) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $last = ''
    while ($clock.ElapsedMilliseconds -lt $Ms) {
        $kind = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Wallpapers' -ErrorAction SilentlyContinue).BackgroundType
        $now = "$(Get-Up), last given '$([KaleoCi.Walls]::LastGiven())', $(Format-Colour (Get-ScreenPixel 300 450)) on screen, BackgroundType '$kind'"
        if ($now -ne $last) { Write-Host "  ${When}, $($clock.ElapsedMilliseconds) ms: $now"; $last = $now }
        Start-Sleep -Milliseconds 50
    }
}
function Get-Owed { (Get-TaskbarStatus $script:Watchdog).wallpaperOwed }
function Assert-Mine([string]$Mine = $Own, [int]$TimeoutMs = 20000) {
    Wait-Up $Mine $TimeoutMs | Out-Null
    if ($Mine -eq $Own) { Assert ([KaleoCi.Walls]::Position() -eq $Fit) "the position should be the user's own, Fit" }
    try { Wait-Until -TimeoutMs 10000 -What 'the journal gone' -Condition { -not (Get-Owed) } | Out-Null }
    catch {
        # A screen that isn't connected keeps its entry (KD-121): it says which.
        Get-ChildItem $script:DataDir -Filter 'wallpaper-*.json' -Recurse | ForEach-Object { Write-Host "  $($_.Name): $(Get-Content $_.FullName -Raw)" }
        throw
    }
}

# The dock with its keys held.
function Start-SceneDock([string]$Bench = '') {
    $at = Get-LogLength
    $run = Start-Dock $script:Dock $Bench
    Wait-Until -TimeoutMs 15000 -What 'the keys' -Condition { (Read-LogSince $at) -match 'scenes: Alt\+1' } | Out-Null
    return $run
}
# The user's own is up, and then a Scene's.
function Start-InScene([string]$Scene = 'chill', [switch]$Slideshow) {
    Set-SceneOn $null
    if ($Slideshow) {
        [KaleoCi.Walls]::SetSlides($Slides)
        Wait-Up "slides $Slides" | Out-Null
        if ($null -eq $script:SlidesRun) { $script:SlidesRun = Test-SlidesRun }
    }
    else { [KaleoCi.Walls]::Set($Own, $Fit); Wait-Up $Own | Out-Null }
    $run = Start-SceneDock
    Send-SceneKey $Numbers[$Scene]
    Wait-Up $Scene | Out-Null
    Assert (Get-Owed) 'the journal should hold what was there'
    return $run
}
function Read-WatchdogSince([long]$At) { if (Test-Path $WatchdogLog) { Read-FileFrom $WatchdogLog $At } else { '' } }
function Get-WatchdogLength { if (Test-Path $WatchdogLog) { (Get-Item $WatchdogLog).Length } else { 0 } }
function Get-TaskbarSeen { $s = Get-TaskbarStatus $script:Watchdog; $s.primaryTaskbarVisible -and $s.taskbarOnScreen }

# The first start makes the settings.
$null = Install-Dock $Installer
$script:Dock = Find-InstalledDock
$script:Watchdog = Join-Path (Split-Path $script:Dock) 'kaleo-watchdog.exe'
$first = Start-Dock $script:Dock
Wait-Until -What 'settings.json' -Condition { $null -ne (Read-Settings) } | Out-Null
Stop-Dock $script:Dock $first.Process
# Before the first toast is looked at, with no dock running.
Start-UiAutomation

# The first Scene by its key has one toast on purpose, how to go back. It is
# told apart by the line before it; a question would be a second one.
function Assert-OnlyWayBack([string[]]$Lines) {
    $hints = @($Lines -match 'scenes: the first by its key.*says how to go back').Count
    $posted = @($Lines -match 'notifications: posted')
    Assert ($hints -le 1 -and $posted.Count -eq $hints) "it should say nothing but how to go back ($hints of those): $posted"
}
$library = Join-Path (Split-Path $script:Dock) 'wallpapers'
$real = @(Get-ChildItem $library -Filter 'chill-01-*.jpg' -ErrorAction SilentlyContinue)
Write-Host "The installer's own wallpapers for Chill: $(if ($real) { $real.Name -join ', ' } else { 'none' })"
if ($real) {
    Record 'As installed: a Scene shows the real wallpaper of the installer, Alt+0 brings the user''s own back' {
        [KaleoCi.Walls]::Set($Own, $Fit)
        Wait-Up $Own | Out-Null
        $run = Start-SceneDock
        $at = Get-LogLength
        Send-SceneKey $Numbers.chill
        Wait-Until -TimeoutMs 15000 -What "Chill's real wallpaper" -Condition { [KaleoCi.Walls]::File() -in $real.FullName } | Out-Null
        Write-Host "  up: $([KaleoCi.Walls]::File())"
        Start-Sleep -Seconds 2
        Assert ([KaleoCi.Walls]::File() -in $real.FullName) "Chill's should stay up, there is $(Get-Up)"
        Assert (Get-Owed) 'the journal should hold what was there'
        Send-SceneKey 0
        Assert-Mine
        Assert-OnlyWayBack @((Read-LogSince $at) -split "`n")
        Stop-Dock $script:Dock $run.Process
    }
}

# From here on the measurement build, which reads its list beside the
# pictures: first this repository's own, which has none (a build without the
# pack), then the made-up ones.
Copy-Item (Join-Path $BenchDir 'kaleo-dock-bench.exe') $script:Dock -Force
New-Item -ItemType Directory -Force -Path $library | Out-Null
Copy-Item (Join-Path $PSScriptRoot '..\..\crates\core\src\wallpapers\library.json') $library -Force
Record 'With no wallpapers in the build, a Scene changes nothing and says nothing of one' {
    Assert (@((Get-Content (Join-Path $library 'library.json') -Raw | ConvertFrom-Json).wallpapers).Count -eq 0) "the repository's own list should have none"
    Set-SceneOn $null
    [KaleoCi.Walls]::Set($Own, $Fit)
    Wait-Up $Own | Out-Null
    $run = Start-SceneDock
    $at = Get-LogLength
    Send-SceneKey $Numbers.chill
    Wait-Until -TimeoutMs 10000 -What 'the Scene on' -Condition { (Read-Settings).scenes.on -eq 'chill' } | Out-Null
    Start-Sleep -Seconds 2
    Assert ((Get-Up) -eq $Own) "the user's own should stay up, there is $(Get-Up)"
    Assert (-not (Get-Owed)) 'there should be no journal'
    $lines = @((Read-LogSince $at) -split "`n")
    Assert (-not ($lines -match 'wallpapers:')) "nothing should be said of wallpapers: $($lines -match 'wallpapers:')"
    Assert-OnlyWayBack $lines
    Stop-Dock $script:Dock $run.Process
}

# From here on with the made-up pictures and their list.
Copy-Item (Join-Path $Pictures '*.jpg'), (Join-Path $Pictures 'library.json') $library -Force

Record 'A Scene shows its own, a Scene to a Scene never the user''s, Alt+0 brings it back' {
    $run = Start-InScene 'chill'
    Send-SceneKey $Numbers.code
    $seen = Wait-Up 'code'
    Assert (-not $seen.Contains($Own)) "the user's own should not be seen between two Scenes: $($seen -join ', ')"
    Send-SceneKey 0
    Assert-Mine
    Stop-Dock $script:Dock $run.Process
}

# Windows broadcasts nothing for a wallpaper Kaleo sets, so on the owner's PC
# the dock and the widgets kept the ink of the Scene before: Light over a pale
# one, Dark over a dark one.
Record 'The tone follows the wallpaper to a bright Scene, a dark one and back to the user''s own' {
    $at = Get-LogLength
    $run = Start-InScene 'chill'
    foreach ($step in @(
            @{ Tone = 'Light' }
            @{ Key = $Numbers.code; Up = 'code'; Tone = 'Dark' }
            @{ Key = $Numbers.chill; Up = 'chill'; Tone = 'Light' }
            @{ Key = 0; Up = $Own; Tone = 'Dark' }
        )) {
        if ($step.Up) {
            $at = Get-LogLength
            Send-SceneKey $step.Key
            Wait-Up $step.Up | Out-Null
        }
        Wait-Until -TimeoutMs 5000 -What "the tone $($step.Tone)" -Condition { (Read-LogSince $at) -match "tone: picked tone=$($step.Tone)" } | Out-Null
    }
    Assert-Mine
    Stop-Dock $script:Dock $run.Process
}

# KD-422: the dock's text takes its ink with the picture. On the owner's PC
# a 5120 x 2880 picture was up after 0.4 to 0.6 s and the dock's text took
# its colour 1.7 to 2.3 s after the click: the file was read in full twice,
# and only once Windows had named it. Here a dark and a light picture of
# that size, made at run time, by Settings, by Alt+number and set in
# Windows itself. Judged by what the screen shows: the moment the picture
# is up (a patch of it), and the dock's text, darker or lighter than the
# glass it is on. The ink must be the new picture's within 0.3 s of the
# picture being up, and never change before it.
$BigWide = 5120
$BigHigh = 2880
# The patch the screen is read at: picture pixels 0 to 900 across and 1500
# to 1950 down, which a filled 4:3, 16:10, 16:9 or 21:9 screen shows at its
# left edge, 60% down: clear of desktop icons, the Island, a centred
# Settings window and the dock.
$PatchAt = @{ X = 12; Y = [int]([KaleoCi.Native]::GetSystemMetrics(1) * 0.6) }
$BigPatch = @{ light = '#E4D9C6'; dark = '#1F2738' }
function New-BigPicture([string]$Path, [string]$Tone) {
    $bitmap = [Drawing.Bitmap]::new($BigWide, $BigHigh)
    $drawing = [Drawing.Graphics]::FromImage($bitmap)
    $from, $to = if ($Tone -eq 'light') { '#EDE6DA', '#D3E1EC' } else { '#141820', '#2C2238' }
    $whole = [Drawing.Rectangle]::new(0, 0, $BigWide, $BigHigh)
    $brush = [Drawing.Drawing2D.LinearGradientBrush]::new($whole, [Drawing.ColorTranslator]::FromHtml($from), [Drawing.ColorTranslator]::FromHtml($to), 30.0)
    $drawing.FillRectangle($brush, $whole)
    $brush.Dispose()
    # Detail above the dock's strip, as a photo has, so the file is read
    # as slowly as one: shapes in the top two thirds only, clear of the
    # patch.
    $random = [Random]::new(11)
    $colours = if ($Tone -eq 'light') { '#F2B134', '#E5604B', '#5FA8D3', '#F7F5F0', '#8BC34A' } else { '#F2B134', '#7E57C2', '#5FA8D3', '#0B0D11', '#C9D6DF' }
    for ($i = 0; $i -lt 400; $i++) {
        $x = $random.Next(1000, $BigWide)
        # Clear of the bottom quarter, where the dock is.
        $y = $random.Next(-200, 1100)
        $size = $random.Next(40, 700)
        $fill = [Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(140, [Drawing.ColorTranslator]::FromHtml($colours[$i % $colours.Count])))
        $drawing.FillEllipse($fill, $x, $y, $size, [int]($size * (0.5 + $random.NextDouble())))
        $fill.Dispose()
    }
    $patch = [Drawing.SolidBrush]::new([Drawing.ColorTranslator]::FromHtml($BigPatch[$Tone]))
    $drawing.FillRectangle($patch, 0, 1500, 900, 450)
    $patch.Dispose()
    $drawing.Dispose()
    $bitmap.Save($Path, [Drawing.Imaging.ImageFormat]::Jpeg)
    $bitmap.Dispose()
    Write-Host "  made $(Split-Path $Path -Leaf): $BigWide x $BigHigh, $([int]((Get-Item $Path).Length / 1KB)) KB"
}
$BigLight = Join-Path $Mine 'big-light.jpg'
$BigDark = Join-Path $Mine 'big-dark.jpg'
New-BigPicture $BigLight 'light'
New-BigPicture $BigDark 'dark'

# The dock's ink, read off the screen: in the tray's end of the dock (its
# glyphs and the clock are drawn in the ink), the 2nd, 50th and 98th
# percentile of brightness. Text darker than the glass behind it is dark
# ink; lighter, light. In C#, as PowerShell takes too long for a film.
Add-Type -ReferencedAssemblies System.Drawing.Common, System.Drawing.Primitives -TypeDefinition @'
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
namespace KaleoCi {
    public static class InkRead {
        public static int[] Spread(Bitmap picture) {
            var all = new Rectangle(0, 0, picture.Width, picture.Height);
            BitmapData data = picture.LockBits(all, ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
            try {
                var bytes = new byte[data.Stride * picture.Height];
                Marshal.Copy(data.Scan0, bytes, 0, bytes.Length);
                var count = new int[256];
                int total = 0;
                for (int y = 0; y < picture.Height; y++) for (int x = 0; x < picture.Width; x++) {
                    int i = y * data.Stride + x * 4;
                    count[(bytes[i] * 114 + bytes[i + 1] * 587 + bytes[i + 2] * 299) / 1000]++;
                    total++;
                }
                return new[] { At(count, total, 0.02), At(count, total, 0.5), At(count, total, 0.98) };
            } finally { picture.UnlockBits(data); }
        }
        static int At(int[] count, int total, double part) {
            int want = (int)(total * part), sum = 0;
            for (int i = 0; i < 256; i++) { sum += count[i]; if (sum > want) return i; }
            return 255;
        }
    }
}
'@

# 'dark' or 'light' ink, or $null where the screen doesn't say (no dock,
# or no text that stands out by 40 levels).
function Get-DockInk {
    $d = Get-DockWindowRect
    if ($null -eq $d) { return $null }
    $width = $d.Right - $d.Left; $height = $d.Bottom - $d.Top
    if ($width -lt 200 -or $height -lt 20) { return $null }
    # The right quarter, inside the rounded end: the tray and the clock.
    $left = $d.Right - 16 - [int]($width / 4)
    $shot = Get-ScreenBitmap $left ($d.Top + 6) ([int]($width / 4)) ($height - 12)
    try { $low, $mid, $high = [KaleoCi.InkRead]::Spread($shot) } finally { $shot.Dispose() }
    $below = $mid - $low; $above = $high - $mid
    if ([math]::Max($below, $above) -lt 40) { return $null }
    if ($below -gt $above) { 'dark' } else { 'light' }
}
function Get-SettledInk {
    $all = @(for ($i = 0; $i -lt 7; $i++) { Get-DockInk; Start-Sleep -Milliseconds 50 }) | Where-Object { $_ } | Group-Object | Sort-Object Count -Descending
    if ($all.Count -eq 0) { return $null }
    $all[0].Name
}

# The runner keeps a terminal of its own open, over the patch and behind the
# dock: every window is put away before the dock starts. A picture that isn't
# seen all the same names what is over the patch.
function Hide-Windows {
    (New-Object -ComObject Shell.Application).MinimizeAll()
    Start-Sleep -Milliseconds 1500
}
# What is really behind the dock, off the screen: the middle brightness of
# what shows round it, at its two sides, under it and right above it. A case
# about the dock's text over a light or a dark picture judges nothing where
# the screen isn't that there: a black bar beside a picture that doesn't fill
# the screen, say. Above is only written down: the Settings window may be
# there. Whether it is so, said in the log both ways.
function Test-BehindDock([string]$Tone, [string]$What) {
    $d = Get-DockWindowRect
    if ($null -eq $d) { Skip-Case "$What`: there is no dock, so nothing behind it"; return $false }
    $wide = [KaleoCi.Native]::GetSystemMetrics(0)
    $high = [KaleoCi.Native]::GetSystemMetrics(1)
    $tall = [math]::Min($d.Bottom, $high) - $d.Top
    $round = @(
        @{ At = 'left of'; X = 0; Y = $d.Top; W = $d.Left - 8; H = $tall }
        @{ At = 'right of'; X = $d.Right + 8; Y = $d.Top; W = $wide - $d.Right - 8; H = $tall }
        @{ At = 'under'; X = $d.Left; Y = $d.Bottom + 1; W = $d.Right - $d.Left; H = $high - $d.Bottom - 3 }
        @{ At = 'above'; X = $d.Left; Y = $d.Top - 14; W = $d.Right - $d.Left; H = 6 }
    )
    $seen = @()
    $counts = 0
    $other = $false
    foreach ($part in $round) {
        if ($part.W -lt 4 -or $part.H -lt 3) { continue }
        $shot = Get-ScreenBitmap $part.X $part.Y $part.W $part.H
        try { $middle = [KaleoCi.InkRead]::Spread($shot)[1] } finally { $shot.Dispose() }
        $seen += "$($part.At) it $middle"
        if ($part.At -eq 'above') { continue }
        $counts++
        if (($Tone -eq 'light' -and $middle -lt 160) -or ($Tone -eq 'dark' -and $middle -gt 95)) { $other = $true }
    }
    Write-Host "  $What`: the screen round the dock, brightness of 255: $($seen -join ', ')"
    if ($counts -and -not $other) { return $true }
    Skip-Case "$What`: the screen round the dock isn't the $Tone picture ($($seen -join ', ')), so the dock's text says nothing about it"
    return $false
}
# Whose window a click on the patch would reach, for the message.
function Get-OverPatch {
    $class = [Text.StringBuilder]::new(128)
    [void][KaleoCi.Layers]::GetClassNameW((Get-WindowAtPoint $PatchAt.X $PatchAt.Y), $class, 128)
    return "$class"
}

# What is wrong with a film of the picture's patch and the dock's ink, if
# anything, and how the two came. Each look reads the ink first and the patch
# after it: a look with the new ink whose patch is still the old one has the
# ink before the picture, however long a look takes. The other way round, a
# picture that came up between the two reads made the ink look early (27 Dec).
# How late the ink is counts from the last look before the picture was seen to
# the first one from which the new ink stays: the longest it can have been.
function Get-InkFaults([object[]]$Film, [string]$New, [string]$What) {
    $at = 0
    while ($at -lt $Film.Count -and -not $Film[$at].Up) { $at++ }
    $early = @(for ($i = 0; $i -lt $at; $i++) { if ($Film[$i].Ink -eq $New -and $Film[$i].Old) { $Film[$i] } })
    $from = [math]::Max(0, $at - 1)
    $stays = $from
    for ($i = $from; $i -lt $Film.Count; $i++) { if ($Film[$i].Ink -ne $New) { $stays = $i + 1 } }
    $inked = if ($stays -lt $Film.Count) { $Film[$stays].Ms } else { $Film[-1].PatchMs }
    $late = $inked - $Film[$from].Ms
    $faults = @()
    if ($early.Count) { $faults += "$What`: the ink should not change before the picture is up (new ink at $($early[0].Ms) ms with the old picture still there at $($early[0].PatchMs) ms, in $($early.Count) looks; picture at $($Film[$at].PatchMs) ms)" }
    if ($late -gt 300) { $faults += "$What`: the dock's text should take the new picture's ink within 300 ms of it, took up to $late ms" }
    [pscustomobject]@{ Late = $late; Between = @($Film | Select-Object -First $at | Where-Object { -not $_.Old }).Count; Faults = $faults }
}

# Films the picture's patch and the dock's ink from $Act on, for 6 s, and
# judges: the picture comes up; the ink stays the old one until it is up;
# and it is the new one, to stay, within 0.3 s of that. Both times go to
# $script:Films. What is wrong goes to $script:InkWrong and the case goes on:
# Record names all of it at the case's end.
$script:Films = [System.Collections.Generic.List[object]]::new()
function Assert-InkWithPicture([string]$Tone, [scriptblock]$Act, [string]$What) {
    $wanted = [Drawing.ColorTranslator]::FromHtml($BigPatch[$Tone])
    $before = Get-SettledInk
    $old = Get-ScreenPixel $PatchAt.X $PatchAt.Y
    $at = Get-LogLength
    $clock = [Diagnostics.Stopwatch]::StartNew()
    & $Act
    $film = [System.Collections.Generic.List[object]]::new()
    while ($clock.ElapsedMilliseconds -lt 6000) {
        $ink = Get-DockInk
        $ms = $clock.ElapsedMilliseconds
        $patch = Get-ScreenPixel $PatchAt.X $PatchAt.Y
        $film.Add([pscustomobject]@{ Ms = $ms; Ink = $ink; PatchMs = $clock.ElapsedMilliseconds
                Up = (Get-ColourDistance $patch $wanted) -le 24; Old = (Get-ColourDistance $patch $old) -le 24 })
    }
    $after = Get-SettledInk
    @((Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'wallpapers: Windows was asked|wallpapers: a change, step by step|tone: a new wallpaper|tone: the windows were told|picture was read|tone: picked' }) |
        ForEach-Object { Write-Host "  log | $($_.Trim())" }
    $up = $film | Where-Object { $_.Up } | Select-Object -First 1
    if ($null -eq $up) {
        $script:InkWrong.Add("$What`: the picture should be up within 6 s (the patch at $($PatchAt.X),$($PatchAt.Y) never was $($BigPatch[$Tone]), the window there is a '$(Get-OverPatch)')")
        return
    }
    $inks = ($film | ForEach-Object { "$($_.Ms):$(if ($_.Ink) { $_.Ink[0] } else { '-' })$(if ($_.Up) { '+' })" }) -join ' '
    Write-Host "  $What`: picture up after $($up.PatchMs) ms; ink $before before, $after after; film (ms:ink, + with the new picture) $inks"
    if (-not (Test-BehindDock $Tone $What)) { return }
    $should = if ($Tone -eq 'light') { 'dark' } else { 'light' }
    if ($after -ne $should) {
        $script:InkWrong.Add("$What`: the dock's text over a $Tone picture should be $should, is $after")
        return
    }
    if ($null -eq $before -or $before -eq $after) {
        Skip-Case "$What`: the ink was $before before, so a change of ink can't be seen"
        return
    }
    $judged = Get-InkFaults $film $after $What
    Write-Host "  $What`: the new ink to stay at most $($judged.Late) ms after the picture ($($film.Count) looks, $($judged.Between) with neither picture)"
    $script:Films.Add([pscustomobject]@{ What = $What; Picture = $up.PatchMs; Ink = $judged.Late })
    foreach ($fault in $judged.Faults) {
        Write-Host "  WRONG $fault"
        $script:InkWrong.Add($fault)
    }
}

# A small window over the patch, in the colour that is there: it goes 1.2 s
# after $It.Go, so on the screen the picture is that late and the ink early.
function Start-PatchCover([hashtable]$It) {
    Start-ThreadJob -ArgumentList $It -ScriptBlock {
        param($It)
        Add-Type -AssemblyName System.Windows.Forms
        $form = [Windows.Forms.Form]::new()
        $form.FormBorderStyle = 'None'
        $form.StartPosition = 'Manual'
        $form.ShowInTaskbar = $false
        $form.TopMost = $true
        $form.BackColor = $It.Colour
        $form.Bounds = [Drawing.Rectangle]::new($It.X - 8, $It.Y - 8, 17, 17)
        try {
            $form.Show()
            $clock = [Diagnostics.Stopwatch]::new()
            while (-not $It.Stop -and $clock.ElapsedMilliseconds -lt 1200) {
                [Windows.Forms.Application]::DoEvents()
                if ($It.Go -and -not $clock.IsRunning) { $clock.Start() }
                Start-Sleep -Milliseconds 10
            }
        } finally { $form.Close(); $form.Dispose() }
    }
}

# The test library's Chill (light) and Code (dark), and the Desktop's two,
# as the big pictures in every shape, with the list saying so: the dock
# checks each file it sets.
function Use-BigInLibrary([string]$Light = $BigLight) {
    $list = Get-Content (Join-Path $library 'library.json') -Raw | ConvertFrom-Json -Depth 30
    $hash = @{}
    foreach ($from in $Light, $BigDark) {
        $hash[$from] = @{ Bytes = (Get-Item $from).Length; Sha = (Get-FileHash $from -Algorithm SHA256).Hash.ToLowerInvariant() }
    }
    foreach ($one in @(@{ Id = 'chill/test-1'; From = $Light }, @{ Id = 'chill/test-2'; From = $Light },
            @{ Id = 'code/test-1'; From = $BigDark }, @{ Id = 'code/test-2'; From = $BigDark },
            @{ Id = 'desktop/test-1'; From = $Light }, @{ Id = 'desktop/test-2'; From = $BigDark })) {
        $entry = $list.wallpapers | Where-Object { $_.id -eq $one.Id }
        Assert ($null -ne $entry) "the test library should have $($one.Id)"
        foreach ($shape in $entry.variants.PSObject.Properties) {
            $file = $shape.Value.jpg
            if ($null -eq $file) { continue }
            Copy-Item $one.From (Join-Path $library $file.file) -Force
            $file.bytes = $hash[$one.From].Bytes
            $file.sha256 = $hash[$one.From].Sha
        }
    }
    Set-Content -Path (Join-Path $library 'library.json') -Value ($list | ConvertTo-Json -Depth 30) -Encoding utf8NoBOM
}
function Use-TestLibrary { Copy-Item (Join-Path $Pictures '*.jpg'), (Join-Path $Pictures 'library.json') $library -Force }

function Select-FromDockMenu([string]$Name) {
    $at = Get-DockEmptyPoint
    [void](Open-ContextMenu $at.X $at.Y)
    Invoke-MenuItem $Name
}
function Invoke-InSettings([string]$Name) {
    $wanted = New-Object Windows.Automation.AndCondition(
        (New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::NameProperty, $Name)),
        (New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button)))
    Wait-Until -TimeoutMs 15000 -What "'$Name' in Settings" -Condition {
        $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock settings')
        if ($hwnd -eq [IntPtr]::Zero) { return $false }
        $script:found = [Windows.Automation.AutomationElement]::FromHandle($hwnd).FindFirst([Windows.Automation.TreeScope]::Descendants, $wanted)
        $null -ne $script:found
    } | Out-Null
    # A wallpaper's button is one that is on or off (aria-pressed): UI
    # Automation has that as Toggle, and then no Invoke.
    $press = $null
    if ($script:found.TryGetCurrentPattern([Windows.Automation.TogglePattern]::Pattern, [ref]$press)) { $press.Toggle() }
    else { $script:found.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke() }
}

Record 'KD-422 by Settings: a 5120 x 2880 picture for the desktop, the ink with it within 0.3 s' {
    try {
        Hide-Windows
        Use-BigInLibrary
        Set-SceneOn $null
        [KaleoCi.Walls]::Set($Own, $Fit)
        Wait-Up $Own | Out-Null
        $run = Start-SceneDock
        Start-Sleep -Seconds 2
        Select-FromDockMenu 'Settings'
        Invoke-InSettings 'Wallpapers'
        # Dark first, unjudged, so each judged pick changes the ink.
        Invoke-InSettings 'Desktop test 2'
        Start-Sleep -Seconds 4
        Assert-InkWithPicture 'light' { Invoke-InSettings 'Desktop test 1' } 'Desktop test 1, light, by Settings'
        Assert-InkWithPicture 'dark' { Invoke-InSettings 'Desktop test 2' } 'Desktop test 2, dark, by Settings'
        Stop-Dock $script:Dock $run.Process
    } finally {
        Use-TestLibrary
        $s = Read-Settings
        if ($s -and $s.wallpapers.picks.PSObject.Properties['desktop']) {
            $s.wallpapers.picks.PSObject.Properties.Remove('desktop')
            Set-Content -Path $SettingsFile -Value ($s | ConvertTo-Json -Depth 12) -Encoding utf8NoBOM
        }
    }
}

# KD-449: "Light on a bright wallpaper, dark on a dark one", says Settings'
# own Glass page of Auto. Settings took its tone from whatever window lay
# behind it as it opened, and kept it through a change of Scene.
#
# The window behind is white where the wallpaper is dark and black where it
# is bright, so a tone taken from it is the wrong one. What counts is what
# is on the screen: the middle one of the window's own pixels. Its Light over
# black is brighter than its Dark over white by far (over 150 against under
# 100 of 255). Glass without Windows' blur, which the runner draws black.
$AppsKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
$BrightFrom = 125
function Get-SettingsWindow { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock settings') }
function Get-SettingsBrightness {
    $r = Get-WindowRect (Get-SettingsWindow)
    $bitmap = Get-ScreenBitmap $r.Left $r.Top ($r.Right - $r.Left) ($r.Bottom - $r.Top)
    try {
        $all = foreach ($x in 1..24) {
            foreach ($y in 1..16) {
                $c = $bitmap.GetPixel([int]($bitmap.Width * $x / 25), [int]($bitmap.Height * $y / 17))
                [int](($c.R + $c.G + $c.B) / 3)
            }
        }
    } finally { $bitmap.Dispose() }
    return @($all | Sort-Object)[[int](@($all).Count / 2)]
}
# Into $OutDir, and at half its size into the log (KALEO_SHOT), for those who
# read the run without its files.
function Save-Settings([string]$Name) {
    $r = Get-WindowRect (Get-SettingsWindow)
    $bitmap = Get-ScreenBitmap ($r.Left - 40) ($r.Top - 40) ($r.Right - $r.Left + 80) ($r.Bottom - $r.Top + 80)
    try {
        $bitmap.Save((Join-Path $OutDir "$Name.png"), [Drawing.Imaging.ImageFormat]::Png)
        $half = [Drawing.Bitmap]::new([int]($bitmap.Width / 2), [int]($bitmap.Height / 2))
        $drawing = [Drawing.Graphics]::FromImage($half)
        $stream = [IO.MemoryStream]::new()
        try {
            $drawing.InterpolationMode = [Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
            $drawing.DrawImage($bitmap, 0, 0, $half.Width, $half.Height)
            $half.Save($stream, [Drawing.Imaging.ImageFormat]::Png)
            $data = [Convert]::ToBase64String($stream.ToArray())
        } finally { $stream.Dispose(); $drawing.Dispose(); $half.Dispose() }
    } finally { $bitmap.Dispose() }
    $count = [Math]::Ceiling($data.Length / 12000)
    for ($i = 0; $i -lt $count; $i++) {
        Write-Host "KALEO_SHOT $Name $($i + 1)/$count $($data.Substring($i * 12000, [Math]::Min(12000, $data.Length - $i * 12000)))"
    }
}
# What is wrong, if anything: the others of the case are looked at as well.
function Test-SettingsTone([string]$Tone, [string]$When, [string]$Shot) {
    $bright = 0
    try {
        Wait-Until -TimeoutMs 4000 -What "Settings in $Tone" -Condition {
            $script:settingsBright = Get-SettingsBrightness
            ($script:settingsBright -ge $BrightFrom) -eq ($Tone -eq 'Light')
        } | Out-Null
        $right = $true
    } catch { $right = $false }
    # It has to stay so.
    Start-Sleep -Milliseconds 700
    $bright = Get-SettingsBrightness
    $right = $right -and (($bright -ge $BrightFrom) -eq ($Tone -eq 'Light'))
    Write-Host "  $(if ($right) { 'ok  ' } else { 'WRONG' }) $When`: $(if ($bright -ge $BrightFrom) { 'Light' } else { 'Dark' }) (brightness $bright), should be $Tone"
    Save-Settings $Shot
    if (-not $right) { "$When it is not $Tone (brightness $bright)" }
}
# The window's parts as it turns: the sidebar, the page, the strip along its
# top edge, and its shadow just under it. The middle brightness of each.
function Get-SettingsParts {
    $r = Get-WindowRect (Get-SettingsWindow)
    $wide = $r.Right - $r.Left; $high = $r.Bottom - $r.Top
    $bitmap = Get-ScreenBitmap $r.Left $r.Top $wide ($high + 12)
    try {
        $one = @{}
        foreach ($part in @(
                @('sidebar', 0.02, 0.2, 0.15, 0.95), @('page', 0.28, 0.97, 0.15, 0.95),
                @('top', 0.04, 0.8, 0.008, 0.012), @('shadow', 0.3, 0.7, -1, -1))) {
            $name, $x1, $x2, $y1, $y2 = $part
            $all = foreach ($x in 0..7) {
                foreach ($y in 0..5) {
                    $down = if ($y1 -lt 0) { $high + 3 + $y } else { [int]($high * ($y1 + ($y2 - $y1) * $y / 5)) }
                    $c = $bitmap.GetPixel([int]($wide * ($x1 + ($x2 - $x1) * $x / 7)), $down)
                    [int](($c.R + $c.G + $c.B) / 3)
                }
            }
            $one[$name] = @($all | Sort-Object)[24]
        }
    } finally { $bitmap.Dispose() }
    return $one
}
# Films the open window from the key for a Scene on. All of it turns in one
# picture: none has one part Light and another Dark. Its shadow, a window of
# its own, is there within 0.15 s; over black it can't be seen.
function Watch-SettingsTurn([string]$Scene, [bool]$OverWhite) {
    $before = Get-SettingsParts
    $clock = [Diagnostics.Stopwatch]::StartNew()
    Send-SceneKey $Numbers[$Scene]
    $film = @(while ($clock.ElapsedMilliseconds -lt 2500) {
            $one = Get-SettingsParts
            $one.Ms = $clock.ElapsedMilliseconds
            $one
        })
    $half = @($film | Where-Object { @(@($_.sidebar, $_.page, $_.top) | ForEach-Object { $_ -ge $BrightFrom } | Select-Object -Unique).Count -gt 1 })
    $was = $before.page -ge $BrightFrom
    $turned = @($film | Where-Object { ($_.page -ge $BrightFrom) -ne $was })[0]
    $last = $film[-1]
    $changes = [math]::Abs($last.shadow - $before.shadow) -ge 4
    $shaded = @($film | Where-Object { [math]::Abs($_.shadow - $last.shadow) -le 1 })[0]
    Write-Host "  to $Scene`: $($film.Count) pictures, the page turned $(if ($turned) { "after $($turned.Ms) ms" } else { 'not at all' }), $($half.Count) with half of it turned, shadow $($before.shadow) to $($last.shadow)$(if ($changes) { " after $($shaded.Ms) ms" })"
    foreach ($one in $half | Select-Object -First 3) { Write-Host "    at $($one.Ms) ms: sidebar $($one.sidebar), page $($one.page), top $($one.top)" }
    if ($half.Count) { "changed to $Scene it was half turned in $($half.Count) pictures" }
    if ($turned -and $OverWhite -and $changes -and [math]::Abs($shaded.Ms - $turned.Ms) -gt 150) { "changed to $Scene its shadow turned $($shaded.Ms - $turned.Ms) ms after the page" }
}

# Settings, open over a window of the colour $Behind, with the Scene $Scene
# on and the choice $Choice in "Light or dark": $Do says what is wrong.
function Invoke-WithSettings([string]$Apps, [string]$Choice, [string]$Scene, [string]$Behind, [scriptblock]$Do) {
    $was = (Get-ItemProperty -Path $AppsKey -Name AppsUseLightTheme -ErrorAction SilentlyContinue).AppsUseLightTheme
    $blurWas = $env:KALEO_BLUR
    $backdrop = $null
    $settings = Read-Settings
    $style = if ($settings.glass.style) { $settings.glass.style } else { 'clear' }
    $settings | Add-Member -NotePropertyName glass -NotePropertyValue ([pscustomobject]@{ style = $style; tone = $Choice }) -Force
    Set-Content -Path $SettingsFile -Value ($settings | ConvertTo-Json -Depth 12) -Encoding utf8NoBOM
    try {
        Set-ItemProperty -Path $AppsKey -Name AppsUseLightTheme -Value ([int]($Apps -eq 'light')) -Type DWord
        $env:KALEO_BLUR = 'off'
        $at = Get-LogLength
        $run = Start-InScene $Scene
        Wait-Until -TimeoutMs 10000 -What 'menus and tooltips ready' -Condition { (Read-LogSince $at) -match 'tooltips ready' } | Out-Null
        $desk = if ($Choice -eq 'auto') { if ($Scene -eq 'chill') { 'Light' } else { 'Dark' } } else { $Choice }
        Wait-Until -TimeoutMs 5000 -What "the tone $desk" -Condition {
            @((Read-LogSince $at) -split "`n" -match '(?<!popup )tone: picked tone=')[-1] -match "tone=$desk\b"
        } | Out-Null
        $backdrop = Start-Backdrop $Behind
        $window = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI backdrop')
        [KaleoCi.Native]::mouse_event(0x0001, 0, 0, 0, [UIntPtr]::Zero)
        [void][KaleoCi.WallKeys]::SetForegroundWindow($window)
        Wait-Until -TimeoutMs 3000 -What 'set up: the window behind in front of the others' -Condition { [KaleoCi.WallKeys]::GetForegroundWindow() -eq $window } | Out-Null
        Start-Sleep -Milliseconds 300
        $seen = Format-Colour (Get-ScreenPixel 960 500)
        Assert ($seen -eq $Behind) "set up: behind Settings it should be $Behind, it is $seen"
        $dock = Get-DockEmptyPoint
        [void](Open-ContextMenu $dock.X $dock.Y)
        Invoke-MenuItem 'Settings'
        Wait-Until -TimeoutMs 10000 -What 'the Settings window' -Condition {
            $hwnd = Get-SettingsWindow
            $hwnd -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($hwnd)
        } | Out-Null
        Move-Pointer 0 0
        $wrong = @(& $Do | Where-Object { $_ })
        Stop-Dock $script:Dock $run.Process
        Assert ($wrong.Count -eq 0) "$($wrong.Count) wrong: $($wrong -join '; ')"
    } finally {
        if ($backdrop) {
            $backdrop | Stop-Process -Force -ErrorAction SilentlyContinue
            [void]$backdrop.WaitForExit(5000)
        }
        $env:KALEO_BLUR = $blurWas
        if ($null -eq $was) { Remove-ItemProperty -Path $AppsKey -Name AppsUseLightTheme -ErrorAction SilentlyContinue }
        else { Set-ItemProperty -Path $AppsKey -Name AppsUseLightTheme -Value $was -Type DWord }
        # The cases after this one start from Auto, as those before it did.
        $settings = Read-Settings
        $settings.glass.tone = 'auto'
        Set-Content -Path $SettingsFile -Value ($settings | ConvertTo-Json -Depth 12) -Encoding utf8NoBOM
    }
}

foreach ($apps in 'dark', 'light') {
    foreach ($first in @{ Scene = 'code'; Tone = 'Dark'; Behind = '#FFFFFF' }, @{ Scene = 'chill'; Tone = 'Light'; Behind = '#000000' }) {
        Record "Settings on Auto is $($first.Tone) over a $(if ($first.Tone -eq 'Dark') { 'dark' } else { 'bright' }) wallpaper and follows the Scene while open, Windows' apps $apps" {
            Invoke-WithSettings $apps 'auto' $first.Scene $first.Behind {
                $shot = "settings-apps-$apps-over-$($first.Scene)"
                Test-SettingsTone $first.Tone "opened in $($first.Scene)" "$shot-1-opened"
                # There and back, so that a tone that stays is wrong once,
                # whichever it is; then the user's own, a dark one.
                $other = if ($first.Scene -eq 'code') { 'chill' } else { 'code' }
                $step = 1
                foreach ($scene in $other, $first.Scene) {
                    $step++
                    Watch-SettingsTurn $scene ($first.Behind -eq '#FFFFFF')
                    Wait-Up $scene | Out-Null
                    Test-SettingsTone $(if ($scene -eq 'chill') { 'Light' } else { 'Dark' }) "open, changed to $scene" "$shot-$step-$scene"
                }
                Send-SceneKey 0
                [void](Assert-Mine)
                Test-SettingsTone 'Dark' 'open, back to the Desktop' "$shot-4-desktop"
            }
        }
    }
}

# A tone picked by hand is the user's: neither the wallpaper nor the window
# behind changes it.
foreach ($asked in @{ Tone = 'Dark'; Behind = '#FFFFFF' }, @{ Tone = 'Light'; Behind = '#000000' }) {
    Record "Settings on $($asked.Tone) stays $($asked.Tone) through a change of Scene while open" {
        Invoke-WithSettings 'light' $asked.Tone.ToLower() 'code' $asked.Behind {
            Test-SettingsTone $asked.Tone 'opened in code' "settings-asked-$($asked.Tone)-1"
            foreach ($scene in 'chill', 'code') {
                Send-SceneKey $Numbers[$scene]
                Wait-Up $scene | Out-Null
                Test-SettingsTone $asked.Tone "open, changed to $scene" "settings-asked-$($asked.Tone)-$scene"
            }
        }
    }
}

# To be looked at, before and after: four pages on Auto over a dark and a
# bright wallpaper, with a white window behind. Glass without Windows' blur.
foreach ($scene in 'code', 'chill') {
    Record "Four pages of Settings on Auto over a $(if ($scene -eq 'code') { 'dark' } else { 'bright' }) wallpaper, a white window behind" {
        Invoke-WithSettings 'light' 'auto' $scene '#FFFFFF' {
            foreach ($page in 'Glass', 'General', 'Scenes', 'License') {
                [void](Invoke-InSettings $page)
                Start-Sleep -Milliseconds 800
                Test-SettingsTone $(if ($scene -eq 'chill') { 'Light' } else { 'Dark' }) "$page in $scene" "settings-page-$($page.ToLower())-over-$scene"
            }
        }
    }
}

Record 'KD-422 by Alt+number: a Scene''s 5120 x 2880 picture, the ink with it within 0.3 s' {
    try {
        Hide-Windows
        Use-BigInLibrary
        $run = Start-InScene 'chill'
        Start-Sleep -Seconds 2
        Assert-InkWithPicture 'dark' { Send-SceneKey $Numbers.code } 'Code, dark, by Alt+6'
        Assert-InkWithPicture 'light' { Send-SceneKey $Numbers.chill } 'Chill, light, by Alt+4'
        Send-SceneKey 0
        Assert-Mine
        Stop-Dock $script:Dock $run.Process
    } finally { Use-TestLibrary }
}

Record 'KD-422 set in Windows: a 5120 x 2880 picture, the ink with it within 0.3 s' {
    Hide-Windows
    Set-SceneOn $null
    [KaleoCi.Walls]::Set($Own, $Fit)
    Wait-Up $Own | Out-Null
    $run = Start-SceneDock
    Start-Sleep -Seconds 2
    # Dark first, unjudged, so each judged one changes the ink.
    [KaleoCi.Walls]::Set($BigDark, $Fill)
    Start-Sleep -Seconds 4
    Assert-InkWithPicture 'light' { [KaleoCi.Walls]::Set($BigLight, $Fill) } 'light, set in Windows'
    Assert-InkWithPicture 'dark' { [KaleoCi.Walls]::Set($BigDark, $Fill) } 'dark, set in Windows'
    [KaleoCi.Walls]::Set($Own, $Fit)
    Wait-Up $Own | Out-Null
    Stop-Dock $script:Dock $run.Process
}

# The check itself, on the screen: the picture comes up 1.2 s after its ink,
# made so with a small window in the old colour over the patch.
Record 'An ink that comes before its picture is seen, and named' {
    Hide-Windows
    Set-SceneOn $null
    [KaleoCi.Walls]::Set($Own, $Fit)
    Wait-Up $Own | Out-Null
    $run = Start-SceneDock
    Start-Sleep -Seconds 2
    [KaleoCi.Walls]::Set($BigDark, $Fill)
    Start-Sleep -Seconds 4
    $it = [hashtable]::Synchronized(@{ X = $PatchAt.X; Y = $PatchAt.Y; Colour = Get-ScreenPixel $PatchAt.X $PatchAt.Y; Go = $false; Stop = $false })
    $job = Start-PatchCover $it
    try {
        $bare = Get-OverPatch
        Wait-Until -TimeoutMs 10000 -What 'the window over the patch' -Condition { (Get-OverPatch) -match 'WindowsForms' } | Out-Null
        Assert-InkWithPicture 'light' { $it.Go = $true; [KaleoCi.Walls]::Set($BigLight, $Fill) } 'light, with the picture held back'
        $said = @($script:InkWrong)
        $script:InkWrong.Clear()
        Write-Host "  over the patch it was '$bare' before; the check says: $($said -join '; ')"
        if (-not $script:unjudged) {
            Assert ($said.Count -eq 1 -and $said[0] -match 'the ink should not change before the picture is up') "the check should name the early ink and nothing else, it said $($said.Count): $($said -join '; ')"
        }
    } finally {
        $it.Stop = $true
        $job | Wait-Job -Timeout 5 | Out-Null
        $job | Receive-Job -ErrorAction Continue
        $job | Remove-Job -Force
        [KaleoCi.Walls]::Set($Own, $Fit)
    }
    Wait-Up $Own | Out-Null
    Stop-Dock $script:Dock $run.Process
}

# KD-444: a wallpaper comes up at once. Each picture of the library has a
# copy in the size of the screen by now, and Windows gets that one. Ten
# Scenes by key and ten picks in Settings, light and dark in turn; the worst
# of each counts, and goes in the summary. The goal, 0.3 s, is for the
# owner's PC: this one is slower, so here it is said and not judged.
$Sized = Join-Path $script:DataDir 'wallpapers\sized'
$Ready = 'wallpapers: each has its copy in the size of the screens'
function Get-UpFile { [KaleoCi.Walls]::File() }
function Assert-Copy([string]$What) {
    $file = Get-UpFile
    $width = [KaleoCi.Native]::GetSystemMetrics(0); $height = [KaleoCi.Native]::GetSystemMetrics(1)
    $image = [Drawing.Image]::FromFile($file)
    try { $size = $image.Width, $image.Height } finally { $image.Dispose() }
    Write-Host "  $What`: Windows has $($size -join ' x ') for a screen of $width x $height"
    Assert ($size[0] -lt $BigWide) "$What`: Windows should have the copy, it has $($size -join ' x ')"
    Assert ($size[0] -ge $width -and $size[1] -ge $height) "$What`: the copy should cover the screen, it is $($size -join ' x ')"
}
function Write-Worst([string]$What) {
    $picture = ($script:Films | Measure-Object Picture -Maximum).Maximum
    $ink = ($script:Films | Measure-Object Ink -Maximum).Maximum
    $line = "KD-444 $What, $($script:Films.Count) changes: the picture after $(($script:Films | ForEach-Object Picture) -join ', ') ms (worst $picture), the ink at most $(($script:Films | ForEach-Object Ink) -join ', ') ms after it (worst $ink)"
    Write-Host "  $line"
    if ($env:GITHUB_STEP_SUMMARY) { $line | Out-File -Append $env:GITHUB_STEP_SUMMARY }
}

# What the minute costs in which they are made, once after a start: the
# app's own memory and CPU each 100 ms, beside what all its processes hold
# before. Said, not judged: the promise is about a dock that rests.
function Watch-Copies([long]$At) {
    $app = Get-Process kaleo-dock | Select-Object -First 1
    $all = (Get-MemorySample 'before' $app.Id 0).PrivateWsMB
    $app.Refresh()
    $before = $app.WorkingSet64; $peak = $before; $busy = $app.TotalProcessorTime
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ((Read-LogSince $At) -notmatch $Ready) {
        Assert ($clock.ElapsedMilliseconds -lt 90000) 'the copies should be there within 90 s'
        for ($i = 0; $i -lt 5; $i++) {
            Start-Sleep -Milliseconds 100
            $app.Refresh()
            if ($app.WorkingSet64 -gt $peak) { $peak = $app.WorkingSet64 }
        }
    }
    $took = $clock.Elapsed.TotalSeconds
    $app.Refresh()
    $cpu = ($app.TotalProcessorTime - $busy).TotalSeconds
    Start-Sleep -Seconds 12
    $app.Refresh()
    (Read-LogSince $At) -split "`n" | Where-Object { $_ -match $Ready } | ForEach-Object { Write-Host "  log | $($_.Trim())" }
    $line = 'KD-444 while the copies are made, {0:N1} s: the app has {1:N0} MB before, {2:N0} MB at most, {3:N0} MB 12 s after; all processes hold {4:N0} MB before, so about {5:N0} MB at most; {6:N1} s of CPU, {7:N1} % of this machine' -f `
        $took, ($before / 1MB), ($peak / 1MB), ($app.WorkingSet64 / 1MB), $all, ($all + ($peak - $before) / 1MB), $cpu, (100 * $cpu / $took / [Environment]::ProcessorCount)
    Write-Host "  $line"
    if ($env:GITHUB_STEP_SUMMARY) { $line | Out-File -Append $env:GITHUB_STEP_SUMMARY }
}
# A progressive JPEG is held whole while it is read, whatever size is wanted
# of it; a baseline one comes in strips.
function Test-Progressive([string]$Path) {
    $bytes = [IO.File]::ReadAllBytes($Path)
    for ($at = 2; $at + 4 -lt $bytes.Length -and $bytes[$at] -eq 0xFF; $at += 2 + 256 * $bytes[$at + 2] + $bytes[$at + 3]) {
        if ($bytes[$at + 1] -eq 0xC2) { return $true }
        if ($bytes[$at + 1] -in 0xC0, 0xC1, 0xDA) { return $false }
    }
    return $false
}

Record 'KD-444 ten Scenes by key: Windows gets the copy in the size of the screen' {
    try {
        Hide-Windows
        Use-BigInLibrary
        $script:Films.Clear()
        # The cases before had time to make them.
        Remove-Item $Sized -Recurse -Force -ErrorAction SilentlyContinue
        $at = Get-LogLength
        $run = Start-InScene 'chill'
        Watch-Copies $at
        for ($i = 1; $i -le 5; $i++) {
            Assert-InkWithPicture 'dark' { Send-SceneKey $Numbers.code } "Code, dark, $i of 5"
            if ($i -eq 1) {
                Assert-Copy 'Code'
                Assert ((Split-Path (Get-UpFile)) -eq $Sized) "a Scene's should come from Kaleo's own folder"
            }
            Assert-InkWithPicture 'light' { Send-SceneKey $Numbers.chill } "Chill, light, $i of 5"
        }
        Write-Worst 'Scenes by key'
        Send-SceneKey 0
        Assert-Mine
        Stop-Dock $script:Dock $run.Process
        # The next start knows them, and makes none again.
        $made = @(Get-ChildItem $Sized -Filter '*.jpg' | ForEach-Object { "$($_.Name) $($_.LastWriteTimeUtc.Ticks)" })
        Assert ($made.Count -gt 0) 'there should be copies'
        $at = Get-LogLength
        $run = Start-SceneDock
        Start-Sleep -Seconds 12
        Assert ((Read-LogSince $at) -notmatch $Ready) 'nothing should be made again'
        $now = @(Get-ChildItem $Sized -Filter '*.jpg' | ForEach-Object { "$($_.Name) $($_.LastWriteTimeUtc.Ticks)" })
        Assert (($made -join '|') -eq ($now -join '|')) "the copies should be the same, were $($made -join ', '), are $($now -join ', ')"
        Stop-Dock $script:Dock $run.Process
    } finally { Use-TestLibrary }
}

Record 'KD-444 ten picks in Settings, and two quick ones: the last one stays' {
    try {
        Hide-Windows
        Use-BigInLibrary
        $script:Films.Clear()
        Set-SceneOn $null
        [KaleoCi.Walls]::Set($Own, $Fit)
        Wait-Up $Own | Out-Null
        $run = Start-SceneDock
        # They are there from the case before, or are made by then.
        Start-Sleep -Seconds 14
        Select-FromDockMenu 'Settings'
        Invoke-InSettings 'Wallpapers'
        Invoke-InSettings 'Desktop test 2'
        Start-Sleep -Seconds 4
        for ($i = 1; $i -le 5; $i++) {
            Assert-InkWithPicture 'light' { Invoke-InSettings 'Desktop test 1' } "Desktop test 1, light, $i of 5"
            if ($i -eq 1) {
                Assert-Copy 'the desktop''s'
                Assert ((Split-Path (Get-UpFile)) -ne $Sized) 'the desktop''s should lie with the user''s pictures: it stays when Kaleo is removed'
            }
            Assert-InkWithPicture 'dark' { Invoke-InSettings 'Desktop test 2' } "Desktop test 2, dark, $i of 5"
        }
        Write-Worst 'picks in Settings'
        # KD-445: a pick that came while Windows took the one before was lost.
        function Assert-Patch([string]$Tone, [string]$When) {
            $off = Get-ColourDistance (Get-ScreenPixel $PatchAt.X $PatchAt.Y) ([Drawing.ColorTranslator]::FromHtml($BigPatch[$Tone]))
            Write-Host "  $When`: the $Tone one is up if this is 24 or less: $off"
            if ($off -gt 24) { $script:lost.Add("$When`: the $Tone one should be up, the patch is $off off it") }
        }
        $script:lost = [System.Collections.Generic.List[string]]::new()
        foreach ($pause in 0, 60, 150, 300) {
            foreach ($last in 'light', 'dark') {
                $first, $second = if ($last -eq 'light') { 'Desktop test 2', 'Desktop test 1' } else { 'Desktop test 1', 'Desktop test 2' }
                Invoke-InSettings $first
                Start-Sleep -Milliseconds $pause
                Invoke-InSettings $second
                Start-Sleep -Seconds 4
                Assert-Patch $last "two picks, $pause ms apart"
            }
            # The same with a Scene in between: it shows its own, and the
            # last pick is there after it.
            Invoke-InSettings 'Desktop test 2'
            Start-Sleep -Milliseconds $pause
            Send-SceneKey $Numbers.chill
            Start-Sleep -Seconds 4
            Assert-Patch 'light' "a pick, and Chill $pause ms after it"
            Send-SceneKey 0
            Start-Sleep -Seconds 4
            Assert-Patch 'dark' "a pick, Chill $pause ms after it, then the desktop"
            Invoke-InSettings 'Desktop test 1'
            Start-Sleep -Milliseconds $pause
            Send-SceneKey $Numbers.code
            Start-Sleep -Milliseconds $pause
            Send-SceneKey 0
            Start-Sleep -Seconds 4
            Assert-Patch 'light' "a pick, Code and the desktop, $pause ms apart"
        }
        Assert ($script:lost.Count -eq 0) ($script:lost -join '; ')
        Stop-Dock $script:Dock $run.Process
    } finally {
        Use-TestLibrary
        $s = Read-Settings
        if ($s -and $s.wallpapers.picks.PSObject.Properties['desktop']) {
            $s.wallpapers.picks.PSObject.Properties.Remove('desktop')
            Set-Content -Path $SettingsFile -Value ($s | ConvertTo-Json -Depth 12) -Encoding utf8NoBOM
        }
    }
}

# The copy is as sharp as the file: the same fine picture given to Windows
# as the file and as its copy, on a screen of 1920 x 1200 like the owner's,
# or of 1920 x 1080 where the machine refuses that, one part of the desktop
# 1:1 in the log for each. Judged by how much its neighbours differ, on a
# made-up picture of thin lines and small words: a smooth one differs as
# little when its copy is too small. A copy made too small on purpose has to
# fail the same check. The installer's own Chill, where there is one, is
# there too, to be looked at by a person.
Add-Type -ReferencedAssemblies System.Drawing.Common, System.Drawing.Primitives -TypeDefinition @'
using System;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
namespace KaleoCi {
    public static class Fine {
        // The mean step in brightness from a pixel to the next one across.
        public static double Steps(Bitmap picture) {
            var all = new Rectangle(0, 0, picture.Width, picture.Height);
            BitmapData data = picture.LockBits(all, ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
            try {
                var bytes = new byte[data.Stride * picture.Height];
                Marshal.Copy(data.Scan0, bytes, 0, bytes.Length);
                double sum = 0;
                for (int y = 0; y < picture.Height; y++) for (int x = 1; x < picture.Width; x++) {
                    int i = y * data.Stride + x * 4;
                    sum += Math.Abs(Light(bytes, i) - Light(bytes, i - 4));
                }
                return sum / ((picture.Width - 1) * picture.Height);
            } finally { picture.UnlockBits(data); }
        }
        static double Light(byte[] b, int i) { return b[i] * 0.114 + b[i + 1] * 0.587 + b[i + 2] * 0.299; }
    }
}
'@
function New-FinePicture([string]$Path) {
    $bitmap = [Drawing.Bitmap]::new($BigWide, $BigHigh)
    $drawing = [Drawing.Graphics]::FromImage($bitmap)
    $drawing.SmoothingMode = [Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $drawing.Clear([Drawing.ColorTranslator]::FromHtml('#E4D9C6'))
    $random = [Random]::new(7)
    $ink = [Drawing.ColorTranslator]::FromHtml('#243B2F')
    for ($i = 0; $i -lt 5000; $i++) {
        $pen = [Drawing.Pen]::new($ink, [float](1 + 5 * $random.NextDouble()))
        $x = $random.Next(0, $BigWide); $y = $random.Next(0, $BigHigh)
        $drawing.DrawLine($pen, $x, $y, $x + $random.Next(-160, 160), $y + $random.Next(-220, 220))
        $pen.Dispose()
    }
    $brush = [Drawing.SolidBrush]::new($ink)
    foreach ($size in 24, 32, 44, 60) {
        $font = [Drawing.Font]::new('Segoe UI', $size, [Drawing.GraphicsUnit]::Pixel)
        for ($i = 0; $i -lt 80; $i++) { $drawing.DrawString('Morning light in the pines', $font, $brush, $random.Next(0, 4400), $random.Next(0, 2800)) }
        $font.Dispose()
    }
    $brush.Dispose()
    $drawing.Dispose()
    $bitmap.Save($Path, [Drawing.Imaging.ImageFormat]::Jpeg)
    $bitmap.Dispose()
}
function Save-Part([string]$File, [string]$Name) {
    [KaleoCi.Walls]::Set($File, 4)
    Wait-Until -TimeoutMs 15000 -What $Name -Condition { [KaleoCi.Walls]::File() -eq $File } | Out-Null
    Start-Sleep -Seconds 3
    # Inside the screen that is really there: nothing beyond it is drawn.
    $screen = Get-DisplayResolution
    $part = Get-ScreenBitmap ([Math]::Min(1100, $screen.Width - 480)) ([Math]::Min(300, $screen.Height - 300)) 480 300
    try {
        $path = Join-Path $OutDir "$Name.png"
        $part.Save($path, [Drawing.Imaging.ImageFormat]::Png)
        $data = [Convert]::ToBase64String([IO.File]::ReadAllBytes($path))
        $count = [Math]::Ceiling($data.Length / 12000)
        for ($i = 0; $i -lt $count; $i++) {
            Write-Host "KALEO_SHOT $Name $($i + 1)/$count $($data.Substring($i * 12000, [Math]::Min(12000, $data.Length - $i * 12000)))"
        }
        return [KaleoCi.Fine]::Steps($part)
    } finally { $part.Dispose() }
}
# $From at two thirds of its width and height.
function New-TooSmall([string]$From, [string]$To) {
    $picture = [Drawing.Image]::FromFile($From)
    try {
        $small = [Drawing.Bitmap]::new([int]($picture.Width * 2 / 3), [int]($picture.Height * 2 / 3))
        $drawing = [Drawing.Graphics]::FromImage($small)
        try {
            $drawing.InterpolationMode = [Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
            $drawing.DrawImage($picture, 0, 0, $small.Width, $small.Height)
            $small.Save($To, [Drawing.Imaging.ImageFormat]::Jpeg)
        } finally { $drawing.Dispose(); $small.Dispose() }
    } finally { $picture.Dispose() }
}
# Whether a copy whose neighbours differ by $Copy is as sharp as the file.
function Test-Sharp([double]$File, [double]$Copy) { $Copy -ge 0.9 * $File }
Record 'KD-444 the copy is as sharp as the file' {
    $screen = Get-DisplayResolution
    try {
        foreach ($high in 1200, 1080) {
            $answer = Set-DisplayResolution 1920 $high
            $now = Get-DisplayResolution
            Write-Host "  asked for 1920 x $high, Windows answered $answer`: the screen is $($now.Width) x $($now.Height), was $($screen.Width) x $($screen.Height)"
            $given = $now.Width -eq 1920 -and $now.Height -eq $high
            if ($given) { break }
        }
        $fine = Join-Path $Mine 'fine.jpg'
        New-FinePicture $fine
        if ($real) {
            foreach ($one in Get-ChildItem $library -Filter '*-5120x2880.jpg') { Write-Host "  $($one.Name): progressive $(Test-Progressive $one.FullName)" }
            # Code's place in the test library, for this case alone.
            $BigDark = Join-Path $Mine 'real.jpg'
            Copy-Item $real[0].FullName $BigDark -Force
        }
        Use-BigInLibrary $fine
        Remove-Item $Sized -Recurse -Force -ErrorAction SilentlyContinue
        $at = Get-LogLength
        $run = Start-InScene 'chill'
        Watch-Copies $at
        Send-SceneKey 0
        Assert-Mine
        $copy = @(Get-ChildItem $Sized -Filter 'chill-01-test-1-*.jpg')
        Assert ($copy.Count -eq 1) "Chill should have one copy, there are $($copy.Name -join ', ')"
        # Windows keeps what is set in a file of its own: both are given to
        # it from the same folder, with no dock and no window in the way.
        $small = Join-Path $Mine 'fine-copy.jpg'
        Copy-Item $copy[0].FullName $small -Force
        Stop-Dock $script:Dock $run.Process
        if (-not $given) { Skip-Case "this machine gives neither 1920 x 1200 nor 1920 x 1080, the screen is $($now.Width) x $($now.Height)"; return }
        Hide-Windows
        $one = Save-Part $fine 'wallpaper-the-file'
        $other = Save-Part $small 'wallpaper-its-copy'
        $wrong = Join-Path $Mine 'fine-too-small.jpg'
        New-TooSmall $small $wrong
        $less = Save-Part $wrong 'wallpaper-too-small'
        Write-Host ('  on a screen of {0} x {1}, {2}: the mean step between neighbours is {3:N2} with the file, {4:N2} with the copy, {5:N2} with a copy made too small on purpose' -f $now.Width, $now.Height, $copy[0].Name, $one, $other, $less)
        if ($real) {
            $theirs = @(Get-ChildItem $Sized -Filter 'code-01-test-1-*.jpg')
            Assert ($theirs.Count -eq 1) "the installer's own should have one copy, there are $($theirs.Name -join ', ')"
            $realSmall = Join-Path $Mine 'real-copy.jpg'
            Copy-Item $theirs[0].FullName $realSmall -Force
            $realFile = Save-Part $BigDark 'wallpaper-the-real-file'
            $realCopy = Save-Part $realSmall 'wallpaper-the-real-copy'
            Write-Host ('  {0}, to be looked at: {1:N2} with the file, {2:N2} with the copy' -f $real[0].Name, $realFile, $realCopy)
        }
        Assert ($one -gt 2) 'the part should show the picture, it has hardly any detail'
        Assert (-not (Test-Sharp $one $less)) 'this check should see a copy that is too small, and does not'
        Assert (Test-Sharp $one $other) 'the copy should be as sharp as the file'
    } finally {
        [void](Set-DisplayResolution $screen.Width $screen.Height)
        [KaleoCi.Walls]::Set($Own, $Fit)
        Use-TestLibrary
    }
}

# KD-460: a wallpaper that isn't Kaleo's doing. Windows broadcasts nothing
# for one set through its IDesktopWallpaper, so nothing in Kaleo looked
# again: pale text on a pale picture, also after the dock was away and back.
# Each way a wallpaper comes by itself here, judged by the dock's text on
# the screen. "wallpaper-unseen" drops Windows' notice, which leaves what
# Windows broadcasts and the look the dock takes as it comes in.
function Get-WantedInk([string]$Tone) { if ($Tone -eq 'light') { 'dark' } else { 'light' } }
function Assert-InkSoon([string]$Tone, [string]$What, [int]$WithinMs = 3000) {
    $should = Get-WantedInk $Tone
    $clock = [Diagnostics.Stopwatch]::StartNew()
    do { $ink = Get-SettledInk } while ($ink -ne $should -and $clock.ElapsedMilliseconds -lt $WithinMs)
    Write-Host "  $What`: ink $ink after $($clock.ElapsedMilliseconds) ms, should be $should"
    if (-not (Test-BehindDock $Tone $What)) { return }
    Assert ($ink -eq $should) "$What`: the dock's text over a $Tone picture should be $should, is still $(if ($ink) { $ink } else { 'not to be read' }) after $WithinMs ms"
}
function Write-ToneLog([long]$Since) {
    @((Read-LogSince $Since) -split "`n" | Where-Object { $_ -match 'tone: |wallpaper: |dock: revealed|dock: hidden' }) |
        ForEach-Object { Write-Host "  log | $($_.Trim())" }
}
function Set-DockHide([string]$Hide) {
    $now = Read-Settings
    $now.dock | Add-Member -NotePropertyName hide -NotePropertyValue $Hide -Force
    Set-Content -Path $SettingsFile -Value ($now | ConvertTo-Json -Depth 12) -Encoding utf8NoBOM
}

Record 'KD-460 with a Scene on: a wallpaper another program sets, the ink with it within 0.3 s' {
    Hide-Windows
    $run = Start-InScene 'chill'
    Start-Sleep -Seconds 2
    [KaleoCi.Walls]::Set($BigLight, $Fill)
    Start-Sleep -Seconds 4
    Assert-InkWithPicture 'dark' { [KaleoCi.Walls]::Set($BigDark, $Fill) } 'dark, set in Chill'
    Assert-InkWithPicture 'light' { [KaleoCi.Walls]::Set($BigLight, $Fill) } 'light, set in Chill'
    # Theirs to keep: Alt+0 doesn't take it away, as in "One the user picks".
    [KaleoCi.Walls]::Set($Own, $Fit)
    Wait-Up $Own | Out-Null
    Stop-Dock $script:Dock $run.Process
}

$InkSlides = Join-Path $Mine 'ink-slides'
New-Item -ItemType Directory -Force -Path $InkSlides | Out-Null
Copy-Item $BigLight (Join-Path $InkSlides 'one-light.jpg') -Force
Copy-Item $BigDark (Join-Path $InkSlides 'two-dark.jpg') -Force
Record 'KD-460 a slideshow: the ink follows each picture' {
    Hide-Windows
    Set-SceneOn $null
    [KaleoCi.Walls]::Set($Own, $Fill)
    Wait-Up $Own | Out-Null
    $run = Start-SceneDock
    try {
        Start-Sleep -Seconds 2
        $at = Get-LogLength
        # A slideshow keeps the position there was, Fill from just above.
        [KaleoCi.Walls]::SetSlides($InkSlides)
        $last = ''
        $turns = 0
        foreach ($turn in 0..3) {
            if ($turn) {
                $clock = [Diagnostics.Stopwatch]::StartNew()
                while ($true) {
                    try { [KaleoCi.Walls]::NextSlide(); break }
                    catch { if ($clock.ElapsedMilliseconds -ge 5000) { throw }; Start-Sleep -Milliseconds 50 }
                }
            }
            $clock = [Diagnostics.Stopwatch]::StartNew()
            do {
                $file = [KaleoCi.Walls]::File()
                Start-Sleep -Milliseconds 20
            } while (($file -eq $last -or -not $file -or (Split-Path $file) -ne $InkSlides) -and $clock.ElapsedMilliseconds -lt 10000)
            if (-not $file -or (Split-Path $file) -ne $InkSlides) { Skip-Case "the slideshow shows none of its pictures ($file)"; return }
            if ($file -eq $last) { Write-Host '  the slideshow did not turn this time'; continue }
            $last = $file
            $turns++
            $tone = if ($file -match 'light') { 'light' } else { 'dark' }
            Assert-InkSoon $tone "slide $turns, $(Split-Path $file -Leaf)"
        }
        # The first picture may be a dark one, as the user's own was.
        if ($turns -lt 2) { Skip-Case 'the slideshow never turned, so no change of ink could be seen' }
    } finally { Write-ToneLog $at }
    [KaleoCi.Walls]::Set($Own, $Fit)
    Wait-Up $Own | Out-Null
    Stop-Dock $script:Dock $run.Process
}

# Explorer's own "Set as desktop background" on a file.
function Set-ByExplorer([string]$Path) {
    $folder = (New-Object -ComObject Shell.Application).NameSpace((Split-Path $Path))
    $folder.ParseName((Split-Path $Path -Leaf)).InvokeVerb('setdesktopwallpaper')
}
Record 'KD-460 by Explorer''s "Set as desktop background": the ink follows' {
    foreach ($bench in 'wallpaper-unseen', '') {
        Hide-Windows
        Set-SceneOn $null
        [KaleoCi.Walls]::Set($BigDark, $Fill)
        Wait-Up $BigDark | Out-Null
        $run = Start-SceneDock $bench
        Start-Sleep -Seconds 2
        $at = Get-LogLength
        $asked = [Diagnostics.Stopwatch]::StartNew()
        Set-ByExplorer $BigLight
        try { Wait-Until -TimeoutMs 10000 -What 'another wallpaper' -Condition { (Get-Up) -ne $BigDark } | Out-Null }
        catch { Skip-Case "Explorer did not take the picture: $(Get-Up)"; Stop-Dock $script:Dock $run.Process; return }
        Write-Host "  Windows names it after $($asked.ElapsedMilliseconds) ms"
        if ($bench) {
            # Only written down: whether Windows broadcasts this one.
            Start-Sleep -Seconds 4
            Write-Host "  INFO: without Windows' notice the ink is $(Get-SettledInk) over the light picture; 'dark' means that Windows broadcast this one"
        } else { Assert-InkSoon 'light' 'by Explorer' }
        Write-ToneLog $at
        Stop-Dock $script:Dock $run.Process
    }
    [KaleoCi.Walls]::Set($Own, $Fit)
    Wait-Up $Own | Out-Null
}

# The second net: Windows' notice dropped, and the dock away while the
# wallpaper changes. It comes in at once, reads the new picture meanwhile
# and has its ink right after. And with the notice alone, the dock has the
# ink before it comes in.
Record 'KD-460 the dock comes in over another wallpaper: its ink is right, also without Windows'' notice' {
    $hideWas = (Read-Settings).dock.hide
    $middle = [int]([KaleoCi.Native]::GetSystemMetrics(0) / 2)
    $bottom = [KaleoCi.Native]::GetSystemMetrics(1) - 1
    try {
        Set-DockHide 'always'
        foreach ($bench in 'wallpaper-unseen', '') {
            $how = if ($bench) { 'by the look as it comes in' } else { "by Windows' notice" }
            Hide-Windows
            Set-SceneOn $null
            [KaleoCi.Walls]::Set($BigDark, $Fill)
            Wait-Up $BigDark | Out-Null
            Move-Pointer 300 300
            $at = Get-LogLength
            $run = Start-SceneDock $bench
            Wait-Until -TimeoutMs 15000 -What 'the dock away' -Condition { (Read-LogSince $at) -match 'dock: hidden' } | Out-Null
            foreach ($tone in 'light', 'dark') {
                $picture = if ($tone -eq 'light') { $BigLight } else { $BigDark }
                [KaleoCi.Walls]::Set($picture, $Fill)
                Wait-Up $picture | Out-Null
                Start-Sleep -Seconds 3
                $since = Get-LogLength
                $clock = [Diagnostics.Stopwatch]::StartNew()
                Move-Pointer $middle $bottom
                Wait-Until -TimeoutMs 5000 -What 'the dock coming in' -Condition { (Read-LogSince $since) -match 'dock: revealed' } | Out-Null
                Write-Host "  $tone, $how`: comes in after $($clock.ElapsedMilliseconds) ms at the edge"
                try { Assert-InkSoon $tone "$tone, $how" 2500 } finally { Write-ToneLog $since }
                $since = Get-LogLength
                Move-Pointer 300 300
                Wait-Until -TimeoutMs 10000 -What 'the dock away again' -Condition { (Read-LogSince $since) -match 'dock: hidden' } | Out-Null
            }
            Stop-Dock $script:Dock $run.Process
        }
    } finally {
        Get-Process kaleo-dock -ErrorAction SilentlyContinue | Stop-Process -Force
        Set-DockHide $(if ($hideWas) { $hideWas } else { 'never' })
    }
    [KaleoCi.Walls]::Set($Own, $Fit)
    Wait-Up $Own | Out-Null
}

# Quick keys end on the last Scene's picture, and on the user's own, and
# the dock's text on the picture that stays (KD-422: the picture is read on
# a thread of its own, and a read of one passed over must not win). With
# the big pictures, so each read takes as long as a photo's: Chill light,
# Code dark, the user's own dark green.
Record 'Switching fast ends on the last Scene, and on the Desktop' {
    try {
        Hide-Windows
        Use-BigInLibrary
        $run = Start-InScene 'chill'
        foreach ($number in 2, 6, 4, 2, 6, 4, 2, 6, 4, 6) { Send-SceneKey $number; Start-Sleep -Milliseconds 60 }
        Wait-Until -TimeoutMs 15000 -What 'the last Scene saved' -Condition { (Read-Settings).scenes.on -eq 'code' } | Out-Null
        Wait-Up 'code' | Out-Null
        Start-Sleep -Seconds 3
        Assert ((Get-Up) -eq 'code') "the last Scene's should stay up, there is $(Get-Up)"
        $ink = Get-SettledInk
        Assert ($ink -eq 'light') "after the quick keys the dock's text over Code's dark picture should be light, is $ink"
        foreach ($number in 2, 0, 4, 0, 6, 0) { Send-SceneKey $number; Start-Sleep -Milliseconds 60 }
        Wait-Until -TimeoutMs 15000 -What 'the Desktop saved' -Condition { $null -eq (Read-Settings).scenes.on } | Out-Null
        Assert-Mine
        Start-Sleep -Seconds 3
        Assert ((Get-Up) -eq $Own) "the user's own should stay up, there is $(Get-Up)"
        $ink = Get-SettledInk
        Assert ($ink -eq 'light') "after the quick keys the dock's text over the user's own dark picture should be light, is $ink"
        Stop-Dock $script:Dock $run.Process
    } finally { Use-TestLibrary }
}

# Three wallpapers left the library before launch; test builds may have saved
# one. What is on the screen stays, a Scene shows its own, nothing downloads.
Record 'A saved wallpaper that left the library: nothing changes by itself, a Scene shows its own' {
    [KaleoCi.Walls]::Set($Own, $Fit)
    Wait-Up $Own | Out-Null
    $s = Get-Content $SettingsFile -Raw | ConvertFrom-Json
    $before = $s.wallpapers | ConvertTo-Json -Depth 20 | ConvertFrom-Json
    $s.scenes.on = $null
    $s.wallpapers.picks = [pscustomobject]@{ desktop = @{ library = 'classics/01' }; chill = @{ library = 'classics/02' } }
    $s | ConvertTo-Json -Depth 20 | Set-Content $SettingsFile -Encoding utf8NoBOM
    $at = Get-LogLength
    $run = Start-SceneDock
    try {
        Start-Sleep -Seconds 3
        Assert ((Get-Up) -eq $Own) "what was on the screen should stay, there is $(Get-Up)"
        Send-SceneKey $Numbers.chill
        Wait-Up 'chill' | Out-Null
        Send-SceneKey 0
        Assert-Mine
        Assert ((Read-LogSince $at) -notmatch 'wallpapers: (downloading|not downloaded)') 'nothing should be downloaded'
        Assert ((Read-Settings).wallpapers.picks.desktop.library -eq 'classics/01') 'the settings should be the saved ones still, not started over'
    } finally {
        Stop-Dock $script:Dock $run.Process
        $s = Get-Content $SettingsFile -Raw | ConvertFrom-Json
        $s.wallpapers = $before
        $s | ConvertTo-Json -Depth 20 | Set-Content $SettingsFile -Encoding utf8NoBOM
    }
}

Record 'One the user picks in Windows during a Scene stays' {
    $run = Start-InScene 'chill'
    [KaleoCi.Walls]::Set($Other, $Fit)
    Wait-Up $Other | Out-Null
    Stop-Dock $script:Dock $run.Process
    Start-Sleep -Seconds 2
    Assert-Mine $Other
}

# The slideshow is back, and Windows runs it as it did before Kaleo.
function Assert-Slides {
    Assert ([KaleoCi.Walls]::SlidesEvery() -eq 1800000) "it should turn every 30 minutes, not every $([KaleoCi.Walls]::SlidesEvery()) ms"
    if ($script:SlidesRun) { Assert (Test-SlidesRun) 'Windows should turn the slideshow, as it did before Kaleo' }
    else { Skip-Case 'Windows did not turn the slideshow before Kaleo either, so only its folder and its time were compared' }
}
$script:SlidesRun = $null

foreach ($slideshow in $false, $true) {
    $what = if ($slideshow) { 'the slideshow' } else { 'the user''s own picture' }
    $back = if ($slideshow) { "slides $Slides" } else { $Own }
    Record "Quit: $what is back" {
        $run = Start-InScene -Slideshow:$slideshow
        Stop-Dock $script:Dock $run.Process
        Assert-Mine $back
        if ($slideshow) { Assert-Slides }
        Assert (Get-TaskbarSeen) 'the taskbar should be on screen'
    }
    Record "End task: $what is back" {
        $run = Start-InScene -Slideshow:$slideshow
        Stop-Process -Id $run.Process.Id -Force
        Assert-Mine $back
        if ($slideshow) { Assert-Slides }
        Assert (Get-TaskbarSeen) 'the taskbar should be on screen'
    }
}

# This PC has one screen. In a Scene, writes a second one into the journal
# that had a picture of its own and isn't connected, as after unplugging it.
$Journals = 'wallpaper-journal.json', 'wallpaper-before.json' | ForEach-Object { Join-Path $script:DataDir "wallpapers\$_" }
function Add-AwayScreen {
    foreach ($file in $Journals) {
        $journal = Get-Content $file -Raw | ConvertFrom-Json
        $journal.before.screens = @($journal.before.screens) + [pscustomobject]@{ id = '\\?\DISPLAY#KALEO#away'; file = $Other }
        Set-Content -Path $file -Value ($journal | ConvertTo-Json -Depth 12) -Encoding utf8NoBOM
    }
}
# It never comes back, and the cases after this one have no second screen.
function Remove-AwayScreen {
    Get-Process kaleo-dock -ErrorAction SilentlyContinue | Stop-Process -Force
    Wait-Until -TimeoutMs 20000 -What 'the watchdog done' -Condition { @(Get-WatchdogProcesses).Count -eq 0 } | Out-Null
    Remove-Item $Journals -Force -ErrorAction SilentlyContinue
}

Record 'A slideshow with a second screen away: it runs again after each of two Scenes' {
    try {
        $run = Start-InScene 'chill' -Slideshow
        Add-AwayScreen
        Send-SceneKey 0
        Wait-Up "slides $Slides" | Out-Null
        Start-Sleep -Seconds 1
        Assert (Get-Owed) 'the journal should still know the screen that is away'
        Send-SceneKey $Numbers.code
        Wait-Up 'code' | Out-Null
        Send-SceneKey 0
        Wait-Up "slides $Slides" | Out-Null
        Send-SceneKey $Numbers.game
        Wait-Up 'game' | Out-Null
        Stop-Process -Id $run.Process.Id -Force
        Wait-Up "slides $Slides" 20000 | Out-Null
        Assert-Slides
    } finally { Remove-AwayScreen }
}

Record 'A slideshow the user turns on in a Scene stays, with a second screen away' {
    try {
        $run = Start-InScene 'chill'
        Add-AwayScreen
        [KaleoCi.Walls]::SetSlides($Slides)
        Wait-Up "slides $Slides" | Out-Null
        Send-SceneKey 0
        Wait-Until -TimeoutMs 10000 -What 'the Desktop saved' -Condition { $null -eq (Read-Settings).scenes.on } | Out-Null
        Start-Sleep -Seconds 3
        Assert ((Get-Up) -eq "slides $Slides") "the slideshow should stay, there is $(Get-Up)"
        Stop-Dock $script:Dock $run.Process
        Start-Sleep -Seconds 3
        Assert ((Get-Up) -eq "slides $Slides") "the slideshow should stay after the end, there is $(Get-Up)"
    } finally { Remove-AwayScreen }
}

Record 'End task in the middle of a switch: the user''s own picture is back' {
    foreach ($after in 0, 40, 120, 250, 400) {
        $run = Start-InScene 'chill'
        Send-SceneKey $Numbers.code
        Start-Sleep -Milliseconds $after
        Stop-Process -Id $run.Process.Id -Force
        Wait-Until -TimeoutMs 20000 -What 'the watchdog done' -Condition { @(Get-WatchdogProcesses).Count -eq 0 } | Out-Null
        Write-Host "  killed $after ms after the key"
        Assert-Mine
    }
}

Record 'A crash: the user''s own picture is back' {
    $run = Start-InScene
    Stop-Dock $script:Dock $run.Process
    Assert-Mine
    # The Scene that was on is on again, and shows its picture; 3 s after
    # the start comes the panic.
    Assert ((Read-Settings).scenes.on -eq 'chill') 'Chill should be on at the next start'
    $at = Get-LogLength
    $run = Start-Dock $script:Dock 'panic'
    Wait-Until -TimeoutMs 20000 -What 'the panic' -Condition { $run.Process.HasExited } | Out-Null
    Assert ((Read-LogSince $at) -match "wallpapers: a Scene's shown=Yes") "the Scene's should have been up before the panic"
    Assert-Mine
    Assert (Get-TaskbarSeen) 'the taskbar should be on screen'
}

# A dock and its watchdog both killed in a Scene: its picture stays up.
function Stop-Both($Run) {
    Get-WatchdogProcesses | Stop-Process -Force
    Stop-Process -Id $Run.Process.Id -Force
    Start-Sleep -Seconds 1
    Assert ((Get-Up) -eq 'chill') "with nothing left running the Scene's should still be up for this case, there is $(Get-Up)"
}

Record 'A start that hangs: the user''s own picture is back' {
    $run = Start-InScene
    Stop-Both $run
    $env:KALEO_BENCH = 'start-hang'
    $hung = Start-Process -FilePath $script:Dock -PassThru
    Remove-Item Env:\KALEO_BENCH
    Wait-Until -TimeoutMs 40000 -What 'the watchdog ending the start' -Condition { $hung.HasExited } | Out-Null
    Assert-Mine
    Assert (Get-TaskbarSeen) 'the taskbar should be on screen'
    # Its message waits for OK.
    Get-WatchdogProcesses | Stop-Process -Force
}

Record 'Both killed: the next start brings the user''s own picture back' {
    $run = Start-InScene
    Stop-Both $run
    Set-SceneOn $null
    $run = Start-SceneDock
    Assert-Mine
    Stop-Dock $script:Dock $run.Process
}

Record 'Both killed with a Scene on: the next start shows it, and Alt+0 still has the user''s own' {
    $run = Start-InScene
    Stop-Both $run
    $run = Start-SceneDock
    Wait-Up 'chill' | Out-Null
    Assert (Get-Owed) "the journal should still hold the user's own"
    Send-SceneKey 0
    Assert-Mine
    Stop-Dock $script:Dock $run.Process
}

Record 'Explorer takes 12 s to answer about the wallpaper: the taskbar does not wait for it' {
    $stall = Join-Path $env:RUNNER_TEMP 'wallpaper-stall'
    Set-Content $stall '0'
    $env:KALEO_CI_WALLPAPER_STALL = $stall
    $run = Start-InScene
    $at = Get-WatchdogLength
    Set-Content $stall ([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() + 12000)
    $clock = [Diagnostics.Stopwatch]::StartNew()
    Stop-Process -Id $run.Process.Id -Force
    Wait-Until -TimeoutMs 5000 -What 'the taskbar' -Condition { Get-TaskbarSeen } | Out-Null
    Write-Host "  the taskbar was on screen after $($clock.ElapsedMilliseconds) ms"
    Assert ((Get-Up) -eq 'chill') "the Scene's should still be up while Explorer is slow"
    Assert-Mine $Own 30000
    Write-Host "  the user's own was back after $($clock.ElapsedMilliseconds) ms"
    $said = Read-WatchdogSince $at
    Assert ($said -match 'wallpaper: still being put back in a helper') 'the watchdog should have left the helper to finish'
}

# Windows stops naming the picture a moment after its file is gone, which
# then reads as a colour alone. That is no answer to the question.
# It is also the first Scene by its key here, whose toast says how to go
# back: both come in one.
function Set-FileGone {
    Set-SceneOn $null
    $now = Read-Settings
    $now.scenes.PSObject.Properties.Remove('keyHint')
    if ($now.wallpapers) { 'asked', 'askedTwice' | ForEach-Object { $now.wallpapers.PSObject.Properties.Remove($_) } }
    Set-Content -Path $SettingsFile -Value ($now | ConvertTo-Json -Depth 12) -Encoding utf8NoBOM
    New-Picture $Gone '#405A5A'
    [KaleoCi.Walls]::Set($Gone, $Fit)
    Wait-Up $Gone | Out-Null
    Remove-Item $Gone
    # By then Windows may name it no more, as on a PC whose file went long ago.
    Watch-Named 'before Kaleo' 4000
    # Away from where the toast comes: the pointer on it keeps it open.
    Move-Pointer 5 5
}
function Start-WithQuestion {
    Set-FileGone
    $script:QuestionRun = Start-SceneDock
    $script:QuestionAt = Get-LogLength
    Send-SceneKey $Numbers.chill
    Wait-Until -TimeoutMs 15000 -What 'the question' -Condition { (Read-LogSince $script:QuestionAt) -match 'wallpapers: asks first' } | Out-Null
}
# The log has the question a moment before its toast is on screen.
function Wait-ToastOver {
    Wait-Until -TimeoutMs 10000 -What 'the toast on screen' -Condition { (Get-Toast) -ne [IntPtr]::Zero } | Out-Null
    Wait-Until -TimeoutMs 30000 -What 'the toast gone' -Condition { (Get-Toast) -eq [IntPtr]::Zero } | Out-Null
}
# The question came its second time and is left alone: once it is
# gone, $Scene doesn't bring it a third time.
function Assert-NoThird([long]$At, [string]$Scene) {
    Wait-ToastOver
    Send-SceneKey $Numbers[$Scene]
    Wait-Until -TimeoutMs 10000 -What "$Scene on" -Condition { (Read-Settings).scenes.on -eq $Scene } | Out-Null
    Watch-Named "$Scene on" 1500
    Assert ((Get-Questions $At) -eq 2) "it should come twice at most, it came $(Get-Questions $At) times"
    Assert ((Read-LogSince $At) -notmatch 'shown=Yes') "no Scene's should have come up"
}
function Get-Questions([long]$At) { [regex]::Matches((Read-LogSince $At), 'wallpapers: asks first').Count }

Record 'A picture whose file is gone: one question, once more after its time ran out, and nothing changes until it is answered' {
    Start-WithQuestion
    $run = $script:QuestionRun; $at = $script:QuestionAt
    Watch-Named 'the question is up' 2000
    $screen = Get-MonitorRect ([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock'))
    $bitmap = Get-ScreenBitmap $screen.Left $screen.Top ($screen.Right - $screen.Left) ($screen.Bottom - $screen.Top)
    $bitmap.Save((Join-Path $OutDir 'question.png'), [Drawing.Imaging.ImageFormat]::Png)
    $bitmap.Dispose()
    foreach ($scene in 'code', 'game') {
        Send-SceneKey $Numbers[$scene]
        Wait-Until -TimeoutMs 10000 -What "$scene on" -Condition { (Read-Settings).scenes.on -eq $scene } | Out-Null
        Watch-Named "$scene on" 1500
        $up = Get-Up
        Assert ($up -in $Gone, '(no picture)') "nothing should change before the answer, there is $up"
    }
    Assert ((Read-LogSince $at) -notmatch 'shown=Yes') "no Scene's should have come up"
    Assert ((Read-LogSince $at) -match 'toast: shown') 'the question should have been on screen'
    Assert (-not (Get-Owed)) 'there should be no journal'
    $asked = Get-Questions $at
    Assert ($asked -eq 1) "it should ask once, it asked $asked times"
    Assert ((Read-LogSince $at) -match 'wallpapers: asks first.*hint=Some') 'the way back should be in the same toast'
    Assert ((Read-LogSince $at) -match 'notifications: posted .*second=Some') 'both should be one toast of two parts'
    Assert ((Get-ToastsSince $at) -eq 1) "one toast for both, there were $(Get-ToastsSince $at)"
    # Two things to read take their time: 12 seconds at least.
    Wait-Until -TimeoutMs 30000 -What 'the toast gone by itself' -Condition { $null -ne (Get-ToastSeconds $at) } | Out-Null
    $seconds = Get-ToastSeconds $at
    Write-Host "  the toast with both was up for $seconds s"
    Assert ($seconds -ge 12) "two questions should stay for 12 s at least, they were up for $seconds s"
    # Its time ran out, which is no answer either.
    Send-SceneKey $Numbers.chill
    Wait-Until -TimeoutMs 15000 -What 'the question again' -Condition { (Get-Questions $at) -eq 2 } | Out-Null
    Assert-NoThird $at 'code'
    Stop-Dock $script:Dock $run.Process
}

# Go back says nothing about the wallpaper: the question isn't lost with it.
Record 'Go back leaves the question open: the next Scene asks again, once' {
    Start-WithQuestion
    $run = $script:QuestionRun; $at = $script:QuestionAt
    Send-ToastClick 'Go back'
    Wait-Until -TimeoutMs 10000 -What 'the Desktop, by Go back' -Condition { $now = Read-Settings; $null -ne $now -and $null -eq $now.scenes.on } | Out-Null
    Wait-Until -TimeoutMs 5000 -What 'the toast gone' -Condition { (Get-Toast) -eq [IntPtr]::Zero } | Out-Null
    Move-Pointer 5 5
    Assert ((Get-Questions $at) -eq 1) 'going back should ask nothing'
    Send-SceneKey $Numbers.code
    Wait-Until -TimeoutMs 15000 -What 'the question again' -Condition { (Get-Questions $at) -eq 2 } | Out-Null
    $script:names = @()
    Wait-Until -TimeoutMs 10000 -What 'its words' -Condition { $script:names = @(Get-ToastNames | ForEach-Object { $_.Current.Name }); $script:names -contains 'Keep mine' } | Out-Null
    Assert ($script:names -notcontains 'Go back') 'the way back should be said once'
    Assert-NoThird $at 'game'
    Stop-Dock $script:Dock $run.Process
}

Record 'Alt+0 leaves the question open (KD-225): the next Scene asks again, once' {
    Start-WithQuestion
    $run = $script:QuestionRun; $at = $script:QuestionAt
    Send-SceneKey 0
    Wait-Until -TimeoutMs 10000 -What 'the Desktop, by Alt+0' -Condition { $now = Read-Settings; $null -ne $now -and $null -eq $now.scenes.on } | Out-Null
    # While the first is still up it isn't a question without an answer.
    Wait-ToastOver
    Assert ((Get-Questions $at) -eq 1) 'Alt+0 should ask nothing'
    Send-SceneKey $Numbers.code
    Wait-Until -TimeoutMs 15000 -What 'the question again' -Condition { (Get-Questions $at) -eq 2 } | Out-Null
    Assert-NoThird $at 'game'
    Stop-Dock $script:Dock $run.Process
}

# Nor does turning the keys off. With them off a Scene starts another way;
# here the keys go back on over a restart, so that is covered as well.
Record 'Turn these keys off leaves the question open too, over a restart' {
    Start-WithQuestion
    $run = $script:QuestionRun; $at = $script:QuestionAt
    Send-ToastClick 'Turn these keys off'
    Wait-Until -TimeoutMs 10000 -What 'the Desktop, the keys off' -Condition { $now = Read-Settings; $null -ne $now -and $now.scenes.keys -eq $false -and $null -eq $now.scenes.on } | Out-Null
    Stop-Dock $script:Dock $run.Process
    Assert ((Get-Questions $at) -eq 1) 'turning the keys off should ask nothing'
    $now = Read-Settings
    $now.scenes.keys = $true
    Set-Content -Path $SettingsFile -Value ($now | ConvertTo-Json -Depth 12) -Encoding utf8NoBOM
    Move-Pointer 5 5
    $run = Start-SceneDock
    Assert ((Get-Questions $at) -eq 1) 'a start on the Desktop should ask nothing'
    Send-SceneKey $Numbers.code
    Wait-Until -TimeoutMs 15000 -What 'the question again' -Condition { (Get-Questions $at) -eq 2 } | Out-Null
    Assert-NoThird $at 'game'
    Stop-Dock $script:Dock $run.Process
}

# A Scene that comes by itself while a game has the screen (KD-211): its
# toast would run out behind the game, so the question waits for the next.
Record 'A Scene that comes under a full-screen app does not use the question up' {
    Set-FileGone
    $minute = [int][math]::Floor([datetime]::Now.TimeOfDay.TotalMinutes)
    $now = Read-Settings
    $scenes = $now.scenes.scenes
    $now.scenes.scenes = [pscustomobject]@{ chill = @{ quiet = $false; when = @{ kind = 'time'; from = ($minute + 1439) % 1440; to = ($minute + 60) % 1440 } } }
    Set-Content -Path $SettingsFile -Value ($now | ConvertTo-Json -Depth 12) -Encoding utf8NoBOM
    $full = Start-FullWindow
    try {
        $at = Get-LogLength
        $run = Start-SceneDock
        Wait-Until -TimeoutMs 30000 -What 'the question to wait' -Condition { (Read-LogSince $at) -match 'wallpapers: a full-screen app is in front; the question waits' } | Out-Null
        Assert (Test-FullWindowInFront $full) 'the full-screen window should keep the screen'
        Assert ((Get-Questions $at) -eq 0) 'nothing should be asked behind it'
        Wait-Until -TimeoutMs 15000 -What 'the Scenes'' keys given back to the full-screen app' -Condition { (Read-LogSince $at) -match 'scenes: Alt\+1 .*hold=false' } | Out-Null
        $closes = Get-LogLength
    } finally { Stop-FullWindow $full }
    # Kaleo has its keys back only once it knows that the app is gone. One
    # pressed before that isn't Kaleo's (red once in two, run 51997978748).
    Wait-Until -TimeoutMs 15000 -What 'the Scenes'' keys held again' -Condition { (Read-LogSince $closes) -match 'scenes: Alt\+1 .*hold=true' } | Out-Null
    [regex]::Matches([string](Read-LogSince $at), '(?m)^.*(?:a full-screen app opened or closed|scenes: Alt\+1 ).*$') | ForEach-Object { Write-Host "  $($_.Value.Trim())" }
    Send-SceneKey $Numbers.code
    Wait-Until -TimeoutMs 15000 -What 'the question with the next Scene' -Condition { (Get-Questions $at) -eq 1 } | Out-Null
    # That was its second time: it only waits in Settings now.
    Wait-ToastOver
    Send-SceneKey $Numbers.game
    Wait-Until -TimeoutMs 10000 -What 'game on' -Condition { (Read-Settings).scenes.on -eq 'game' } | Out-Null
    Watch-Named 'game on' 1500
    Assert ((Get-Questions $at) -eq 1) 'it should not come again after that'
    Stop-Dock $script:Dock $run.Process
    $now = Read-Settings
    $now.scenes.scenes = $scenes
    Set-Content -Path $SettingsFile -Value ($now | ConvertTo-Json -Depth 12) -Encoding utf8NoBOM
}

# Uninstall deletes the logs: they are kept, and looked at, before it.
Copy-Item (Join-Path $script:DataDir 'logs') (Join-Path $OutDir 'logs') -Recurse -Force
Record 'No quit had to be ended by the app itself' {
    $stalled = @(Get-ChildItem (Join-Path $OutDir 'logs') -File | Select-String -Pattern 'exit: stalled')
    Assert ($stalled.Count -eq 0) "a quit stalled: $($stalled | ForEach-Object { $_.Line.Trim() })"
}

Record 'Uninstall in a Scene: the user''s own picture is back' {
    Start-InScene | Out-Null
    $uninstaller = Join-Path (Split-Path $script:Dock) 'uninstall.exe'
    Start-Process -FilePath $uninstaller -ArgumentList '/S' -Wait
    # NSIS runs itself from a copy, so the first process ends at once.
    Wait-Until -TimeoutMs 60000 -What 'the program gone' -Condition { -not (Test-Path $script:Watchdog) } | Out-Null
    Wait-Up $Own 2000 | Out-Null
    Assert ([KaleoCi.Walls]::Position() -eq $Fit) "the position should be the user's own, Fit"
    Wait-Until -TimeoutMs 10000 -What 'the journal gone' -Condition { -not (Test-Path (Join-Path $script:DataDir 'wallpapers')) } | Out-Null
}

$results | Format-Table -AutoSize -Wrap | Out-String | Write-Host
if ($env:GITHUB_STEP_SUMMARY) {
    "### A Scene's wallpaper`n`n| Case | Result |`n|---|---|`n$(($results | ForEach-Object { "| $($_.Test) | $($_.Result) $($_.Detail) |" }) -join "`n")" | Out-File -Append $env:GITHUB_STEP_SUMMARY
}
$failed = @($results | Where-Object Result -eq 'FAIL')
$notJudged = @($results | Where-Object Result -eq 'NOT JUDGED')
if ($notJudged.Count) { Write-Host "::warning::NOT JUDGED, $($notJudged.Count) of $($results.Count) cases: $(($notJudged | ForEach-Object Test) -join '; ')" }
if ($failed.Count) { throw "$($failed.Count) of $($results.Count) cases failed: $(($failed | ForEach-Object Test) -join '; ')" }
Write-Host "$($results.Count - $notJudged.Count) of $($results.Count) cases passed$(if ($notJudged.Count) { ", $($notJudged.Count) NOT JUDGED: $(($notJudged | ForEach-Object Test) -join '; ')" })"
