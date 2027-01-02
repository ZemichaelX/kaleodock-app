# Throwaway: every picture of a folder into the log, as KALEO_SHOT lines.
param([Parameter(Mandatory)] [string]$Dir, [int]$Most = 1400)
Add-Type -AssemblyName System.Drawing
$codec = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object MimeType -eq 'image/jpeg'
$p = New-Object Drawing.Imaging.EncoderParameters 1; $p.Param[0] = New-Object Drawing.Imaging.EncoderParameter ([Drawing.Imaging.Encoder]::Quality), 72L
Get-ChildItem $Dir -Recurse -Include *.png, *.bmp, *.jpg | Sort-Object Name | ForEach-Object {
    $i = [Drawing.Image]::FromFile($_.FullName); $k = [Math]::Min(1, $Most / [Math]::Max($i.Width, $i.Height))
    $b = New-Object Drawing.Bitmap $i, ([Math]::Max(1, [int]($i.Width * $k))), ([Math]::Max(1, [int]($i.Height * $k))); $i.Dispose()
    $m = New-Object IO.MemoryStream; $b.Save($m, $codec, $p); $b.Dispose(); $d = [Convert]::ToBase64String($m.ToArray()); $size = 12000; $n = [Math]::Ceiling($d.Length / $size); $name = ($_.BaseName -replace '[^\w.-]', '_') + '.jpg'
    for ($c = 0; $c -lt $n; $c++) { Write-Host "KALEO_SHOT $name $($c + 1)/$n $($d.Substring($c * $size, [Math]::Min($size, $d.Length - $c * $size)))" }
}
