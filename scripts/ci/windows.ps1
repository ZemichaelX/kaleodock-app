# What Windows actually has for the app's windows, and what the screen
# shows while a person does what the owner recorded (docs/windows.md).
# For one build (installer and bench build), on GitHub's real desktop:
#   1. every top-level window of the app's processes: class, styles and
#      extended styles as set now (read back, not quoted from the code),
#      class style, owner, region, DWM attributes, at rest, hovering,
#      with a panel open and with Start search open;
#   2. what the dock answers to WM_NCHITTEST along its top edge, and the
#      window and cursor the pointer gets there;
#   3. recordings, grabbed as fast as the runner allows, of the pointer
#      sweeping across the dock's top edge, Windows' own WM_NCACTIVATE
#      reaching the dock, the dock's tone flipping, switching between two
#      apps, and the battery's panel opening.
# Reports; it does not fail. Frames worth seeing are saved as PNGs.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$BenchDir,
    [Parameter(Mandatory)] [string]$Name,
    [Parameter(Mandatory)] [string]$OutDir
)
$ErrorActionPreference = 'Stop'
. $PSScriptRoot/Kaleo.ps1
. $PSScriptRoot/Win32.ps1
Add-Type -AssemblyName System.Drawing
Add-Type -Path (Join-Path $PSScriptRoot 'Frames.cs'), (Join-Path $PSScriptRoot 'Probe.cs')
Add-Type -Namespace KaleoCi -Name Front -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(System.IntPtr hwnd);
[DllImport("user32.dll")] public static extern bool ShowWindow(System.IntPtr hwnd, int cmd);
[DllImport("user32.dll")] public static extern bool MoveWindow(System.IntPtr hwnd, int x, int y, int w, int h, bool repaint);
[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, System.UIntPtr extra);
'@

$OutDir = Join-Path $OutDir $Name
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$summary = [Collections.Generic.List[string]]::new()
function Note([string]$Line) { Write-Host $Line; $summary.Add($Line) }

