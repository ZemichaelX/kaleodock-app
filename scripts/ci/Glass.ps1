# The dock on glass where there is no graphics card, for everything that
# measures memory or CPU (KD-611). Dot-source it after Kaleo.ps1.
#
# Without a graphics card Kaleo makes its surfaces solid, by itself. Then it
# reads nothing behind them and lays nothing behind a word, so what was
# measured on the runner was not what a buyer's PC does. KALEO_BLUR=off keeps
# the glass and leaves out Windows' blur alone, which nothing here can draw.
#
# What it still can't show: what the blur and a real card's surfaces cost.

function Use-Glass {
    $env:KALEO_BLUR = 'off'
    # Windows Server has transparency effects off for some accounts. It stays
    # on: the runner is thrown away.
    Set-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' -Name EnableTransparency -Value 1 -Type DWord
}

# Start-Dock, and the dock's own word that its surfaces are glass. Any other
# word, or none, is NOT JUDGED and ends the script: solid is no pass.
function Start-GlassDock([string]$Exe, [string]$Bench = '') {
    $since = Get-LogLength
    $run = Start-Dock $Exe $Bench
    $said = [regex]::Matches((Read-LogSince $since), 'transparency effects[^\r\n]*(surfaces (?:glass|solid))') | Select-Object -Last 1
    $surfaces = if ($said) { $said.Groups[1].Value } else { 'the log does not say what the surfaces are' }
    Write-Host "KALEO_SURFACES $(Split-Path $Exe -Leaf) $Bench | $surfaces"
    if ($surfaces -ne 'surfaces glass') {
        Stop-Dock $Exe $run.Process
        throw "NOT JUDGED, measured on glass alone: $surfaces"
    }
    return $run
}
