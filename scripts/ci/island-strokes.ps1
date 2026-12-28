# The song's title on the closed Island is drawn sharp (KD-617): after a
# start with a song already on, and after the song has changed. Its layer
# stood on a part of a screen pixel, and then the letters came out blended
# sideways: in 13 of 163 pictures at 125% right after a start, and at 100%
# after a change of song.
#
# It starts Kaleo -Starts times at one display scale, then changes the song
# -Changes times, and measures each title on the screen (Strokes.cs). On
# Windows' own pictures of 27 December the soft ones had 0.55 and 0.56 of
# their contrast in one step sideways and the sharp ones 0.76 to 0.82:
# under $Sharp is soft. One soft title is red. A title that couldn't be
# read is NOT JUDGED, and that is red too.
#
# Before it says anything it has to call drawn strokes sharp, and the same
# strokes half a pixel aside soft.
#
# For each start it also says whether the page's own font was there before
# the page drew anything one could see, by the browser's own times: a title
# drawn once in another font may keep that drawing's place. It asks only
# after the title is measured, through WebView2's debugging port, which this
# script opens on the test machine and the app never does. No answer, or two
# times too close together, is "can't say", and that is no verdict.
#
# The songs are made up, so their names and pictures may stand in this log
# (KALEO_SHOT): the first sharp title and up to four soft ones.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$BenchDir,
    [Parameter(Mandatory)] [string]$OutDir,
    [int]$Scale = 125,
    [int]$Starts = 40,
    [int]$Changes = 24
)
$ErrorActionPreference = 'Stop'
. $PSScriptRoot/Kaleo.ps1
. $PSScriptRoot/Win32.ps1
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing
Add-Type -Path (Join-Path $PSScriptRoot 'Strokes.cs')
Add-Type -Namespace KaleoCi -Name Desk617 -MemberDefinition '[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfoW(uint action, uint param, string value, uint flags);'
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

$Sharp = 0.66
$drawn = [KaleoCi.Strokes]::Drawn($false)
$aside = [KaleoCi.Strokes]::Drawn($true)
Write-Host ('The check on its own strokes: sharp {0:n2}, half a pixel aside {1:n2}' -f $drawn[1], $aside[1])
if ($drawn[1] -lt $Sharp -or $aside[1] -ge $Sharp) { throw 'NOT JUDGED: the check cannot tell a sharp stroke from a soft one' }

$Uia = [Windows.Automation.AutomationElement]
$raw = [Windows.Automation.CacheRequest]::new()
$raw.TreeFilter = [Windows.Automation.Automation]::RawViewCondition
$measures = [Collections.Generic.List[object]]::new()
$soft = 0
$shownSharp = $false

function Write-Shot([string]$Name, [Drawing.Bitmap]$Bitmap) {
    $stream = New-Object IO.MemoryStream
    $Bitmap.Save($stream, [Drawing.Imaging.ImageFormat]::Png)
    $data = [Convert]::ToBase64String($stream.ToArray())
    $count = [Math]::Ceiling($data.Length / 12000)
    for ($i = 0; $i -lt $count; $i++) {
        Write-Host "KALEO_SHOT $Name $($i + 1)/$count $($data.Substring($i * 12000, [Math]::Min(12000, $data.Length - $i * 12000)))"
    }
}

# Where the Island's title with this song is on the screen, or nothing.
function Find-Title([int]$Song) {
    $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock Island')
    if ($hwnd -eq [IntPtr]::Zero -or -not [KaleoCi.Native]::IsWindowVisible($hwnd)) { return $null }
    try {
        $scope = $raw.Activate()
        try { $all = $Uia::FromHandle($hwnd).FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.PropertyCondition]::new($Uia::NameProperty, "Kaleo song $Song")) } finally { $scope.Dispose() }
        # The words themselves, not a box round them that has their name.
        $best = $null
        foreach ($text in $all) {
            $box = $text.Current.BoundingRectangle
            if ($box.IsEmpty -or $box.Width -lt 20 -or $box.Height -lt 8) { continue }
            if (-not $best -or $box.Width * $box.Height -lt $best.Width * $best.Height) { $best = $box }
        }
        return $best
    } catch { Write-Host "  the Island couldn't be read: $_" }
    return $null
}

function Get-Bytes([Drawing.Bitmap]$Bitmap) {
    $whole = New-Object Drawing.Rectangle 0, 0, $Bitmap.Width, $Bitmap.Height
    $held = $Bitmap.LockBits($whole, [Drawing.Imaging.ImageLockMode]::ReadOnly, [Drawing.Imaging.PixelFormat]::Format32bppArgb)
    try {
        $bytes = New-Object byte[] ($held.Stride * $held.Height)
        [Runtime.InteropServices.Marshal]::Copy($held.Scan0, $bytes, 0, $bytes.Length)
        return [pscustomobject]@{ Bytes = $bytes; Stride = $held.Stride }
    } finally { $Bitmap.UnlockBits($held) }
}