$Uia = [Windows.Automation.AutomationElement]
$Tree = [Windows.Automation.TreeScope]
function Get-DockHwnd { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock') }
function Get-DockButton([string]$Pattern) {
    $button = New-Object Windows.Automation.PropertyCondition($Uia::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
    $script:found = $null
    Wait-Until -TimeoutMs 10000 -What "dock button $Pattern" -Condition {
        $script:found = @($Uia::FromHandle((Get-DockHwnd)).FindAll($Tree::Descendants, $button)) |
            Where-Object { $_.Current.Name -match $Pattern } | Select-Object -First 1
        $null -ne $script:found
    } | Out-Null
    $r = $script:found.Current.BoundingRectangle
    return [pscustomobject]@{ X = [int]($r.X + $r.Width / 2); Y = [int]($r.Y + $r.Height / 2); Name = $script:found.Current.Name }
}

function Save-Frame([byte[]]$Bytes, [int]$Width, [int]$Height, [string]$File) {
    $format = [Drawing.Imaging.PixelFormat]::Format32bppRgb
    $bitmap = New-Object Drawing.Bitmap $Width, $Height, $format
    $data = $bitmap.LockBits((New-Object Drawing.Rectangle 0, 0, $Width, $Height), [Drawing.Imaging.ImageLockMode]::WriteOnly, $format)
    for ($row = 0; $row -lt $Height; $row++) {
        [Runtime.InteropServices.Marshal]::Copy($Bytes, $row * $Width * 4, [IntPtr]($data.Scan0.ToInt64() + $row * $data.Stride), $Width * 4)
    }
    $bitmap.UnlockBits($data)
    $bitmap.Save((Join-Path $OutDir "$File.png"), [Drawing.Imaging.ImageFormat]::Png)
    $bitmap.Dispose()
}

# The app's processes: the dock, the watchdog and WebView2's processes
# started for it.
function Get-AppProcesses([int]$DockPid) {
    $all = @(Get-CimInstance Win32_Process)
    # A child starts after its parent; an older process naming a reused id
    # as its parent isn't the app's (Get-DockProcessTree in Memory.ps1).
    $started = @{}
    foreach ($p in $all) { $started[[int]$p.ProcessId] = $p.CreationDate }
    $ids = [Collections.Generic.HashSet[int]]::new()
    [void]$ids.Add($DockPid)
    $grew = $true
    while ($grew) {
        $grew = $false
        foreach ($p in $all) {
            $parent = [int]$p.ParentProcessId
            if ($ids.Contains($parent) -and $started[$parent] -le $p.CreationDate -and $ids.Add([int]$p.ProcessId)) { $grew = $true }
        }
    }
    foreach ($p in $all | Where-Object Name -eq 'kaleo-watchdog.exe') { [void]$ids.Add([int]$p.ProcessId) }
    $found = foreach ($p in $all | Where-Object { $ids.Contains([int]$_.ProcessId) }) {
        $role = $p.Name
        if ($p.Name -eq 'msedgewebview2.exe') {
            $type = if ($p.CommandLine -match '--type=([\w-]+)') { $Matches[1] } else { 'browser' }
            $role = "webview2 $type"
        }
        [pscustomobject]@{ Pid = [int]$p.ProcessId; Role = $role }
    }
    return @($found)
}

function Write-Inventory([string]$When, [int]$DockPid) {
    $procs = Get-AppProcesses $DockPid
    $windows = [KaleoCi.Probe]::Inventory([int[]]@($procs.Pid), [string[]]@($procs.Role))
    Note ''
    Note "### $Name, $When"
    Note ''
    Note '| Process | Class | Title | Visible | Style | Ex style | Class style | Owner | Rect | Client | Region | DWM | Children |'
    Note '|---|---|---|---|---|---|---|---|---|---|---|---|---|'
    foreach ($w in $windows) {
        $rect = "$($w.Rect.Left),$($w.Rect.Top)-$($w.Rect.Right),$($w.Rect.Bottom)"
        $client = "$($w.Client.Left),$($w.Client.Top)-$($w.Client.Right),$($w.Client.Bottom)"
        Note "| $($w.Process) | $($w.Class) | $($w.Title) | $($w.Visible) | $($w.Style) (0x$($w.StyleBits.ToString('X8'))) | $($w.ExStyle) (0x$($w.ExStyleBits.ToString('X8'))) | $($w.ClassStyle) | $($w.Owner) | $rect | $client | $($w.Region) | $($w.Dwm) | $($w.Children) |"
    }
    $windows | ConvertTo-Json -Depth 4 | Out-File (Join-Path $OutDir "inventory-$($When -replace '\W+', '-').json")
}

# What the dock answers to WM_NCHITTEST at each point, what its deepest
# child (WebView2's) answers, which window a click there reaches and the
# cursor the pointer shows there.
function Write-HitTests([string]$When, [int[]]$Xs, [int[]]$Ys) {
    $dock = Get-DockHwnd
    Note ''
    Note "#### $Name, hit tests $When"
    Note ''
    Note '| Point | Dock answers | Deepest child | Child answers | A click reaches | Cursor |'
    Note '|---|---|---|---|---|---|'
    foreach ($x in $Xs) {
        foreach ($y in $Ys) {
            $top = [KaleoCi.Probe]::HitName([KaleoCi.Probe]::NcHitTest($dock, $x, $y))
            $child = [KaleoCi.Probe]::Deepest($dock, $x, $y)
            $childHit = [KaleoCi.Probe]::HitName([KaleoCi.Probe]::NcHitTest($child, $x, $y))
            Send-PointerTo $x $y
            Start-Sleep -Milliseconds 120
            Note "| $x,$y | $top | $([KaleoCi.Probe]::ClassOf($child)) | $childHit | $([KaleoCi.Probe]::AtPoint($x, $y)) | $([KaleoCi.Probe]::Cursor()) |"
        }
    }
}

# Pixels in the dock's room (its window above the glass) that are not the
# backdrop, per frame, beside the pointer's magnify: a caption or frame
# drawn there shows as such pixels.
function Measure-Room($Rec, $Frame, $Band, [int]$Skip) {
    $scores = [Collections.Generic.List[int]]::new()
    $top = $Frame.Top - $Rec.Y
    $bottom = $Band.Top - $Rec.Y - 1
    $left = $Frame.Left - $Rec.X
    $right = $Frame.Right - $Rec.X
    for ($i = 0; $i -lt $Rec.Frames.Count; $i++) {
        $f = $Rec.Frames[$i]
        # The backdrop's colour now: left of the dock, where nothing of ours is.
        $at = (2 * $Rec.Width + 2) * 4
        $px = $Rec.Pointer[$i][0] - $Rec.X
        $scores.Add([KaleoCi.Probe]::OffColour($f, $Rec.Width, $left, $top, $right, $bottom, $f[$at + 2], $f[$at + 1], $f[$at], 24, $px, $Skip))
    }
    return $scores
}

function Write-RoomResult([string]$What, $Rec, $Scores, [string]$File) {
    $worst = 0
    for ($i = 1; $i -lt $Scores.Count; $i++) { if ($Scores[$i] -gt $Scores[$worst]) { $worst = $i } }
    $dirty = @($Scores | Where-Object { $_ -gt 20 }).Count
    $span = if ($Rec.Times.Count -gt 1) { $Rec.Times[$Rec.Times.Count - 1] } else { 0 }
    $rate = if ($span -gt 0) { [math]::Round($Rec.Frames.Count / ($span / 1000), 0) } else { 0 }
    Note "- $What`: $($Rec.Frames.Count) frames ($rate a second); $dirty with more than 20 pixels drawn in the clear room; worst $($Scores[$worst]) px at $([math]::Round($Rec.Times[$worst])) ms"
    Save-Frame $Rec.Frames[$worst] $Rec.Width $Rec.Height "$File-worst"
    Save-Frame $Rec.Frames[0] $Rec.Width $Rec.Height "$File-first"
}

$animationWas = Get-AnimationEffects
Set-AnimationEffects $true
$backdrop = $null
$notepads = @()
try {
    Note "## $Name"
    Start-Process -FilePath $Installer -ArgumentList '/S' -Wait
    Remove-Item (Join-Path $script:DataDir 'settings.json') -ErrorAction SilentlyContinue
    $backdrop = Start-Backdrop '#D8D4CC'
    $env:KALEO_TRAY_SAMPLE = (@{
            battery = @{ percent = 18; charging = $true; plugged = $true }
            wifi = @{ state = 'connected'; name = 'Home'; bars = 4 }
            sound = @{ volume = 64; muted = $false; headphones = $false }
            clock = @{ locale = 'en-GB'; hour12 = $false; seconds = $false }
        } | ConvertTo-Json -Compress -Depth 4)
    $env:KALEO_CONTROL_SAMPLE = (@{
            wifi = 'on'; bluetooth = 'on'; brightness = 70; batterySaver = $false; minutesLeft = $null; minutesToFull = 21; micMuted = $false
            outputs = @(@{ id = 'speakers'; name = 'Realtek Speakers'; headphones = $false; default = $true })
        } | ConvertTo-Json -Compress -Depth 4)
    $env:KALEO_BLUR = 'off'
    $env:KALEO_LOG = 'debug'
    $at = Get-LogLength
    $run = Start-Dock (Join-Path $BenchDir 'kaleo-dock-bench.exe') 'renderer-limit'
    Remove-Item Env:\KALEO_TRAY_SAMPLE, Env:\KALEO_CONTROL_SAMPLE, Env:\KALEO_BLUR, Env:\KALEO_LOG -ErrorAction SilentlyContinue
    Wait-Until -TimeoutMs 15000 -What 'panels ready' -Condition { (Read-LogSince $at) -match 'panels ready' } | Out-Null
    $dockPid = $run.Process.Id
    Move-Pointer 5 5
    Start-Sleep -Milliseconds 800

    $frame = Get-DockWindowFrame
    $band = Get-DockWindowRect
    $icon = Get-DockButton '^File Explorer'
    $battery = Get-DockButton '^Battery '
    $clock = Get-DockButton '^\d{1,2}:\d{2}, '
    $empty = [int](($icon.X + $battery.X) / 2)
    Note "Dock window $($frame.Left),$($frame.Top)-$($frame.Right),$($frame.Bottom); glass band from $($band.Top); File Explorer at $($icon.X),$($icon.Y); battery at $($battery.X); clock at $($clock.X)"

    Write-Inventory 'at rest' $dockPid
    Write-HitTests 'at rest' @($icon.X, $empty) @(($frame.Top), ($frame.Top + 1), ($frame.Top + 4), ($band.Top - 2), ($band.Top), ($band.Top + 2), ([int](($band.Top + $band.Bottom) / 2)))

    # Hovering File Explorer: what the window is then.
    Move-Pointer $icon.X $icon.Y
    Start-Sleep -Milliseconds 800
    Write-Inventory 'hovering File Explorer' $dockPid
    Write-HitTests 'hovering' @($icon.X) @(($frame.Top), ($frame.Top + 1), ($frame.Top + 4), ($band.Top - 2), ($band.Top))

    # Glitch 1: the pointer across the dock's top edge, slow and fast, at
    # File Explorer and at an empty part of the glass.
    $areaX = $frame.Left - 16; $areaY = $frame.Top - 40
    $areaW = $frame.Right - $frame.Left + 32; $areaH = $frame.Bottom - $frame.Top + 40
    Note ''
    Note "#### $Name, the pointer across the top edge"
    Note ''
    foreach ($sweep in @(@{ X = $icon.X; Step = 1; Ms = 25; Label = 'slow-icon' }, @{ X = $empty; Step = 1; Ms = 25; Label = 'slow-empty' }, @{ X = $icon.X; Step = 4; Ms = 8; Label = 'fast-icon' })) {
        $path = [Collections.Generic.List[int]]::new()
        for ($y = $frame.Top - 30; $y -le $band.Top + 12; $y += $sweep.Step) { $path.Add($sweep.X); $path.Add($y) }
        for ($y = $band.Top + 12; $y -ge $frame.Top - 30; $y -= $sweep.Step) { $path.Add($sweep.X); $path.Add($y) }
        Move-Pointer $sweep.X ($frame.Top - 60)
        Start-Sleep -Milliseconds 600
        $rec = [KaleoCi.Probe]::Sweep($areaX, $areaY, $areaW, $areaH, $path.ToArray(), $sweep.Ms, 600, 900)
        $cursors = $rec.Steps | Group-Object Cursor | ForEach-Object { "$($_.Name) x$($_.Count)" }
        Note "- $($sweep.Label): cursors seen: $($cursors -join ', ')"
        foreach ($s in $rec.Steps | Where-Object { [KaleoCi.Probe]::IsResizeCursor($_.Cursor) } | Select-Object -First 6) {
            Note "  - $($s.Cursor) at $($s.X),$($s.Y) over $($s.Window)"
        }
        $scores = Measure-Room $rec $frame $band ([int](140 * (Get-DisplayScale)))
        Write-RoomResult "$($sweep.Label) frames" $rec $scores "sweep-$($sweep.Label)"
    }

    # Glitch 2, by hand: the message Windows sends a window whose active
    # state changes, sent to the dock while the pointer is on it.
    Note ''
    Note "#### $Name, WM_NCACTIVATE and the tone"
    Note ''
    Move-Pointer $icon.X $icon.Y
    Start-Sleep -Milliseconds 600
    $dock = Get-DockHwnd
    $rec = [KaleoCi.Probe]::During($areaX, $areaY, $areaW, $areaH, [Action]{ [void][KaleoCi.Probe]::NcActivate($dock, $true); Start-Sleep -Milliseconds 300; [void][KaleoCi.Probe]::NcActivate($dock, $false) }, 1200, 400)
    for ($i = 0; $i -lt $rec.Pointer.Count; $i++) { $rec.Pointer[$i] = [int[]]@($icon.X, $icon.Y) }
    Write-RoomResult 'WM_NCACTIVATE sent to the dock, hovering' $rec (Measure-Room $rec $frame $band ([int](140 * (Get-DisplayScale)))) 'ncactivate'
    Note "- the dock after it: $([KaleoCi.Probe]::DwmText($dock)), ex style $([KaleoCi.Probe]::ExStyleText([KaleoCi.Probe]::Describe($dock, 0, '').ExStyleBits))"

    # The tone flips: a dark window comes up behind the dock while the
    # pointer is on it.
    $since = Get-LogLength
    $shell = (Get-Process -Id $PID).Path
    $dark = $null
    $rec = [KaleoCi.Probe]::During($areaX, $areaY, $areaW, $areaH, [Action]{
            $script:dark = Start-Process -FilePath $shell -PassThru -WindowStyle Hidden -ArgumentList @('-NoProfile', '-File', (Join-Path $PSScriptRoot 'backdrop.ps1'), '-Color', '#1C2030')
        }, 4000, 900)
    for ($i = 0; $i -lt $rec.Pointer.Count; $i++) { $rec.Pointer[$i] = [int[]]@($icon.X, $icon.Y) }
    $tone = if ((Read-LogSince $since) -match 'tone: picked[^\n]*') { $Matches[0].Trim() } else { 'no tone change logged' }
    Write-RoomResult "the tone flips to dark ($tone)" $rec (Measure-Room $rec $frame $band ([int](140 * (Get-DisplayScale)))) 'tone-flip'
    if ($script:dark) { $script:dark | Stop-Process -Force -ErrorAction SilentlyContinue }
    Start-Sleep -Milliseconds 1200

    # Switching between two apps and minimising one, the pointer on the dock.
    Note ''
    Note "#### $Name, switching apps"
    Note ''
    $notepads = @(1, 2 | ForEach-Object { Start-Process notepad.exe -PassThru })
    Start-Sleep -Seconds 2
    $hwnds = @($notepads | ForEach-Object { $_.Refresh(); $_.MainWindowHandle })
    if ($hwnds[0] -eq [IntPtr]::Zero) { $hwnds = @(Get-Process notepad | Where-Object MainWindowHandle -ne 0 | Select-Object -First 2 | ForEach-Object MainWindowHandle) }
    [void][KaleoCi.Front]::MoveWindow($hwnds[0], 200, 200, 700, 500, $true)
    if ($hwnds.Count -gt 1) { [void][KaleoCi.Front]::MoveWindow($hwnds[1], 600, 300, 700, 500, $true) }
    Move-Pointer $icon.X $icon.Y
    Start-Sleep -Milliseconds 600
    $ours = [Collections.Generic.List[string]]::new()
    $rec = [KaleoCi.Probe]::During($areaX, $areaY, $areaW, $areaH, [Action]{
            for ($n = 0; $n -lt 20; $n++) {
                $h = $hwnds[$n % $hwnds.Count]
                [KaleoCi.Native]::mouse_event(0x0001, 0, 0, 0, [UIntPtr]::Zero)
                [void][KaleoCi.Front]::SetForegroundWindow($h)
                Start-Sleep -Milliseconds 120
                $fg = [IntPtr][KaleoCi.Probe]::Foreground()
                if ([KaleoCi.Probe]::ClassOf($fg) -ne 'Notepad') { $ours.Add([KaleoCi.Probe]::ClassOf($fg) + " '" + [KaleoCi.Probe]::TitleOf($fg) + "'") }
                if ($n % 5 -eq 4) {
                    [void][KaleoCi.Front]::ShowWindow($h, 6) # SW_MINIMIZE
                    Start-Sleep -Milliseconds 300
                    $fg = [IntPtr][KaleoCi.Probe]::Foreground()
                    $ours.Add("after minimising: " + [KaleoCi.Probe]::ClassOf($fg) + " '" + [KaleoCi.Probe]::TitleOf($fg) + "'")
                    [void][KaleoCi.Front]::ShowWindow($h, 9) # SW_RESTORE
                    Start-Sleep -Milliseconds 300
                }
            }
        }, 9000, 900)
    for ($i = 0; $i -lt $rec.Pointer.Count; $i++) { $rec.Pointer[$i] = [int[]]@($icon.X, $icon.Y) }
    Write-RoomResult '20 switches and 4 minimise and restore' $rec (Measure-Room $rec $frame $band ([int](140 * (Get-DisplayScale)))) 'switching'
    Note "- in front at times other than Notepad: $(if ($ours.Count) { $ours -join '; ' } else { 'never' })"
    $notepads | Stop-Process -Force -ErrorAction SilentlyContinue
    $notepads = @()
    Start-Sleep -Milliseconds 800

    # Glitch 3 and 4: the battery's panel opening, every frame of it, the
    # clock's flyout first so the panel last held other content.
    Note ''
    Note "#### $Name, panels"
    Note ''
    $scale = Get-DisplayScale
    $panelW = [int](440 * $scale); $panelH = [int](600 * $scale)
    $px = [Math]::Max(0, $battery.X - [int]($panelW / 2)); $py = [Math]::Max(0, $band.Top - $panelH)
    $pw = [Math]::Min($panelW, (Get-MonitorRect $dock).Right - $px); $ph = $frame.Bottom - $py
    foreach ($first in @($clock, $null)) {
        if ($first) {
            Send-Click $first.X $first.Y
            Start-Sleep -Milliseconds 900
        }
        $label = if ($first) { 'battery-after-clock' } else { 'battery' }
        $since = Get-LogLength
        $rec = [KaleoCi.Probe]::During($px, $py, $pw, $ph, [Action]{ Send-Click $battery.X $battery.Y }, 900, 300)
        # Frames where the panel's area changed from the one before, from the click on.
        $changes = [Collections.Generic.List[string]]::new()
        $saved = 0
        for ($i = 1; $i -lt $rec.Frames.Count; $i++) {
            $d = [KaleoCi.Probe]::Changed($rec.Frames[$i - 1], $rec.Frames[$i], $rec.Width, 0, 0, $rec.Width, $band.Top - $rec.Y, 24)
            if ($d -gt 200) {
                $changes.Add("$([math]::Round($rec.Times[$i])) ms: $d px")
                if ($saved -lt 8) { Save-Frame $rec.Frames[$i] $rec.Width $rec.Height "panel-$label-$('{0:D2}' -f $saved)-$([math]::Round($rec.Times[$i]))ms"; $saved++ }
            }
        }
        Save-Frame $rec.Frames[$rec.Frames.Count - 1] $rec.Width $rec.Height "panel-$label-settled"
        $span = $rec.Times[$rec.Times.Count - 1]
        Note "- $label`: $($rec.Frames.Count) frames in $([math]::Round($span)) ms; frames that changed: $($changes -join ', ')"
        $log = (Read-LogSince $since) -split "`n" | Where-Object { $_ -match 'panels:' } | ForEach-Object { $_.Trim() }
        foreach ($line in $log | Select-Object -First 8) { Note "  - log: $line" }
        if (-not $first) {
            Write-Inventory 'battery panel open' $dockPid
        }
        [KaleoCi.Native]::mouse_event(0x0001, 0, 0, 0, [UIntPtr]::Zero)
        Send-Click $battery.X $battery.Y
        Start-Sleep -Milliseconds 900
    }

    # Start search: the same popups window, renamed "Kaleo Dock search"
    # while it holds search, which takes the keyboard on purpose.
    $search = Get-DockButton '^Search$'
    Send-Click $search.X $search.Y
    Wait-Until -TimeoutMs 5000 -What 'search open' -Condition {
        $h = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock search')
        $h -ne [IntPtr]::Zero -and (Test-PanelShown $h)
    } | Out-Null
    Start-Sleep -Milliseconds 600
    Write-Inventory 'search open' $dockPid
    [KaleoCi.Front]::keybd_event(0x1B, 0, 0, [UIntPtr]::Zero)
    [KaleoCi.Front]::keybd_event(0x1B, 0, 2, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 600
} catch {
    Note "probe stopped: $($_.Exception.Message) at $($_.InvocationInfo.ScriptLineNumber)"
} finally {
    $notepads | Stop-Process -Force -ErrorAction SilentlyContinue
    $dockExe = Get-Process kaleo-dock-bench -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($dockExe) { Start-Process -FilePath $dockExe.Path -ArgumentList '--quit' -Wait }
    if ($backdrop) { $backdrop | Stop-Process -Force -ErrorAction SilentlyContinue }
    Set-AnimationEffects $animationWas
    $summary -join "`n" | Out-File -Append $env:GITHUB_STEP_SUMMARY
    $summary -join "`n" | Out-File (Join-Path $OutDir 'report.md')
}
