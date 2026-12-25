# The card of a slow start (crates/core/src/starting.rs, owner 2026-12-24):
# "Starting Kaleo Dock.", where the dock will be, two seconds after the
# click, and gone once the dock has drawn. Only for a start by the user's
# own hand, never for the start with Windows, and the Windows taskbar stays
# until the dock is there.
#
# The measurement build makes the slow start: `start-slow=MS` holds the
# dock's web view back that long, as Windows' own web view does on its first
# start on a PC. Every start is watched from outside, about thirty times a
# second.
param(
    [Parameter(Mandatory)] [string]$BenchDir,
    [Parameter(Mandatory)] [string]$OutDir
)
. $PSScriptRoot/Kaleo.ps1
. $PSScriptRoot/Win32.ps1
. $PSScriptRoot/FullWindow.ps1
Add-Type -AssemblyName System.Drawing
# Reads the card in its picture: the box of its own paper, and in it how
# many pixels are ink and how many pure white. In C#, as PowerShell takes
# seconds for it.
Add-Type -ReferencedAssemblies System.Drawing.Common, System.Drawing.Primitives -TypeDefinition @'
using System;
using System.Drawing;
using System.Runtime.InteropServices;
namespace KaleoCi {
    public static class Card {
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowTextW(IntPtr hwnd, System.Text.StringBuilder text, int max);
        // Left, top, right, bottom (the last two just past it), ink, white.
        public static int[] Read(Bitmap picture, Color paper) {
            int left = picture.Width, top = picture.Height, right = 0, bottom = 0, ink = 0, white = 0;
            for (int y = 0; y < picture.Height; y++) for (int x = 0; x < picture.Width; x++) {
                Color p = picture.GetPixel(x, y);
                if (p.R != paper.R || p.G != paper.G || p.B != paper.B) continue;
                left = Math.Min(left, x); top = Math.Min(top, y);
                right = Math.Max(right, x + 1); bottom = Math.Max(bottom, y + 1);
            }
            for (int y = top; y < bottom; y++) for (int x = left; x < right; x++) {
                Color p = picture.GetPixel(x, y);
                if (Math.Abs(p.R - paper.R) + Math.Abs(p.G - paper.G) + Math.Abs(p.B - paper.B) > 400) ink++;
                if (p.R == 255 && p.G == 255 && p.B == 255) white++;
            }
            return new int[] { left, top, right, bottom, ink, white };
        }
    }
}
'@
# Real pixels at every scale.
[void][KaleoCi.Native]::SetProcessDpiAwarenessContext([IntPtr]-4)

# Not $bench: inside Watch-Start that is its parameter, as PowerShell reads
# $bench and $Bench as one name.
$program = (Resolve-Path (Join-Path $BenchDir 'kaleo-dock-bench.exe')).Path
$settingsFile = Join-Path $script:DataDir 'settings.json'
$slow = 'start-slow=4000'
$both = 'Starting Kaleo Dock. The first start takes a few seconds.'
$one = 'Starting Kaleo Dock.'
$themeKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$results = [Collections.Generic.List[string]]::new()
$failed = 0

function Assert([bool]$Ok, [string]$Why) { if (-not $Ok) { throw $Why } }

function Test-Case([string]$Name, [scriptblock]$Body) {
    Write-Host "== $Name"
    try {
        & $Body
        $script:results.Add("PASS $Name")
    } catch {
        $script:failed++
        $script:results.Add("FAIL $Name`: $($_.Exception.Message)")
        Write-Host "  FAIL: $($_.Exception.Message)"
        Write-Host (Read-LogSince $script:offset)
    } finally {
        Get-Process -Name 'kaleo-dock-bench' -ErrorAction SilentlyContinue | Stop-Process -Force
        Wait-Until -TimeoutMs 20000 -What 'the taskbar back after the case' -Condition { Test-TaskbarVisible } | Out-Null
        # The watchdog has written its last line and gone.
        Wait-Until -TimeoutMs 20000 -What 'the watchdog gone' -Condition { @(Get-WatchdogProcesses).Count -eq 0 } | Out-Null
    }
}

