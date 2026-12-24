# Scratch, never merged: does Windows refuse AdvanceSlideshow for a moment
# after a slideshow came on, with no Kaleo on the machine at all?
Add-Type -AssemblyName System.Drawing
$cs = Join-Path $PSScriptRoot 'Walls.cs'
Add-Type -Path $cs
$mine = Join-Path $env:RUNNER_TEMP 'my-pictures'
$slides = Join-Path $mine 'slides'
New-Item -ItemType Directory -Force -Path $slides | Out-Null
function New-Picture([string]$Path, [string]$Colour) {
    $bitmap = [Drawing.Bitmap]::new(640, 360)
    $drawing = [Drawing.Graphics]::FromImage($bitmap)
    $drawing.Clear([Drawing.ColorTranslator]::FromHtml($Colour))
    $drawing.Dispose()
    $bitmap.Save($Path, [Drawing.Imaging.ImageFormat]::Jpeg)
    $bitmap.Dispose()
}
$own = Join-Path $mine 'own.jpg'; New-Picture $own '#3A5A40'
$scene = Join-Path $mine 'scene.jpg'; New-Picture $scene '#5A3A52'
New-Picture (Join-Path $slides 'one.jpg') '#274060'
New-Picture (Join-Path $slides 'two.jpg') '#604027'

function Get-Up { $s = [KaleoCi.Walls]::Slides(); if ($s) { "slides $s" } else { [KaleoCi.Walls]::File() } }
function Wait-Up([string]$Wanted) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ($clock.ElapsedMilliseconds -lt 15000) { if ((Get-Up) -eq $Wanted) { return }; Start-Sleep -Milliseconds 20 }
    throw "no $Wanted, there is $(Get-Up)"
}
$rows = [System.Collections.Generic.List[object]]::new()
# Asks from the first moment the slideshow is named, until Windows takes it.
function Ask-Turn([string]$Kind, [int]$Round) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $was = [KaleoCi.Walls]::File()
    while (-not ($first = [KaleoCi.Walls]::File()) -or (Split-Path $first) -ne $slides) {
        if ($clock.ElapsedMilliseconds -ge 10000) { throw "no first picture: $first" }
        Start-Sleep -Milliseconds 5
    }
    $up = if ((Split-Path $was) -eq $slides) { 0 } else { $clock.ElapsedMilliseconds }
    $clock.Restart()
    $refused = 0; $why = ''; $taken = -1; $turned = -1
    while ($clock.ElapsedMilliseconds -lt 15000) {
        try { [KaleoCi.Walls]::NextSlide(); $taken = $clock.ElapsedMilliseconds; break }
        catch { $refused++; $why = '0x{0:X8}' -f $_.Exception.InnerException.HResult; Start-Sleep -Milliseconds 5 }
    }
    while ($clock.ElapsedMilliseconds -lt 20000) {
        $file = [KaleoCi.Walls]::File()
        if ($file -and $file -ne $first -and (Split-Path $file) -eq $slides) { $turned = $clock.ElapsedMilliseconds; break }
        Start-Sleep -Milliseconds 5
    }
    $rows.Add([pscustomobject]@{ Kind = $Kind; Up = $up; Refused = $refused; Taken = $taken; Turned = $turned })
    if ($refused -or $turned -lt 0) { Write-Host "$Kind $Round`: first '$first', refused $refused times ($why), taken after $taken ms, turned after $turned ms" }
}
foreach ($round in 1..60) {
    [KaleoCi.Walls]::Set($own, 3); Wait-Up $own
    [KaleoCi.Walls]::SetSlides($slides); Wait-Up "slides $slides"
    Ask-Turn 'once' $round
}
# As the case does it: three Scenes with the slideshow between them.
foreach ($round in 1..40) {
    foreach ($time in 1..3) {
        [KaleoCi.Walls]::Set($scene, 4); Wait-Up $scene
        [KaleoCi.Walls]::SetSlides($slides); Wait-Up "slides $slides"
    }
    Ask-Turn 'three' $round
}
# Another process puts it back and ends, as the watchdog's helper does.
$child = Join-Path $env:RUNNER_TEMP 'child.ps1'
Set-Content $child "Add-Type -Path '$cs'`n[KaleoCi.Walls]::SetSlides('$slides')"
foreach ($round in 1..60) {
    [KaleoCi.Walls]::Set($scene, 4); Wait-Up $scene
    $other = Start-Process pwsh -ArgumentList '-NoProfile', '-File', $child -PassThru -NoNewWindow
    Wait-Up "slides $slides"
    Ask-Turn 'other process' $round
    $other.WaitForExit()
}
$rows | Group-Object Kind | ForEach-Object {
    $late = @($_.Group | Where-Object Up)
    Write-Host "RESULT $($_.Name): the first picture was not up yet in $($late.Count), at most $(($_.Group.Up | Measure-Object -Maximum).Maximum) ms"
    $r = @($_.Group | Where-Object Refused); $never = @($_.Group | Where-Object { $_.Turned -lt 0 })
    Write-Host "RESULT $($_.Name): $($_.Count) rounds, refused at first in $($r.Count), longest until taken $(($_.Group.Taken | Measure-Object -Maximum).Maximum) ms, never turned $($never.Count)"
}
