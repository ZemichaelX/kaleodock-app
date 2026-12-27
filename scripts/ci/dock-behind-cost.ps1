# KD-479: what the soft patches behind the dock's texts cost while a window
# is behind the dock. Windows tells nobody that a page scrolled, so the dock
# looks once a second whether the user did anything there, and every five
# seconds once nobody has for a minute; only after input it reads the screen
# again. "No idle cost while nothing moves", and under 1 % for all of Kaleo.
#
# The measurement build, twice from the same settings: as it ships, and with
# `no-patches`, which has neither the patches nor that look. A dark window
# full of words is behind the dock, Hide on Always, the pointer at rest on
# the screen's edge so that the dock stays. Of each:
#
# - ten minutes in which nothing is touched: no colours are read at all, and
#   the CPU is under 1 %;
# - a minute of typing at five keys a second in a field that is right behind
#   the dock, whose lines move up as they fill: the CPU is under 1 %, and how
#   often the colours were read and how long that took.
#
# CPU of every process of Kaleo's, the watchdog and WebView2's with it, as a
# share of all cores (as in measure.ps1). Wakes and cycles are exact, where
# Windows charges CPU time in ticks of 15.6 ms. One run of each, so a small
# difference between two rows says nothing; both rows are in the log.
#
# A row that isn't what it says (no window behind the dock, no patches in
# the first, the display off) is NOT JUDGED, never ok.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$BenchDir,
    [int]$IdleSeconds = 600,
    [int]$TypeSeconds = 60,
    [string]$OutDir = (Join-Path $env:RUNNER_TEMP 'dock-behind-cost')
)
. "$PSScriptRoot\Kaleo.ps1"
# With the Island as everybody has it, as measure.ps1.
Remove-Item Env:\KALEO_ISLAND -ErrorAction SilentlyContinue
. "$PSScriptRoot\Win32.ps1"
. "$PSScriptRoot\Memory.ps1"
Add-Type -AssemblyName System.Drawing
Add-Type -Path (Join-Path $PSScriptRoot 'Wakes.cs')
Add-Type -Namespace KaleoCi -Name CostKeys -MemberDefinition @'
[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, System.UIntPtr extra);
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

# What Kaleo's processes used while $Work ran.
function Measure-While([int]$RootId, [scriptblock]$Work) {
    $tree = @(Get-DockProcessTree $RootId)
    $pids = [int[]]@($tree | ForEach-Object { [int]$_.ProcessId })
    $used = {
        $sum = @{}
        foreach ($id in $pids) {
            $proc = Get-Process -Id $id -ErrorAction SilentlyContinue
            if ($proc) { $sum[$id] = $proc.TotalProcessorTime.TotalMilliseconds }
        }
        $sum
    }
    $at = Get-LogLength
    $before = & $used
    $script:watched = $pids
    $script:midway = $null
    $threads0 = [KaleoCi.Wakes]::Take($pids)
    $clock = [Diagnostics.Stopwatch]::StartNew()
    & $Work
    $elapsed = $clock.Elapsed.TotalMilliseconds
    $threads = [KaleoCi.Wakes]::Since($threads0, $pids)
    $late = if ($script:midway) { [KaleoCi.Wakes]::Since($script:midway, $pids) }
    $after = & $used
    $cpu = 0.0
    foreach ($id in $after.Keys) { $cpu += $after[$id] - ($before[$id] ?? 0) }
    $ended = @($pids | Where-Object { -not $after.ContainsKey($_) }).Count
    $reads = @([regex]::Matches([string](Read-LogSince $at), "read the colours behind its texts again.*?\bms=([\d.]+)") | ForEach-Object { [double]$_.Groups[1].Value })
    $own = @($threads | Where-Object Pid -eq $RootId)
    return [pscustomobject]@{
        Seconds = [math]::Round($elapsed / 1000, 1)
        CpuPercent = [math]::Round(100 * $cpu / ($elapsed * [Environment]::ProcessorCount), 3)
        WakesPerSecond = [math]::Round((($threads | Measure-Object Wakes -Sum).Sum ?? 0) / ($elapsed / 1000), 1)
        # Of the second half alone: what only follows the start is over by then.
        LateWakes = if ($late) { [math]::Round((($late | Measure-Object Wakes -Sum).Sum ?? 0) / ($elapsed / 2000), 1) }
        # Which threads they were, the most awake first.
        Woke = @($threads | Sort-Object Wakes -Descending | Select-Object -First 8 | ForEach-Object {
                $of = if ($_.Pid -eq $RootId) { 'Kaleo' } else { "web $($_.Pid)" }
                "$of, $(if ($_.Name) { $_.Name } else { "thread $($_.Tid)" }): $([math]::Round($_.Wakes / ($elapsed / 1000), 2))" })
        MegaCycles = [math]::Round((($threads | Measure-Object MegaCycles -Sum).Sum ?? 0), 1)
        OwnMegaCycles = [math]::Round((($own | Measure-Object MegaCycles -Sum).Sum ?? 0), 1)
        Reads = $reads.Count
        ReadMs = if ($reads.Count) { [math]::Round(($reads | Measure-Object -Average).Average, 1) } else { 0 }
        SlowestMs = if ($reads.Count) { [math]::Round(($reads | Measure-Object -Maximum).Maximum, 1) } else { 0 }
        Ended = $ended
    }
}

