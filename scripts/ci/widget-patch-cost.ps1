# KD-484: what the patches behind the widgets' texts cost while what the
# widgets show changes. With them each widget's page looks where its lines
# are again whenever a word in it has changed: the song's time each second,
# the system widgets every two. Under 1 % for all of Kaleo.
#
# The measurement build, twice over the same dark wallpaper with the Scene
# Night, the same widgets on the desktop, the clock with seconds in the dock
# and a song that plays: with Light picked by hand, where every text needs
# its help, and on Auto, where none does. Five minutes each, untouched.
#
# CPU of every process of Kaleo's, as in dock-behind-cost.ps1. What the
# pages' own threads used is exact (cycles), and the difference between the
# two rows is what the measuring and the drawing cost: it is also given as
# ms a second of one core, at the speed this one says it has. One run of
# each, so a small difference says nothing.
#
# A row that isn't what it says (no text with help in Light, one on Auto,
# no song, the widgets not there) is NOT JUDGED, never ok.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$BenchDir,
    [int]$Seconds = 300,
    [string]$OutDir = (Join-Path $env:RUNNER_TEMP 'widget-patch-cost')
)
. "$PSScriptRoot\Kaleo.ps1"
# With the Island as everybody has it, as measure.ps1.
Remove-Item Env:\KALEO_ISLAND -ErrorAction SilentlyContinue
. "$PSScriptRoot\Win32.ps1"
. "$PSScriptRoot\Memory.ps1"
. "$PSScriptRoot\CostMeter.ps1"
Add-Type -AssemblyName System.Drawing
Add-Type -Namespace KaleoCi -Name PatchCost -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfoW(uint action, uint param, string value, uint flags);
'@
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

$script:failures = [System.Collections.Generic.List[string]]::new()
$script:notJudged = [System.Collections.Generic.List[string]]::new()
function Assert([bool]$Condition, [string]$What) {
    if ($Condition) { Write-Host "  ok   $What" } else { Write-Host "  FAIL $What"; $script:failures.Add($What) }
}
function Write-NotJudged([string]$What) {
    Write-Host "  NOT JUDGED: $What"
    $script:notJudged.Add($What)
}

function Save-Screen([string]$Name) {
    $bitmap = Get-ScreenBitmap 0 0 ([KaleoCi.Native]::GetSystemMetrics(0)) ([KaleoCi.Native]::GetSystemMetrics(1))
    $file = Join-Path $OutDir "$Name.png"
    $bitmap.Save($file, [Drawing.Imaging.ImageFormat]::Png)
    $bitmap.Dispose()
    $data = [Convert]::ToBase64String([IO.File]::ReadAllBytes($file))
    $count = [Math]::Ceiling($data.Length / 12000)
    for ($i = 0; $i -lt $count; $i++) {
        Write-Host "KALEO_SHOT $Name $($i + 1)/$count $($data.Substring($i * 12000, [Math]::Min(12000, $data.Length - $i * 12000)))"
    }
}

# How much help each widget's texts have in $Tone, by the last word on it
# in $Log: "a widget's look in each tone", one line a widget.
function Get-Help([string]$Log, [string]$Tone) {
    $last = @{}
    foreach ($line in $Log -split "`r?`n") {
        if ($line -notmatch "a widget's look in each tone widget=(.*?) looks=(.*)$") { continue }
        $widget = $Matches[1]
        $its = [regex]::Matches($Matches[2], 'TextLook \{ tone: (\w+), guard: [^,]*, help: (\d+)')
        $help = @($its | Where-Object { -not $Tone -or $_.Groups[1].Value -eq $Tone } | ForEach-Object { [int]$_.Groups[2].Value })
        if ($help.Count) { $last[$widget] = ($help | Measure-Object -Minimum).Minimum }
    }
    return @($last.Values)
}

