# A test track for the Now playing widget: 3:34 of silence played through
# Windows' own MediaPlayer, so it shows in Windows' media session as
# "Low Tide Study" by Mara Ilse. Runs under Windows PowerShell 5.1, which
# can reach WinRT. Writes the player's state to $State every 300 ms until
# it is stopped.
param([Parameter(Mandatory)][string]$State)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$null = [Windows.Media.Playback.MediaPlayer, Windows.Media.Playback, ContentType = WindowsRuntime]
$null = [Windows.Media.Playback.MediaPlaybackItem, Windows.Media.Playback, ContentType = WindowsRuntime]
$null = [Windows.Media.Core.MediaSource, Windows.Media.Core, ContentType = WindowsRuntime]
$null = [Windows.Media.MediaPlaybackType, Windows.Media, ContentType = WindowsRuntime]

# 214 s of 8 kHz, 16-bit mono silence: all zero bytes.
$rate = 8000
$bytes = $rate * 2 * 214
$wav = Join-Path $env:TEMP 'kaleo-low-tide-study.wav'
$stream = [IO.File]::Create($wav)
$out = New-Object IO.BinaryWriter($stream)
$ascii = [Text.Encoding]::ASCII
$out.Write($ascii.GetBytes('RIFF')); $out.Write([int](36 + $bytes))
$out.Write($ascii.GetBytes('WAVEfmt ')); $out.Write([int]16); $out.Write([int16]1); $out.Write([int16]1)
$out.Write([int]$rate); $out.Write([int]($rate * 2)); $out.Write([int16]2); $out.Write([int16]16)
$out.Write($ascii.GetBytes('data')); $out.Write([int]$bytes)
$out.Write((New-Object byte[] $bytes))
$out.Close()

$item = [Windows.Media.Playback.MediaPlaybackItem]::new([Windows.Media.Core.MediaSource]::CreateFromUri([Uri]$wav))
$display = $item.GetDisplayProperties()
$display.Type = [Windows.Media.MediaPlaybackType]::Music
$display.MusicProperties.Title = 'Low Tide Study'
$display.MusicProperties.Artist = 'Mara Ilse'
$item.ApplyDisplayProperties($display)
$player = [Windows.Media.Playback.MediaPlayer]::new()
$player.CommandManager.IsEnabled = $true
$player.Source = $item
$player.Play()
while ($true) {
    Set-Content -Path $State -Value "$($player.PlaybackSession.PlaybackState)" -Encoding ascii
    Start-Sleep -Milliseconds 300
}