$Port = 9617
$FontAsk = @'
(() => {
  const fonts = performance.getEntriesByType("resource").filter((each) => /funnel-sans[^/]*\.woff2/.test(each.name));
  const paint = performance.getEntriesByName("first-contentful-paint")[0];
  return JSON.stringify({ font: fonts.length ? Math.max(...fonts.map((each) => each.responseEnd)) : 0, paint: paint ? paint.startTime : 0 });
})()
'@
# Whether the font was there before the page's first drawing, in words.
function Get-FontWords {
    $socket = $null
    try {
        $pages = Invoke-RestMethod "http://127.0.0.1:$Port/json" -TimeoutSec 5
        $page = $pages | Where-Object { $_.type -eq 'page' -and ($_.title -like '*Island*' -or $_.url -like '*island*') } | Select-Object -First 1
        if (-not $page) { return "can't say (the Island's page isn't in the browser's list)" }
        $socket = [Net.WebSockets.ClientWebSocket]::new()
        $stop = [Threading.CancellationTokenSource]::new(5000)
        [void]$socket.ConnectAsync([Uri]$page.webSocketDebuggerUrl, $stop.Token).GetAwaiter().GetResult()
        $ask = @{ id = 1; method = 'Runtime.evaluate'; params = @{ expression = $FontAsk; returnByValue = $true } } | ConvertTo-Json -Compress -Depth 5
        [void]$socket.SendAsync([ArraySegment[byte]]::new([Text.Encoding]::UTF8.GetBytes($ask)), 'Text', $true, $stop.Token).GetAwaiter().GetResult()
        $room = New-Object byte[] 65536
        $got = $socket.ReceiveAsync([ArraySegment[byte]]::new($room), $stop.Token).GetAwaiter().GetResult()
        $times = ([Text.Encoding]::UTF8.GetString($room, 0, $got.Count) | ConvertFrom-Json).result.result.value | ConvertFrom-Json
        $said = 'font {0:n0} ms, first drawing {1:n0} ms' -f $times.font, $times.paint
        if (-not $times.font -or -not $times.paint -or [Math]::Abs($times.font - $times.paint) -lt 20) { return "can't say ($said)" }
        if ($times.font -lt $times.paint) { return "there before ($said)" } else { return "came after ($said)" }
    } catch { return "can't say ($($_.Exception.Message))" } finally { if ($socket) { $socket.Dispose() } }
}

# Waits until the title stands still (two pictures 400 ms apart are the
# same), then measures it.
function Measure-Title([string]$Case, [int]$Song) {
    $box = $null
    $limit = [DateTime]::UtcNow.AddSeconds(20)
    $before = ''
    $bitmap = $null
    while ([DateTime]::UtcNow -lt $limit) {
        $box = Find-Title $Song
        if ($box) {
            $bitmap = Get-ScreenBitmap ([int][Math]::Floor($box.Left)) ([int][Math]::Floor($box.Top)) ([int][Math]::Ceiling($box.Width)) ([int][Math]::Ceiling($box.Height))
            $picture = Get-Bytes $bitmap
            $now = [Convert]::ToBase64String($picture.Bytes)
            if ($now -eq $before) { break }
            $before = $now
            $bitmap.Dispose()
            $bitmap = $null
        }
        Start-Sleep -Milliseconds 400
    }
    if (-not $bitmap) {
        $why = if ($before) { 'its title never stood still' } else { 'its title was not on the screen for 20 s' }
        $script:measures.Add([pscustomobject]@{ Case = $Case; Verdict = 'NOT JUDGED'; Why = $why })
        Write-Host "  NOT JUDGED $Case`: $why"
        return
    }
    try {
        $read = [KaleoCi.Strokes]::Read($picture.Bytes, $bitmap.Width, $bitmap.Height, $picture.Stride)
        # Flat lines are sharp whatever the layer stands on. Where they
        # aren't either, something else lies over the title.
        $verdict = if ($read[0] -lt 60 -or $read[2] -lt 0.8) { 'NOT JUDGED' } elseif ($read[1] -lt $Sharp) { 'FAIL' } else { 'PASS' }
        $why = 'sideways {0:n2}, downwards {1:n2}, share over 0.7 {2:n2}, ink {3:n0}, title at {4:n0},{5:n0} {6:n0} x {7:n0}' -f $read[1], $read[2], $read[3], $read[0], $box.Left, $box.Top, $box.Width, $box.Height
        $script:measures.Add([pscustomobject]@{ Case = $Case; Verdict = $verdict; Why = $why })
        Write-Host "  $verdict $Case`: $why"
        $name = $Case -replace '[^\w]+', '-'
        if ($verdict -eq 'PASS' -and -not $script:shownSharp) { $script:shownSharp = $true; Write-Shot "$Scale-sharp-$name" $bitmap }
        if ($verdict -ne 'PASS' -and $script:soft -lt 4) { $script:soft++; Write-Shot "$Scale-soft-$name" $bitmap }
    } finally { $bitmap.Dispose() }
}