$rows = [System.Collections.Generic.List[object]]::new()
$settingsFile = Join-Path $script:DataDir 'settings.json'
$bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
$wasWallpaper = (Get-ItemProperty -Path 'HKCU:\Control Panel\Desktop' -Name WallPaper -ErrorAction SilentlyContinue).WallPaper
$personalize = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
$wasTransparency = (Get-ItemProperty -Path $personalize -Name EnableTransparency -ErrorAction SilentlyContinue).EnableTransparency
$wasWidth = [KaleoCi.Native]::GetSystemMetrics(0); $wasHeight = [KaleoCi.Native]::GetSystemMetrics(1)
$wasSettings = $null
$run = $null
$player = $null
$env:KALEO_LOG = 'debug'
# Glass on a runner without a graphics card, as dock-over-windows.ps1.
$env:KALEO_BLUR = 'off'
try {
    powercfg /change monitor-timeout-ac 0
    [void](Set-DisplayResolution 1920 1080)
    $dock = Install-Dock $Installer
    $run = Start-Dock $dock
    Wait-Until -What 'settings.json' -Condition { Test-Path $settingsFile } | Out-Null
    Stop-Dock $dock $run.Process
    $run = $null
    $wasSettings = Get-Content $settingsFile -Raw
    Set-ItemProperty -Path $personalize -Name EnableTransparency -Value 1 -Type DWord
    # A dark blue evening, as flat as a wallpaper can be: help everywhere.
    $paper = Join-Path $OutDir 'wallpaper.bmp'
    $bitmap = New-Object Drawing.Bitmap 64, 64
    $g = [Drawing.Graphics]::FromImage($bitmap)
    $g.Clear([Drawing.ColorTranslator]::FromHtml('#00173F'))
    $g.Dispose()
    $bitmap.Save($paper, [Drawing.Imaging.ImageFormat]::Bmp)
    $bitmap.Dispose()
    [void][KaleoCi.PatchCost]::SystemParametersInfoW(0x0014, 0, $paper, 3)

    $kinds = 'clock', 'analogClock', 'nowPlaying', 'cpu', 'memory', 'networkSpeed', 'gpu', 'uptime', 'diskSpace'
    $items = @(for ($nth = 0; $nth -lt $kinds.Count; $nth++) {
            [pscustomobject]@{ id = $nth + 1; kind = $kinds[$nth]; size = 'M'; x = 24 + 360 * ($nth % 3); y = 24 + 180 * [math]::Floor($nth / 3) }
        })
    $start = [Diagnostics.ProcessStartInfo]::new((Join-Path $BenchDir 'song-player.exe'))
    $start.ArgumentList.Add((Join-Path $OutDir 'player.txt'))
    $start.RedirectStandardInput = $true
    $start.UseShellExecute = $false
    $player = [Diagnostics.Process]::Start($start)

    foreach ($case in @{ Name = 'light'; Tone = 'light' }, @{ Name = 'auto'; Tone = 'auto' }) {
        $name = $case.Name
        Write-Host "== Night, $name"
        $settings = $wasSettings | ConvertFrom-Json
        $settings.dock | Add-Member -Force -NotePropertyName clockSeconds -NotePropertyValue $true
        $settings | Add-Member -Force -NotePropertyName glass -NotePropertyValue ([pscustomobject]@{ style = 'clear'; tone = $case.Tone })
        $settings | Add-Member -Force -NotePropertyName widgets -NotePropertyValue ([pscustomobject]@{ items = $items; dock = @() })
        $settings.scenes.on = 'night'
        Set-Content -Path $settingsFile -Value ($settings | ConvertTo-Json -Depth 12) -Encoding utf8NoBOM
        $at = Get-LogLength
        $run = Start-Dock $bench 'renderer-limit'
        # The runner's terminal lies over the widgets otherwise, and what is
        # covered doesn't draw.
        (New-Object -ComObject Shell.Application).MinimizeAll()
        Send-PointerTo 1500 500
        # A song long enough for all of it.
        foreach ($line in 'close', 'open', 'at 0 1800000', 'song 1') { $player.StandardInput.WriteLine($line) }
        $player.StandardInput.Flush()
        # The start and the Island's word about the song settle.
        Start-Sleep -Seconds 45
        Save-Screen "widget-cost-$name-a"
        $help = Get-Help ([string](Read-LogSince $at)) $(if ($name -eq 'light') { 'Light' } else { '' })
        $helped = @($help | Where-Object { $_ -gt 0 }).Count
        $element = [Windows.Automation.AutomationElement]
        $song = @($element::FromHandle([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock widgets')).FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.PropertyCondition]::new($element::NameProperty, 'Kaleo song 1'))).Count
        $right = $help.Count -ge $kinds.Count -and $song -gt 0 -and $(if ($name -eq 'light') { $helped -ge $kinds.Count - 1 } else { $helped -eq 0 })
        $row = Measure-While $run.Process.Id { Start-Sleep -Seconds $Seconds }
        Save-Screen "widget-cost-$name-b"
        $row | Add-Member -NotePropertyName Case -NotePropertyValue "Night, $name"
        $rows.Add($row)
        if (-not $right) { Write-NotJudged "Night, $name`: KD-484, lane 4, the next run of this job: the check itself: $($help.Count) widgets looked at, $helped of them with help, the song in $song" }
        if ($row.Ended) { Write-NotJudged "Night, $name`: KD-484, lane 4, the next run of this job: $($row.Ended) of Kaleo's processes ended meanwhile, so their CPU is missing" }
        if ($right -and -not $row.Ended) { Assert ($row.CpuPercent -lt 1) "Night, $name`: $($row.CpuPercent) % of the CPU over $($row.Seconds) s, under 1 %" }
        Stop-Dock $bench $run.Process
        $run = $null
        Start-Sleep -Seconds 2
    }
    $mhz = [double]((Get-CimInstance Win32_Processor | Select-Object -First 1).MaxClockSpeed)
    # Millions of cycles a second over MHz: seconds of one core.
    $ms = { param($Row, [string]$Of) [math]::Round(1000 * $Row.$Of / $Row.Seconds / $mhz, 2) }
    $table = @(
        '### What the patches behind the widgets'' texts cost while they change'
        ''
        "| Case | Seconds | CPU % | Wakes a second | Cycles (millions) | The pages' (millions) | The pages', ms a second at $mhz MHz |"
        '|---|---|---|---|---|---|---|'
        $rows | ForEach-Object { "| $($_.Case) | $($_.Seconds) | $($_.CpuPercent) | $($_.WakesPerSecond) | $($_.MegaCycles) | $($_.PageMegaCycles) | $(& $ms $_ 'PageMegaCycles') |" }
        ''
        "Light against Auto: the pages use $([math]::Round((& $ms $rows[0] 'PageMegaCycles') - (& $ms $rows[1] 'PageMegaCycles'), 2)) ms more each second, all of Kaleo $([math]::Round((& $ms $rows[0] 'MegaCycles') - (& $ms $rows[1] 'MegaCycles'), 2)) ms more."
    )
    $table | ForEach-Object { Write-Host $_ }
    if ($env:GITHUB_STEP_SUMMARY) { $table -join "`n" | Out-File -Append $env:GITHUB_STEP_SUMMARY }
    if (@($rows | Where-Object { $_.PageMegaCycles -le 0 }).Count) { Write-NotJudged 'the pages'' own part: KD-484, lane 4, the next run of this job: no thread is named as a page''s' }
} catch {
    Assert $false "the check itself: $($_.Exception.Message)"
} finally {
    Remove-Item Env:\KALEO_LOG, Env:\KALEO_BLUR -ErrorAction SilentlyContinue
    if ($run) { try { Stop-Dock $bench $run.Process } catch { Assert $false "the dock's end: $($_.Exception.Message)" } }
    Stop-LeftDocks
    if ($player -and -not $player.HasExited) {
        try { $player.StandardInput.WriteLine('quit') } catch { }
        if (-not $player.WaitForExit(3000)) { $player.Kill() }
    }
    if ($wasSettings) { Set-Content -Path $settingsFile -Value $wasSettings -Encoding utf8NoBOM }
    if ($null -eq $wasTransparency) { Remove-ItemProperty -Path $personalize -Name EnableTransparency -ErrorAction SilentlyContinue }
    else { Set-ItemProperty -Path $personalize -Name EnableTransparency -Value ([int]$wasTransparency) -Type DWord }
    [void][KaleoCi.PatchCost]::SystemParametersInfoW(0x0014, 0, "$wasWallpaper", 3)
    [void](Set-DisplayResolution $wasWidth $wasHeight)
}
Write-Host "$($script:failures.Count) failed, $($script:notJudged.Count) NOT JUDGED$(if ($script:notJudged.Count) { ": $($script:notJudged -join ' | ')" })"
if ($script:failures.Count -or $script:notJudged.Count) { exit 1 }