function Get-Card { [KaleoCi.Native]::FindWindowW('KaleoDockStarting', [NullString]::Value) }
function Test-CardShown {
    $card = Get-Card
    return $card -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($card)
}

function Get-CardWords {
    $text = New-Object Text.StringBuilder 200
    [void][KaleoCi.Card]::GetWindowTextW((Get-Card), $text, 200)
    return $text.ToString()
}

function Set-Theme([bool]$Dark) {
    Set-ItemProperty -Path $themeKey -Name AppsUseLightTheme -Value ([int](-not $Dark)) -Type DWord
}

# Starts the dock and watches it. $During runs once, when the card is first
# seen. Ms counts from the process's own start, as the app counts it.
function Watch-Start([string]$Arguments = '', [string]$Bench = $slow, [scriptblock]$During = $null, [int]$ClickAgainAt = 0, [int]$ForMs = 40000) {
    $script:offset = Get-LogLength
    $env:KALEO_BENCH = $Bench
    $before = [KaleoCi.Native]::GetForegroundWindow()
    $process = if ($Arguments) { Start-Process -FilePath $program -ArgumentList $Arguments -PassThru } else { Start-Process -FilePath $program -PassThru }
    $null = $process.Handle
    $seen = [pscustomobject]@{
        Process = $process; First = -1; Last = -1; TaskbarDown = -1; ClickedAt = -1; Second = $null
        Windows = 0; TookKeyboard = $false; TaskbarGoneWithCard = $false; Log = ''
    }
    while ($true) {
        $ms = [int]([DateTime]::Now - $process.StartTime).TotalMilliseconds
        $card = Test-CardShown
        $taskbar = Test-TaskbarVisible
        if ($card) {
            $seen.Last = $ms
            if ([KaleoCi.Native]::GetForegroundWindow() -eq (Get-Card)) { $seen.TookKeyboard = $true }
            $next = [KaleoCi.Native]::FindWindowExW([IntPtr]::Zero, (Get-Card), 'KaleoDockStarting', [NullString]::Value)
            $seen.Windows = [math]::Max($seen.Windows, $(if ($next -eq [IntPtr]::Zero) { 1 } else { 2 }))
            if ($seen.First -lt 0) {
                $seen.First = $ms
                # Once the window has long been drawn.
                if ($During) { Start-Sleep -Milliseconds 400; & $During $process }
            }
        }
        if (-not $taskbar -and $seen.TaskbarDown -lt 0) { $seen.TaskbarDown = $ms }
        if ($ClickAgainAt -and $seen.ClickedAt -lt 0 -and $ms -ge $ClickAgainAt) {
            $seen.ClickedAt = $ms
            $seen.Second = Start-Process -FilePath $program -PassThru
        }
        if ($process.HasExited -or $ms -gt $ForMs) { break }
        # The dock is there, and has been for a second.
        if ($seen.TaskbarDown -ge 0 -and $ms -gt $seen.TaskbarDown + 1000) { break }
        Start-Sleep -Milliseconds 20
    }
    Remove-Item Env:\KALEO_BENCH -ErrorAction SilentlyContinue
    $seen.Log = Read-LogSince $script:offset
    Write-Host "  card from $($seen.First) to $($seen.Last) ms, taskbar hidden at $($seen.TaskbarDown) ms, second click at $($seen.ClickedAt) ms"
    # The window the user had in front stays in front of the card.
    Assert (-not $seen.TookKeyboard) 'the card took the keyboard'
    if ($seen.First -ge 0) { Assert ($seen.Windows -eq 1) 'more than one card' }
    return $seen
}

function Assert-Dock($Seen) {
    Assert ($Seen.TaskbarDown -ge 0) 'the dock never took over'
    Assert (-not (Test-CardShown)) 'the card is still there beside the dock'
}

# There from two seconds after $From until the dock has drawn, the taskbar
# with it all along.
function Assert-CardInTime($Seen, [int]$From = 0) {
    Assert ($Seen.First -ge 0) 'the card never showed'
    $after = $Seen.First - $From
    Assert ($after -ge 1950) "the card showed $after ms after the click, before the two seconds"
    Assert ($after -le 3000) "the card showed only $after ms after the click"
    Assert-Dock $Seen
    Assert ($Seen.Last -le $Seen.TaskbarDown + 300) "the card stayed $($Seen.Last - $Seen.TaskbarDown) ms after the dock took over"
}