# Words of five letters at five keys a second, a new line after sixty.
function Send-Typing([int]$Seconds) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    for ($n = 0; $clock.Elapsed.TotalSeconds -lt $Seconds; $n++) {
        $key = if ($n % 60 -eq 59) { 0x0D } elseif ($n % 6 -eq 5) { 0x20 } else { 0x41 + ($n * 7) % 26 }
        [KaleoCi.CostKeys]::keybd_event([byte]$key, 0, 0, [UIntPtr]::Zero)
        [KaleoCi.CostKeys]::keybd_event([byte]$key, 0, 2, [UIntPtr]::Zero)
        $next = ($n + 1) * 200 - $clock.ElapsedMilliseconds
        if ($next -gt 0) { Start-Sleep -Milliseconds $next }
    }
}

function Save-Dock([string]$Name) {
    $width = [KaleoCi.Native]::GetSystemMetrics(0); $height = [KaleoCi.Native]::GetSystemMetrics(1)
    $bitmap = Get-ScreenBitmap 0 ($height - 140) $width 140
    $file = Join-Path $OutDir "$Name.png"
    $bitmap.Save($file, [Drawing.Imaging.ImageFormat]::Png)
    $bitmap.Dispose()
    $data = [Convert]::ToBase64String([IO.File]::ReadAllBytes($file))
    $count = [Math]::Ceiling($data.Length / 12000)
    for ($i = 0; $i -lt $count; $i++) {
        Write-Host "KALEO_SHOT $Name $($i + 1)/$count $($data.Substring($i * 12000, [Math]::Min(12000, $data.Length - $i * 12000)))"
    }
}

