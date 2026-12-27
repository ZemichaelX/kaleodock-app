# KD-471: whether Kaleo learns where the desktop's icons are, asked through the
# very code the app asks with (crates/core/examples/desktop_icons.rs). Without
# an answer every text of every widget gets a cover, on an empty desktop too,
# and nothing else tells of it: no answer is red here.
#
#   desktop-icons.ps1 -Asks <exe>              an answer is wanted
#   desktop-icons.ps1 -Asks <exe> -Refused     none is: the code as it was
param(
    [Parameter(Mandatory)] [string]$Asks,
    [string]$Out = 'desktop-icons',
    [switch]$Refused
)
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force $Out | Out-Null
$desktop = [Environment]::GetFolderPath('Desktop')
$files = 1..6 | ForEach-Object { Join-Path $desktop "Kaleo check, a file with a long name $_.txt" }
try {
    foreach ($file in $files) { [IO.File]::WriteAllText($file, '') }
    # Explorer draws them a moment later.
    Start-Sleep -Seconds 4
    # Its log may come on the error stream; its exit code is the verdict.
    $ErrorActionPreference = 'Continue'
    $said = & $Asks $(if ($Refused) { 'refused' } else { $desktop }) 2>&1 | ForEach-Object { "$_" }
    $code = $LASTEXITCODE
    $ErrorActionPreference = 'Stop'
    $said | Write-Host
    $said | Set-Content (Join-Path $Out $(if ($Refused) { 'refused.txt' } else { 'answers.txt' }))
    # The desktop with each place drawn round, to look at.
    if (-not $Refused) {
        (New-Object -ComObject Shell.Application).MinimizeAll()
        Start-Sleep -Seconds 2
        Add-Type -AssemblyName System.Windows.Forms, System.Drawing
        $screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds
        $picture = [Drawing.Bitmap]::new($screen.Width, $screen.Height)
        $draw = [Drawing.Graphics]::FromImage($picture)
        $draw.CopyFromScreen($screen.Location, [Drawing.Point]::Empty, $screen.Size)
        $pen = [Drawing.Pen]::new([Drawing.Color]::Red, 2)
        foreach ($line in $said -match '^place ') {
            $left, $top, $right, $bottom = -split ($line -replace '^place ') | ForEach-Object { [int]$_ }
            $draw.DrawRectangle($pen, $left - $screen.Left, $top - $screen.Top, $right - $left, $bottom - $top)
        }
        $picture.Save((Join-Path (Resolve-Path $Out) 'places.png'), [Drawing.Imaging.ImageFormat]::Png)
        $draw.Dispose()
        $picture.Dispose()
    }
}
finally {
    foreach ($file in $files) { [IO.File]::Delete($file) }
}
if ($code -ne 0) {
    Write-Host "::error::Desktop icons: $(@($said -match '^FAIL')[-1])"
    exit 1
}
Write-Host $(if ($Refused) { 'Desktop icons: 1 check passed, no answer from the code as it was' } else { "Desktop icons: $(@($said -match '^PASS').Count) check(s) passed, 0 failed, 0 judged nothing" })