function Save-Card([string]$Name) {
    $rect = Get-WindowRect (Get-Card)
    $bitmap = Get-ScreenBitmap $rect.Left $rect.Top ($rect.Right - $rect.Left) ($rect.Bottom - $rect.Top)
    $path = Join-Path $OutDir "$Name.png"
    $bitmap.Save($path, [Drawing.Imaging.ImageFormat]::Png)
    $text = [Convert]::ToBase64String([IO.File]::ReadAllBytes($path))
    $parts = [math]::Ceiling($text.Length / 3000)
    for ($i = 0; $i -lt $parts; $i++) {
        Write-Host "PNG64 starting-$Name $($i + 1)/$parts $($text.Substring($i * 3000, [math]::Min(3000, $text.Length - $i * 3000)))"
    }
    return $bitmap
}

# What the card must be: its words, its place at the dock's edge clear of
# the taskbar, its colours, and nothing a click can hit.
function Test-Card([string]$Name, [string]$Words, [string]$Edge, [bool]$Dark, [double]$Scale) {
    $said = Get-CardWords
    Assert ($said -eq $Words) "the card says '$said', not '$Words'"
    Assert (Test-TaskbarVisible) 'the taskbar is gone while the card shows'
    $bitmap = Save-Card $Name
    try {
        $paper = if ($Dark) { [Drawing.Color]::FromArgb(0x18, 0x1a, 0x1f) } else { [Drawing.Color]::FromArgb(0xf8, 0xf6, 0xf1) }
        $left, $top, $right, $bottom, $ink, $white = [KaleoCi.Card]::Read($bitmap, $paper)
        Assert ($right -gt $left) 'the card has none of its own colour'
        Assert ($ink -gt 200) "only $ink pixels of ink: the words can't be read"
        Assert ($white -eq 0) "$white pixels of the card are pure white"
        $rect = Get-WindowRect (Get-Card)
        $work = Get-WorkArea
        $gap = 16 * $Scale
        $cardRect = @{ Left = $rect.Left + $left; Right = $rect.Left + $right; Top = $rect.Top + $top; Bottom = $rect.Top + $bottom }
        $from = switch ($Edge) {
            'bottom' { $work.Bottom - $cardRect.Bottom }
            'top' { $cardRect.Top - $work.Top }
            'left' { $cardRect.Left - $work.Left }
            'right' { $work.Right - $cardRect.Right }
        }
        Write-Host "  '$said' at $($cardRect.Left),$($cardRect.Top) to $($cardRect.Right),$($cardRect.Bottom), $from px from the $Edge edge, $ink ink pixels"
        # Its hairline is inside the gap, a pixel at each scale step.
        Assert ([math]::Abs($from - $gap) -le 1 + 2 * $Scale) "the card is $from px from the $Edge edge, not $gap"
        $across = if ($Edge -in 'bottom', 'top') { ($cardRect.Left + $cardRect.Right - $work.Left - $work.Right) / 2 } else { ($cardRect.Top + $cardRect.Bottom - $work.Top - $work.Bottom) / 2 }
        Assert ([math]::Abs($across) -le 2) "the card is $across px off the middle of the $Edge edge"
        $x = [int](($cardRect.Left + $cardRect.Right) / 2); $y = [int](($cardRect.Top + $cardRect.Bottom) / 2)
        Assert ((Get-WindowAtPoint $x $y) -ne (Get-Card)) 'a click on the card hits it'
    } finally { $bitmap.Dispose() }
}

