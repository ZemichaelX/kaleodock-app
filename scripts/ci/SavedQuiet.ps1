# What Windows says and has saved of Do Not Disturb, for a check that ran out
# of time. Dot-source this file, after Quiet.cs is loaded.

# This script's own read of Windows' profile, by its bytes if it is no name.
function Get-ReadNow {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    try { $said = [string][KaleoCi.Quiet]::Get() } catch { return "This script can't read Windows' profile either: $_" }
    if ($said -notmatch '^Microsoft\.QuietHoursProfile\.[A-Za-z0-9]+$') { $said = "$($said.Length) characters: $(($said.ToCharArray() | ForEach-Object { '{0:x4}' -f [int]$_ }) -join ' ')" }
    return "This script reads Windows' profile as $said ($($timer.ElapsedMilliseconds) ms)"
}
# What Windows saved, byte by byte: nobody documents its shape. While its
# object says garbage this is all Kaleo has to go by, and in run 51580033475
# there was no name in it that Kaleo could use.
function Show-SavedQuiet([string]$When) {
    $store = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\CloudStore\Store\DefaultAccount\Current\default$windows.data.donotdisturb.quiethourssettings'
    $keys = @(Get-ChildItem -LiteralPath $store -ErrorAction SilentlyContinue)
    if (-not $keys) { Write-Host "  saved ${When}: nothing" }
    foreach ($key in $keys) {
        $data = $key.GetValue('Data')
        $bytes = if ($data -is [byte[]]) { "$($data.Length) bytes: $([Convert]::ToHexString($data))" } else { 'no bytes' }
        Write-Host "  saved ${When}, in $($key.PSChildName): $bytes"
    }
}

# Both, and what the watchdog's log says of it. Whether Windows says garbage
# to everybody, or only to Kaleo.
function Show-Quiet {
    Write-Host "  $(Get-ReadNow)"
    Show-SavedQuiet 'at that moment'
    $log = Join-Path $script:DataDir 'logs\watchdog.log'
    if (Test-Path $log) {
        Select-String -Path $log -Pattern "a profile name that can't be read|what Windows saved" |
            Select-Object -Last 8 | ForEach-Object { Write-Host "  watchdog: $($_.Line)" }
    }
}
