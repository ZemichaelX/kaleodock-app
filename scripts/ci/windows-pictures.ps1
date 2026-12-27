# KD-510: runs the app's tone rule over the pictures this Windows has, in
# place, and prints figures only. No picture leaves the machine, and none is
# written anywhere but in the runner's own temp folder.
#
#   ./scripts/ci/windows-pictures.ps1 -Counter windows_pictures.exe
#
# Never to land: it runs by hand on the branch lane-4/kd-510-windows-pictures.
param([Parameter(Mandatory)][string]$Counter)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$wide = 1920
$high = 1080

$os = Get-CimInstance Win32_OperatingSystem
Write-Host "SYSTEM $($os.Caption) $($os.Version) $env:PROCESSOR_ARCHITECTURE"

# The default is what the themes name, not a guess by the file's name.
foreach ($theme in Get-ChildItem "$env:windir\Resources\Themes" -Filter *.theme) {
    foreach ($line in Select-String -Path $theme.FullName -Pattern '^(Wallpaper|ImagesRootPath|Item\d+Path|Background)=') {
        Write-Host "THEME $($theme.Name) $($line.Line)"
    }
}
$user = Get-ItemProperty 'HKCU:\Control Panel\Desktop' -Name WallPaper -ErrorAction SilentlyContinue
Write-Host "SET NOW $($user.WallPaper)"

# Fill, as Windows does by default: the picture covers the screen, cut evenly.
function Save-Pixels([string]$file, [string]$to) {
    $read = [System.Drawing.Image]::FromFile($file)
    try {
        $scale = [math]::Max($wide / $read.Width, $high / $read.Height)
        $w = [int][math]::Ceiling($read.Width * $scale)
        $h = [int][math]::Ceiling($read.Height * $scale)
        $drawn = [System.Drawing.Bitmap]::new($wide, $high, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
        try {
            $on = [System.Drawing.Graphics]::FromImage($drawn)
            $on.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
            $on.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
            $on.DrawImage($read, [int](($wide - $w) / 2), [int](($high - $h) / 2), $w, $h)
            $on.Dispose()
            $all = [System.Drawing.Rectangle]::new(0, 0, $wide, $high)
            $held = $drawn.LockBits($all, [System.Drawing.Imaging.ImageLockMode]::ReadOnly, $drawn.PixelFormat)
            $bytes = [byte[]]::new($wide * $high * 4)
            [System.Runtime.InteropServices.Marshal]::Copy($held.Scan0, $bytes, 0, $bytes.Length)
            $drawn.UnlockBits($held)
            [System.IO.File]::WriteAllBytes($to, $bytes)
        } finally { $drawn.Dispose() }
        return "$($read.Width) x $($read.Height)"
    } finally { $read.Dispose() }
}

$web = "$env:windir\Web"
$found = @()
foreach ($folder in 'Wallpaper', '4K\Wallpaper') {
    $in = Join-Path $web $folder
    if (Test-Path $in) { $found += @(Get-ChildItem $in -Recurse -File | Where-Object Extension -In '.jpg', '.jpeg', '.png', '.bmp') }
    else { Write-Host "NOT THERE $in" }
}
# 4K holds one picture in many sizes, named img0_3840x2160.jpg: the widest
# 16:9 one stands for it.
$found = @($found | Where-Object { $_.FullName -notmatch '\\4K\\' -or $_.BaseName -match '_3840x2160$' })
Write-Host "PICTURES $($found.Count)"

$pixels = Join-Path ([System.IO.Path]::GetTempPath()) 'picture.bgra'
$unjudged = @()
foreach ($picture in $found) {
    $name = $picture.FullName.Substring($web.Length + 1).Replace('\', '/').Replace(' ', '_')
    try {
        $size = Save-Pixels $picture.FullName $pixels
        $sum = (Get-FileHash $picture.FullName -Algorithm SHA256).Hash.Substring(0, 12)
        Write-Host "PICTURE $name $size sha256 $sum"
        & $Counter "$name=$pixels"
        if ($LASTEXITCODE -ne 0) { throw "the counter ended with $LASTEXITCODE" }
    } catch {
        $unjudged += $name
        Write-Host "NOT JUDGED: ${name}: $($_.Exception.Message)"
    }
}
# A machine without pictures has shown nothing: red, not green.
if ($found.Count -eq 0) { $unjudged += 'every picture: this Windows has none' }
Write-Host "Windows' pictures: $($found.Count - $unjudged.Count) counted, $($unjudged.Count) judged nothing: $($unjudged -join ', ')"
if ($unjudged.Count) { exit 1 }
