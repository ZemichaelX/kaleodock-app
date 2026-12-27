# KD-471: whether Kaleo learns where the desktop's icons are, asked through the
# very code the app asks with (crates/core/examples/desktop_icons.rs). Without
# an answer every text of every widget gets a cover, on an empty desktop too,
# and nothing else tells of it: no answer is red here.
#
#   desktop-icons.ps1 -Asks <exe>              an answer is wanted
#   desktop-icons.ps1 -Asks <exe> -Refused     none is: the code as it was
#   desktop-icons.ps1 -Asks <exe> -Scale 125   the screen's scale set first, with
#                                              Explorer running (KD-591)
#
# And whether the room Kaleo reckons with for a name holds all its letters as
# Windows drew them, both lines of them, read off the picture (KD-591): what is
# outside it runs bare through the Island's and the widgets' words.
param(
    [Parameter(Mandatory)] [string]$Asks,
    [string]$Out = 'desktop-icons',
    [int]$Scale,
    [switch]$Refused
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/Win32.ps1"
Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing.Common, System.Drawing.Primitives, System.Runtime.InteropServices -TypeDefinition @'
public static class Letters {
    // The letters in a part of the picture: how many bright pixels, their
    // box, and how many of them are outside of the box that is given.
    public static int[] In(System.Drawing.Bitmap picture, int left, int top, int right, int bottom, int[] box) {
        int[] found = { 0, int.MaxValue, int.MaxValue, 0, 0, 0 };
        for (int y = System.Math.Max(0, top); y < System.Math.Min(bottom, picture.Height); y++) {
            for (int x = System.Math.Max(0, left); x < System.Math.Min(right, picture.Width); x++) {
                var at = picture.GetPixel(x, y);
                if (2 * at.R + 7 * at.G + at.B < 1400) { continue; }
                found[0]++;
                found[1] = System.Math.Min(found[1], x);
                found[2] = System.Math.Min(found[2], y);
                found[3] = System.Math.Max(found[3], x + 1);
                found[4] = System.Math.Max(found[4], y + 1);
                if (x < box[0] || y < box[1] || x >= box[2] || y >= box[3]) { found[5]++; }
            }
        }
        return found;
    }
}
'@
New-Item -ItemType Directory -Force $Out | Out-Null
$desktop = [Environment]::GetFolderPath('Desktop')
$files = 1..6 | ForEach-Object { Join-Path $desktop "Kaleo check, a file with a long name $_.txt" }
$files += 'K.txt', 'Fieldnote draft 80.txt', 'Invoice 35.txt' | ForEach-Object { Join-Path $desktop $_ }
$wrong = 0
$good = 0
$tag = if ($Scale) { "-$Scale" } else { '' }
try {
    if (-not $Refused) {
        # A plain dark wallpaper, so that only letters are bright under a picture.
        $plain = Join-Path $env:TEMP 'kaleo-plain.bmp'
        $bitmap = [Drawing.Bitmap]::new(64, 64)
        $paint = [Drawing.Graphics]::FromImage($bitmap)
        $paint.Clear([Drawing.Color]::FromArgb(16, 24, 40))
        $paint.Dispose()
        $bitmap.Save($plain, [Drawing.Imaging.ImageFormat]::Bmp)
        $bitmap.Dispose()
        $name = [Runtime.InteropServices.Marshal]::StringToHGlobalUni($plain)
        [void][KaleoCi.Native]::SpiSet(0x14, 0, $name, 3) # SPI_SETDESKWALLPAPER
        [Runtime.InteropServices.Marshal]::FreeHGlobal($name)
    }
    if ($Scale) {
        Set-DisplayScale $Scale
        Start-Sleep -Seconds 4
    }
    foreach ($file in $files) { [IO.File]::WriteAllText($file, '') }
    # Explorer draws them a moment later.
    Start-Sleep -Seconds 4
    # Its log may come on the error stream; its exit code is the verdict.
    $ErrorActionPreference = 'Continue'
    $said = & $Asks $(if ($Refused) { 'refused' } else { $desktop }) 2>&1 | ForEach-Object { "$_" }
    $code = $LASTEXITCODE
    $ErrorActionPreference = 'Stop'
    $said | Write-Host
    $said | Set-Content (Join-Path $Out $(if ($Refused) { 'refused.txt' } else { "answers$tag.txt" }))
    # The desktop with each place drawn round, and each name's own room in
    # yellow, to look at.
    if (-not $Refused) {
        (New-Object -ComObject Shell.Application).MinimizeAll()
        Start-Sleep -Seconds 2
        Add-Type -AssemblyName System.Windows.Forms, System.Drawing
        $screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds
        $picture = [Drawing.Bitmap]::new($screen.Width, $screen.Height)
        $draw = [Drawing.Graphics]::FromImage($picture)
        $draw.CopyFromScreen($screen.Location, [Drawing.Point]::Empty, $screen.Size)
        # Before anything is drawn on it: the letters of each name. They are
        # under a picture of 48 at 100 %, in the middle 74 of its cell; a
        # shortcut's arrow ends 2 below the picture, the letters begin 10 below.
        $boxes = @{}
        foreach ($what in 'name', 'picture') {
            $boxes[$what] = @($said -match "^$what -?\d" | ForEach-Object { , [int[]](-split $_)[1..4] })
        }
        $by = if ("$($said -match '^scale ')" -match 'screen=([\d.]+)') { [double]$Matches[1] } else { 0 }
        if ($Scale -and $by * 100 -ne $Scale) { $wrong++; Write-Host "FAIL  the screen is at $($by * 100) %, not at $Scale %, so nothing was judged" }
        $low = [Windows.Forms.Screen]::PrimaryScreen.WorkingArea.Bottom
        for ($n = 0; $n -lt $boxes.name.Count; $n++) {
            $box = $boxes.name[$n]
            $at = $boxes.picture[$n]
            $middle = $at[0] + 24 * $by
            $next = $boxes.picture | Where-Object { $_[0] -eq $at[0] -and $_[1] -gt $at[1] } | ForEach-Object { $_[1] } | Sort-Object | Select-Object -First 1
            $end = [Math]::Min($low, $(if ($next) { $next } else { $at[1] + 112 * $by }))
            $seen = [Letters]::In($picture, [int]($middle - 37 * $by), [int]($at[1] + 55 * $by), [int]($middle + 37 * $by), [int]$end, $box)
            if ($seen[0] -eq 0) { continue }
            $line = "a name's letters at $($seen[1..4] -join ' '), its room $($box -join ' ')"
            if ($seen[5] -gt 0) { $wrong++; Write-Host "FAIL  $line`: $($seen[5]) of $($seen[0]) pixels are outside" } else { $good++; Write-Host "PASS  $line" }
        }
        if ($good + $wrong -lt 9) { $wrong++; Write-Host "FAIL  only $($good + $wrong) names were seen, so this judged nothing" }
        foreach ($line in $said -match '^(place|name) -?\d') {
            $what, $left, $top, $right, $bottom = -split $line
            $left, $top, $right, $bottom = [int]$left, [int]$top, [int]$right, [int]$bottom
            $pen = [Drawing.Pen]::new($(if ($what -eq 'name') { [Drawing.Color]::Yellow } else { [Drawing.Color]::Red }), 2)
            $draw.DrawRectangle($pen, $left - $screen.Left, $top - $screen.Top, $right - $left, $bottom - $top)
        }
        $picture.Save((Join-Path (Resolve-Path $Out) "places$tag.png"), [Drawing.Imaging.ImageFormat]::Png)
        $draw.Dispose()
        $picture.Dispose()
        # Into the log too: the pictures can't always be fetched.
        $data = [Convert]::ToBase64String([IO.File]::ReadAllBytes((Join-Path (Resolve-Path $Out) "places$tag.png")))
        $count = [Math]::Ceiling($data.Length / 12000)
        for ($i = 0; $i -lt $count; $i++) {
            Write-Host "KALEO_SHOT desktop-icons-places$tag $($i + 1)/$count $($data.Substring($i * 12000, [Math]::Min(12000, $data.Length - $i * 12000)))"
        }
    }
}
finally {
    foreach ($file in $files) { [IO.File]::Delete($file) }
}
if ($code -ne 0) {
    Write-Host "::error::Desktop icons: $(@($said -match '^FAIL')[-1])"
    exit 1
}
if ($wrong) {
    Write-Host "::error::Desktop icons: $wrong name(s) have letters outside of the room Kaleo reckons with, $good have not (KD-591)"
    exit 1
}
Write-Host $(if ($Refused) { 'Desktop icons: 1 check passed, no answer from the code as it was' } else { "Desktop icons: $(@($said -match '^PASS').Count + $good) check(s) passed, 0 failed, 0 judged nothing" })