$rows = [System.Collections.Generic.List[object]]::new()
$settingsFile = Join-Path $script:DataDir 'settings.json'
$bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
$wasWallpaper = (Get-ItemProperty -Path 'HKCU:\Control Panel\Desktop' -Name WallPaper -ErrorAction SilentlyContinue).WallPaper
$personalize = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
$wasTransparency = (Get-ItemProperty -Path $personalize -Name EnableTransparency -ErrorAction SilentlyContinue).EnableTransparency
$wasSettings = $null
$run = $null
$window = $null
$env:KALEO_LOG = 'debug'
# Glass on a runner without a graphics card, as dock-over-windows.ps1.
$env:KALEO_BLUR = 'off'
try {
    # The display never goes off meanwhile: with it off the dock doesn't look.
    powercfg /change monitor-timeout-ac 0
    $dock = Install-Dock $Installer
    $run = Start-Dock $dock
    Wait-Until -What 'settings.json' -Condition { Test-Path $settingsFile } | Out-Null
    Stop-Dock $dock $run.Process
    $run = $null
    $wasSettings = Get-Content $settingsFile -Raw
    $settings = $wasSettings | ConvertFrom-Json
    $settings.dock | Add-Member -NotePropertyName hide -NotePropertyValue 'always' -Force
    $settings | Add-Member -NotePropertyName glass -NotePropertyValue ([pscustomobject]@{ style = 'clear'; tone = 'auto' }) -Force
    Set-Content -Path $settingsFile -Value ($settings | ConvertTo-Json -Depth 12) -Encoding utf8NoBOM
    Set-ItemProperty -Path $personalize -Name EnableTransparency -Value 1 -Type DWord
    $paper = Join-Path $OutDir 'wallpaper.bmp'
    $bitmap = New-Object Drawing.Bitmap 64, 64
    $g = [Drawing.Graphics]::FromImage($bitmap)
    $g.Clear([Drawing.ColorTranslator]::FromHtml('#F2F0EA'))
    $g.Dispose()
    $bitmap.Save($paper, [Drawing.Imaging.ImageFormat]::Bmp)
    $bitmap.Dispose()
    [void][KaleoCi.CostKeys]::SystemParametersInfoW(0x0014, 0, $paper, 3)

    foreach ($case in @{ Name = 'with'; Bench = 'renderer-limit' }, @{ Name = 'without'; Bench = 'renderer-limit,no-patches' }) {
        $name = $case.Name
        Write-Host "== $name the patches"
        $arguments = @('-NoProfile', '-File', (Join-Path $PSScriptRoot 'ColourWindow.ps1'), '-Color', '#18181C', '-Ink', '#ECECF0', '-Typed')
        $window = Start-Process pwsh -PassThru -WindowStyle Hidden -ArgumentList $arguments
        Wait-Until -TimeoutMs 20000 -What 'the window' -Condition { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI window') -ne [IntPtr]::Zero } | Out-Null
        $at = Get-LogLength
        $run = Start-Dock $bench $case.Bench
        Start-Sleep -Seconds 5
        # A click in the field, high enough to be clear of the dock.
        $width = [KaleoCi.Native]::GetSystemMetrics(0); $height = [KaleoCi.Native]::GetSystemMetrics(1)
        Send-Click ([int]($width / 2)) ($height - 190)
        Send-PointerTo ([int]($width / 2)) ($height - 1)
        # The caret at the end again, in the line right behind the dock.
        foreach ($key in @(0x11, 0), @(0x23, 1), @(0x23, 3), @(0x11, 2)) { [KaleoCi.CostKeys]::keybd_event([byte]$key[0], 0, $key[1], [UIntPtr]::Zero) }
        # The dock comes in and start-up settles.
        Start-Sleep -Seconds 45
        Save-Dock "cost-$name-a-untouched"
        $log = [string](Read-LogSince $at)
        $said = [regex]::Matches($log, "glass: behind the dock's texts.*?strengths=\[([\d, ]*)\]")
        $strong = @(if ($said.Count) { $said[$said.Count - 1].Groups[1].Value -split ',\s*' | Where-Object { [int]$_ -gt 0 } }).Count
        $over = $log -match 'another window is behind it' -or $log -match 'read what is behind it before it comes in.*?window=true'
        $right = $over -and (($name -eq 'with') -eq ($strong -gt 0))
        if (-not $right) { Write-NotJudged "$name the patches: KD-479, lane 2, the next run of this job: the check itself: a window behind the dock $over, $strong texts with a patch" }
        $idle = Measure-While $run.Process.Id {
            Start-Sleep -Seconds ([int]($IdleSeconds / 2))
            $script:midway = [KaleoCi.Wakes]::Take($script:watched)
            Start-Sleep -Seconds ($IdleSeconds - [int]($IdleSeconds / 2))
        }
        $typed = Measure-While $run.Process.Id { Send-Typing $TypeSeconds }
        Save-Dock "cost-$name-b-typed"
        foreach ($row in @{ What = 'untouched'; Row = $idle }, @{ What = 'typing'; Row = $typed }) {
            $one = $row.Row
            $one | Add-Member -NotePropertyName Case -NotePropertyValue "$($row.What), $name"
            $rows.Add($one)
            Write-Host "  $($one.Case): $($one.WakesPerSecond) wakes a second$(if ($null -ne $one.LateWakes) { ", $($one.LateWakes) in the second half" }), most of them by"
            $one.Woke | ForEach-Object { Write-Host "    $_" }
            if ($one.Ended) { Write-NotJudged "$($one.Case): KD-479, lane 2, the next run of this job: $($one.Ended) of Kaleo's processes ended meanwhile, so their CPU is missing" }
            Assert ($one.CpuPercent -lt 1) "$($one.Case): $($one.CpuPercent) % of the CPU over $($one.Seconds) s, under 1 %"
        }
        Assert ($idle.Reads -eq 0) "untouched, $name`: the colours are never read ($($idle.Reads) times)"
        if ($name -eq 'with') { Assert ($typed.Reads -gt 0 -and $typed.Reads -le $TypeSeconds + 1) "typing: the colours follow, once a second at most ($($typed.Reads) times in $($typed.Seconds) s, $($typed.ReadMs) ms on average, $($typed.SlowestMs) ms the slowest)" }
        else { Assert ($typed.Reads -eq 0) "typing, without: the switch is off ($($typed.Reads) reads)" }
        Send-PointerTo 100 60
        Stop-Dock $bench $run.Process
        $run = $null
        $window | Stop-Process -Force
        $window = $null
        Start-Sleep -Seconds 2
    }
    $table = @(
        '### What the patches behind the dock''s texts cost over a window'
        ''
        '| Case | Seconds | CPU % | Wakes a second | Cycles (millions) | Kaleo''s own cycles | Colours read | ms each | slowest |'
        '|---|---|---|---|---|---|---|---|---|'
        $rows | ForEach-Object { "| $($_.Case) | $($_.Seconds) | $($_.CpuPercent) | $($_.WakesPerSecond) | $($_.MegaCycles) | $($_.OwnMegaCycles) | $($_.Reads) | $($_.ReadMs) | $($_.SlowestMs) |" }
    )
    $table | ForEach-Object { Write-Host $_ }
    if ($env:GITHUB_STEP_SUMMARY) { $table -join "`n" | Out-File -Append $env:GITHUB_STEP_SUMMARY }
} catch {
    Assert $false "the check itself: $($_.Exception.Message)"
} finally {
    Remove-Item Env:\KALEO_LOG, Env:\KALEO_BLUR -ErrorAction SilentlyContinue
    if ($window -and -not $window.HasExited) { $window | Stop-Process -Force -ErrorAction SilentlyContinue }
    if ($run) { try { Stop-Dock $bench $run.Process } catch { Assert $false "the dock's end: $($_.Exception.Message)" } }
    Stop-LeftDocks
    if ($wasSettings) { Set-Content -Path $settingsFile -Value $wasSettings -Encoding utf8NoBOM }
    if ($null -eq $wasTransparency) { Remove-ItemProperty -Path $personalize -Name EnableTransparency -ErrorAction SilentlyContinue }
    else { Set-ItemProperty -Path $personalize -Name EnableTransparency -Value ([int]$wasTransparency) -Type DWord }
    [void][KaleoCi.CostKeys]::SystemParametersInfoW(0x0014, 0, "$wasWallpaper", 3)
}
Write-Host "$($script:failures.Count) failed, $($script:notJudged.Count) NOT JUDGED$(if ($script:notJudged.Count) { ": $($script:notJudged -join ' | ')" })"
if ($script:failures.Count -or $script:notJudged.Count) { exit 1 }