$themeWas = (Get-ItemProperty -Path $themeKey -Name AppsUseLightTheme -ErrorAction SilentlyContinue).AppsUseLightTheme
$runWas = (Get-ItemProperty -Path $runKey -Name 'Kaleo Dock' -ErrorAction SilentlyContinue).'Kaleo Dock'
try {
    (New-Object -ComObject Shell.Application).MinimizeAll()
    Set-Theme $false
    Get-ChildItem $script:DataDir -ErrorAction SilentlyContinue | Where-Object Name -ne 'logs' | Remove-Item -Recurse -Force

    Test-Case 'The first start by hand: the card with both sentences after 2 s, gone with the dock' {
        $seen = Watch-Start -During { Test-Card 'first-light' $both 'bottom' $false (Get-DisplayScale) }
        Assert-CardInTime $seen
        Assert ($seen.Log -match 'font="Funnel Sans"') 'the card is not in Funnel Sans'
        Stop-Dock $program $seen.Process
    }

    foreach ($edge in 'left', 'top', 'right') {
        Test-Case "A later slow start, the dock on the $edge edge, dark: one sentence, on that edge" {
            Set-DockEdge $edge
            Set-Theme $true
            try {
                $seen = Watch-Start -During { Test-Card "later-dark-$edge" $one $edge $true (Get-DisplayScale) }
                Assert-CardInTime $seen
                Stop-Dock $program $seen.Process
            } finally {
                Set-Theme $false
                Set-DockEdge 'bottom'
            }
        }
    }

    foreach ($percent in 125, 150) {
        Test-Case "At $percent%" {
            # Windows shows 150% only on a screen with room for it: the
            # runner's own 1024 x 768 stops at 125%.
            $was = Get-DisplayResolution
            $changed = Set-DisplayResolution 1920 1080
            Assert ($changed -eq 0) "the runner didn't take 1920 x 1080 ($changed)"
            try {
                Set-DisplayScale $percent
                Start-Sleep -Seconds 2
                $script:scaleNow = 0
                $seen = Watch-Start -During {
                    $script:scaleNow = [KaleoCi.Native]::GetDpiForWindow((Get-Card)) / 96.0
                    Test-Card "at-$percent" $one 'bottom' $false $script:scaleNow
                }
                Assert-CardInTime $seen
                Assert ([math]::Abs($script:scaleNow * 100 - $percent) -lt 1) "the runner showed $($script:scaleNow * 100)%, not $percent%"
                Stop-Dock $program $seen.Process
            } finally {
                Set-DisplayScale 100
                [void](Set-DisplayResolution $was.Width $was.Height)
                Start-Sleep -Seconds 2
            }
        }
    }

    Test-Case 'The start with Windows never shows it, however slow' {
        $seen = Watch-Start -Arguments '--at-sign-in'
        Assert ($seen.First -lt 0) "the card showed at $($seen.First) ms"
        Assert-Dock $seen
        Stop-Dock $program $seen.Process
    }

    Test-Case 'A click while it starts with Windows: the card 2 s after that click, one dock' {
        $seen = Watch-Start -Arguments '--at-sign-in' -ClickAgainAt 800
        Assert-CardInTime $seen $seen.ClickedAt
        Wait-Until -TimeoutMs 10000 -What 'the second copy ended' -Condition { $seen.Second.HasExited } | Out-Null
        Assert (@(Get-Process -Name 'kaleo-dock-bench').Count -eq 1) 'more than one dock runs'
        Stop-Dock $program $seen.Process
    }

    # KD-211: with a game in front the card would come over it.
    Test-Case 'Behind a full-screen app a slow start shows no card' {
        $full = Start-FullWindow
        try {
            $script:offset = Get-LogLength
            $env:KALEO_BENCH = $slow
            $process = Start-Process -FilePath $program -PassThru
            $null = $process.Handle
            $shown = $false
            while (([DateTime]::Now - $process.StartTime).TotalMilliseconds -lt 5000) {
                if (Test-CardShown) { $shown = $true }
                Start-Sleep -Milliseconds 20
            }
            Assert (Test-FullWindowInFront $full) 'the full-screen window lost the screen: nothing was judged'
            Assert (-not $shown) 'the card came over the full-screen app'
            # It was slow enough for one, and this is why there was none.
            Assert ((Read-LogSince $script:offset) -match 'starting: slow, and a full-screen app is in front') 'the log should say why there was no card'
        } finally {
            Remove-Item Env:\KALEO_BENCH -ErrorAction SilentlyContinue
            Stop-FullWindow $full
        }
        Wait-Until -TimeoutMs 20000 -What 'the dock' -Condition { -not (Test-TaskbarVisible) } | Out-Null
        Stop-Dock $program $process
    }

    Test-Case 'A quick start says nothing' {
        $seen = Watch-Start -Bench ''
        Assert-Dock $seen
        # The runner decides how quick: over two seconds the card is right.
        if ($seen.TaskbarDown -lt 1900) { Assert ($seen.First -lt 0) "the card showed in a start of $($seen.TaskbarDown) ms" }
        else { Write-Host "  this start took $($seen.TaskbarDown) ms, so nothing is judged" }
        Stop-Dock $program $seen.Process
    }

    Test-Case 'End task while the card shows: the card goes, the taskbar stays' {
        $seen = Watch-Start -During { param($process) Stop-Process -Id $process.Id -Force }
        Assert ($seen.First -ge 0) 'the card never showed'
        Wait-Until -TimeoutMs 3000 -What 'the card gone with its process' -Condition { -not (Test-CardShown) } | Out-Null
        Assert (Test-TaskbarVisible) 'the taskbar is gone'
    }

    Test-Case 'Quit while the card shows: the card goes, the taskbar stays' {
        $seen = Watch-Start -During { Start-Process -FilePath $program -ArgumentList '--quit' -Wait } -ForMs 30000
        Assert ($seen.First -ge 0) 'the card never showed'
        Wait-Until -TimeoutMs 20000 -What 'the dock quit' -Condition { $seen.Process.HasExited } | Out-Null
        Assert (-not (Test-CardShown)) 'the card outlived the dock'
        Wait-Until -TimeoutMs 10000 -What 'the taskbar' -Condition { Test-TaskbarVisible } | Out-Null
    }

    Test-Case 'The entry that starts it with Windows says so; one that is off or not ours stays' {
        function Get-Entry { (Get-ItemProperty -Path $runKey -Name 'Kaleo Dock' -ErrorAction SilentlyContinue).'Kaleo Dock' }
        # A fresh runner profile may not have the key yet.
        if (-not (Test-Path $runKey)) { New-Item -Path $runKey -Force | Out-Null }
        foreach ($case in @(
                @{ Was = "`"$program`""; Then = "`"$program`" --at-sign-in"; What = 'an earlier build''s entry' },
                @{ Was = '"C:\Elsewhere\kaleo-dock.exe"'; Then = '"C:\Elsewhere\kaleo-dock.exe"'; What = 'an entry of another copy' },
                @{ Was = $null; Then = $null; What = 'no entry' })) {
            Remove-ItemProperty -Path $runKey -Name 'Kaleo Dock' -ErrorAction SilentlyContinue
            if ($case.Was) { Set-ItemProperty -Path $runKey -Name 'Kaleo Dock' -Value $case.Was }
            $script:offset = Get-LogLength
            $run = Start-Dock $program
            $now = Get-Entry
            Stop-Dock $program $run.Process
            Assert ($now -eq $case.Then) "$($case.What) reads '$now', not '$($case.Then)'"
        }
    }
} finally {
    if ($null -eq $themeWas) { Remove-ItemProperty -Path $themeKey -Name AppsUseLightTheme -ErrorAction SilentlyContinue }
    else { Set-ItemProperty -Path $themeKey -Name AppsUseLightTheme -Value $themeWas -Type DWord }
    if ($null -eq $runWas) { Remove-ItemProperty -Path $runKey -Name 'Kaleo Dock' -ErrorAction SilentlyContinue }
    else { Set-ItemProperty -Path $runKey -Name 'Kaleo Dock' -Value $runWas }
}

Write-Host ''
$results | ForEach-Object { Write-Host $_ }
if ($env:GITHUB_STEP_SUMMARY) { "## The card of a slow start`n`n$(($results | ForEach-Object { "- $_" }) -join "`n")" | Add-Content $env:GITHUB_STEP_SUMMARY }
exit [int]($failed -gt 0)