$wallpaper = Join-Path $OutDir 'flat.bmp'
$flat = New-Object Drawing.Bitmap 1920, 1080
$paint = [Drawing.Graphics]::FromImage($flat)
$paint.Clear([Drawing.ColorTranslator]::FromHtml('#D8D2C4'))
$paint.Dispose()
$flat.Save($wallpaper, [Drawing.Imaging.ImageFormat]::Bmp)
$flat.Dispose()
[void][KaleoCi.Desk617]::SystemParametersInfoW(0x0014, 0, $wallpaper, 3) # SPI_SETDESKWALLPAPER

$dock = Install-Dock $Installer
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=$Port"
Set-DisplayScale $Scale
Start-Sleep -Seconds 3
$run = $null
$player = $null
try {
    # The very first start has its own welcome, so it isn't measured.
    $run = Start-Dock $dock
    Start-Sleep -Seconds 3
    Stop-Dock $dock $run.Process
    (New-Object -ComObject Shell.Application).MinimizeAll()
    Send-PointerTo ([int]([KaleoCi.Native]::GetSystemMetrics(0) / 2)) ([int]([KaleoCi.Native]::GetSystemMetrics(1) / 2))

    $start = [Diagnostics.ProcessStartInfo]::new((Join-Path $BenchDir 'song-player.exe'))
    $start.ArgumentList.Add((Join-Path $OutDir 'player.txt'))
    $start.RedirectStandardInput = $true
    $start.UseShellExecute = $false
    $player = [Diagnostics.Process]::Start($start)
    Start-Sleep -Seconds 2
    foreach ($line in 'open', 'at 0 3000000', 'song 7') { $player.StandardInput.WriteLine($line) }
    $player.StandardInput.Flush()
    Start-Sleep -Seconds 2

    Write-Host "== $Starts starts at $Scale%, song 7 on all the while"
    foreach ($time in 1..$Starts) {
        $run = Start-Dock $dock
        Measure-Title "start $time" 7
        $font = Get-FontWords
        $measures[$measures.Count - 1] | Add-Member -NotePropertyName Font -NotePropertyValue $font
        Write-Host "    the page's font: $font"
        if ($time -lt $Starts) { Stop-Dock $dock $run.Process }
    }
    Write-Host "== $Changes changes of song at $Scale%"
    # One, two and three digits in turn, so the title's width differs each time.
    foreach ($time in 1..$Changes) {
        $song = switch ($time % 3) { 1 { 100 + $time } 2 { 40 + $time } default { [int](1 + ($time / 3 + 6) % 9) } }
        $player.StandardInput.WriteLine("song $song")
        $player.StandardInput.Flush()
        Measure-Title "change $time to song $song" $song
    }
    Stop-Dock $dock $run.Process
} finally {
    if ($player -and -not $player.HasExited) {
        try { $player.StandardInput.WriteLine('quit'); $player.StandardInput.Flush() } catch { }
        if (-not $player.WaitForExit(3000)) { $player.Kill() }
    }
    if ($run -and -not $run.Process.HasExited) { try { Stop-Dock $dock $run.Process } catch { Write-Host "$_" } }
    Start-Process -FilePath (Join-Path (Split-Path $dock) 'uninstall.exe') -ArgumentList '/S' -Wait
}

# Only the starts whose title was judged can say anything about the font.
foreach ($kind in 'there before', 'came after', "can't say") {
    $of = @($measures | Where-Object { $_.Font -and $_.Font.StartsWith($kind) })
    Write-Host "The page's font $kind`: $($of.Count) start(s), of them $(@($of | Where-Object { $_.Verdict -eq 'FAIL' }).Count) soft, $(@($of | Where-Object { $_.Verdict -eq 'PASS' }).Count) sharp"
}
$bad = 0
foreach ($part in 'start', 'change') {
    $of = @($measures | Where-Object { $_.Case -like "$part *" })
    $counts = foreach ($verdict in 'PASS', 'FAIL', 'NOT JUDGED') { @($of | Where-Object { $_.Verdict -eq $verdict }).Count }
    $wanted = if ($part -eq 'start') { $Starts } else { $Changes }
    Write-Host "Island strokes at $Scale%, each $part`: $($counts[0]) sharp, $($counts[1]) soft, $($counts[2]) NOT JUDGED, $wanted wanted"
    $bad += $counts[1] + $counts[2] + ($wanted - $of.Count)
}
if ($bad) { throw "Island strokes at $Scale%: $bad title(s) soft or not judged" }
