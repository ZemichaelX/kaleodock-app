# Edit dock (KD-417, docs/edit-dock-and-alt-tab.md) on a real Windows
# desktop, filmed: open it from the dock's menu, put an app and a widget in,
# drag one of each in from the panel, move an app and a widget, take some
# out with the minus, three times Undo, Done, restart: the dock is as it was
# left. The same with Hide on Always over a maximised window. Then the
# keyboard alone, what closes it and what doesn't, a Scene change, the
# dock's memory a minute after Done, and Windows' taskbar when the dock is
# ended with the panel open.
#
# The mouse and the keys are real input. What changed is read from
# settings.json, where every change is saved as it is made; what is on
# screen from the windows themselves and through UI Automation. Film.cs
# films all of it, and every frame is judged: the panel opens once, at its
# final size, and stands still until it closes, and the dock is never out of
# sight. A step whose frames are blank or have a hole in them says NOT
# JUDGED, which fails the job: nothing is passed that wasn't seen.
#
# It is in parts, each with a start of its own (Start-Part): one that throws
# ends only itself, and the next begins with a dock at the bottom in M. A
# move is judged by the order it was made in, not by one that was hoped for,
# so a move that fails isn't carried on into the steps after it. Front.cs
# keeps which window was in front, for a panel that goes by itself (KD-628).
#
# The film goes to $OutDir (film.html plays it, frame by frame if wanted),
# the pictures go there and into the log as KALEO_SHOT lines.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$OutDir,
    # One part alone: a regex for its name, such as 'taken out of the dock keeps'.
    [string]$Only = ''
)
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
. "$PSScriptRoot\Memory.ps1"
. "$PSScriptRoot\FullWindow.ps1"
Add-Type -AssemblyName System.Drawing
Add-Type -Path (Join-Path $PSScriptRoot 'Frames.cs'), (Join-Path $PSScriptRoot 'Film.cs'), (Join-Path $PSScriptRoot 'Front.cs')
Add-Type -Namespace KaleoCi -Name EditKeys -MemberDefinition @'
[DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, System.UIntPtr extra);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfoW(uint action, uint param, string value, uint flags);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern System.IntPtr SendMessageTimeoutW(System.IntPtr hwnd, uint msg, System.UIntPtr wparam, string lparam, uint flags, uint timeout, out System.UIntPtr result);
'@

$Title = 'Kaleo Dock Edit dock'
$DockTitle = 'Kaleo Dock'
$OpenMs = 250    # from the press to the panel on screen: Edit dock's own limit, the other panels have 200
$FirstMs = 278   # the only exception, let through on 28 Dec 2026: the very first opening after a start, on these slow machines
$HoleMs = 250    # a longer time between two frames wasn't seen
$MemoryMB = 10   # over what it was before the panel was first opened

New-Item -ItemType Directory -Force -Path $OutDir, (Join-Path $OutDir 'film') | Out-Null
$settingsFile = Join-Path $script:DataDir 'settings.json'
$script:failures = [Collections.Generic.List[string]]::new()
$script:notJudged = [Collections.Generic.List[string]]::new()
$script:film = [Collections.Generic.List[object]]::new()
$script:camera = $null
$script:front = New-Object KaleoCi.Front
$script:dock = $null; $script:run = $null; $script:openedIn = 0; $script:other = $null; $script:full = $null

function Assert([bool]$Condition, [string]$What) {
    if ($Condition) { Write-Host "  ok   $What" } else { Write-Host "  FAIL $What"; $script:failures.Add($What) }
}
function Write-NotJudged([string]$What) { Write-Host "  NOT JUDGED $What"; $script:notJudged.Add($What) }

# Which windows were in front since the last look, the newest $Most of them.
function Write-Front([int]$Most = 14) {
    $changes = @($script:front.Cut())
    foreach ($line in @($changes | Select-Object -Last $Most)) { Write-Host "  front | $line" }
    Write-Host "  front | now $([KaleoCi.Front]::Now())"
}

# --- the mouse and the keys

$LeftDown = 0x0002; $LeftUp = 0x0004
function Send-Button([uint32]$What) { [KaleoCi.Native]::mouse_event($What, 0, 0, 0, [UIntPtr]::Zero) }

function Send-Keys([byte[]]$Keys) {
    $extended = { param($key) if ($key -eq 0x5B -or $key -eq 0x5D -or ($key -ge 0x25 -and $key -le 0x28)) { 1 } else { 0 } }
    foreach ($key in $Keys) { [KaleoCi.EditKeys]::keybd_event($key, 0, (& $extended $key), [UIntPtr]::Zero); Start-Sleep -Milliseconds 30 }
    $up = [byte[]]$Keys.Clone()
    [array]::Reverse($up)
    foreach ($key in $up) { [KaleoCi.EditKeys]::keybd_event($key, 0, ((& $extended $key) -bor 2), [UIntPtr]::Zero); Start-Sleep -Milliseconds 30 }
}
$Esc = [byte[]]@(0x1B); $Enter = [byte[]]@(0x0D); $Tab = [byte[]]@(0x09); $F6 = [byte[]]@(0x75); $MenuKey = [byte[]]@(0x5D)
$CtrlZ = [byte[]]@(0x11, 0x5A); $AltShiftRight = [byte[]]@(0x12, 0x10, 0x27); $AltShiftLeft = [byte[]]@(0x12, 0x10, 0x25)

function Send-Text([string]$Text) {
    foreach ($ch in $Text.ToUpperInvariant().ToCharArray()) { Send-Keys @([byte][char]$ch) }
}

# Presses at $From, goes to $To as a hand does, rests there, and lets go;
# -Held runs while it rests.
function Move-ByHand($From, $To, [scriptblock]$Held = $null) {
    Send-PointerTo $From.X $From.Y
    Start-Sleep -Milliseconds 200
    Send-Button $LeftDown
    Start-Sleep -Milliseconds 60
    foreach ($step in 1..24) {
        $part = $step / 24
        Send-PointerTo ([int]($From.X + ($To.X - $From.X) * $part)) ([int]($From.Y + ($To.Y - $From.Y) * $part))
        Start-Sleep -Milliseconds 16
    }
    Start-Sleep -Milliseconds 500
    try { if ($Held) { & $Held } } finally { Send-Button $LeftUp }
}

# --- what is on screen

$Uia = [Windows.Automation.AutomationElement]
$Tree = [Windows.Automation.TreeScope]
$Kinds = [Windows.Automation.ControlType]

function Get-Window([string]$Name) { [KaleoCi.Native]::FindWindowW([NullString]::Value, $Name) }
function Test-PanelOpen { [KaleoCi.Film]::Of($Title).Seen }

function Get-Parts([string]$Window, $Kind) {
    $hwnd = Get-Window $Window
    if ($hwnd -eq [IntPtr]::Zero) { return @() }
    $of = New-Object Windows.Automation.PropertyCondition($Uia::ControlTypeProperty, $Kind)
    return @($Uia::FromHandle($hwnd).FindAll($Tree::Descendants, $of))
}

function Get-Centre($Element) {
    $r = $Element.Current.BoundingRectangle
    return [pscustomobject]@{ X = [int]($r.X + $r.Width / 2); Y = [int]($r.Y + $r.Height / 2); Width = [int]$r.Width; Height = [int]$r.Height }
}

function Wait-Part([string]$Window, $Kind, [string]$Pattern, [int]$TimeoutMs = 5000) {
    $script:part = $null
    Wait-Until -TimeoutMs $TimeoutMs -What "/$Pattern/ in '$Window'" -Condition {
        $script:part = Get-Parts $Window $Kind | Where-Object { $_.Current.Name -match $Pattern } | Select-Object -First 1
        $null -ne $script:part
    } | Out-Null
    return $script:part
}

function Get-TileNames { @(Get-Parts $Title $Kinds::Button | ForEach-Object { $_.Current.Name } | Where-Object { $_ -match ', (not )?in the dock$' }) }

# A tile of the panel, scrolled into view, where it then stands.
function Get-Tile([string]$Name, [string]$State = '(not )?in the dock') {
    $tile = Wait-Part $Title $Kinds::Button "^$([regex]::Escape($Name)), $State$"
    $tile.GetCurrentPattern([Windows.Automation.ScrollItemPattern]::Pattern).ScrollIntoView()
    $script:tile = $tile
    $script:tileAt = $null
    Wait-Until -TimeoutMs 3000 -What "$Name at rest in the panel" -Condition {
        $before = $script:tileAt
        $script:tileAt = Get-Centre $script:tile
        $panel = [KaleoCi.Film]::Of($Title)
        Start-Sleep -Milliseconds 60
        $null -ne $before -and $before.X -eq $script:tileAt.X -and $before.Y -eq $script:tileAt.Y -and
            $script:tileAt.X -gt $panel.Left -and $script:tileAt.X -lt $panel.Right -and $script:tileAt.Y -gt $panel.Top -and $script:tileAt.Y -lt $panel.Bottom
    } | Out-Null
    return $script:tileAt
}

function Show-Shelf([string]$Name) {
    $radio = Wait-Part $Title $Kinds::RadioButton "^$Name$"
    $radio.GetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern).Select()
    Start-Sleep -Milliseconds 250
}

function Click-At($At) { Move-Pointer $At.X $At.Y; Send-Click $At.X $At.Y }
function Click-Panel([string]$Button) { Click-At (Get-Centre (Wait-Part $Title $Kinds::Button "^$Button$")) }

# The dock's apps, or its widgets' tiles, left to right (top to bottom).
function Get-Slots([ValidateSet('Apps', 'Widgets')] [string]$Of) {
    $hwnd = Get-Window $DockTitle
    $named = New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, $Of)
    $list = $Uia::FromHandle($hwnd).FindAll($Tree::Descendants, $named) |
        Where-Object { $_.Current.ControlType -in $Kinds::List, $Kinds::Group } | Select-Object -First 1
    if ($null -eq $list) { return @() }
    $all = $list.FindAll($Tree::Children, [Windows.Automation.Condition]::TrueCondition)
    return @($all | Where-Object { $_.Current.Name -notmatch '^Take .* out of the dock$' } | ForEach-Object { Get-Centre $_ } |
            Where-Object { $_.Width -gt 24 -and $_.Height -gt 12 } | Sort-Object X, Y)
}
function Get-MinusNames { @(Get-Parts $DockTitle $Kinds::Button | ForEach-Object { $_.Current.Name } | Where-Object { $_ -match '^Take .* out of the dock$' }) }

# --- what is saved

function Read-Settings { try { Get-Content $settingsFile -Raw | ConvertFrom-Json } catch { $null } }
function Get-Pinned { @((Read-Settings).apps.pinned | ForEach-Object { $_.name }) }
function Get-Docked {
    $now = (Read-Settings).widgets
    return @(@($now.dock) | Where-Object { $null -ne $_ } | ForEach-Object { $id = $_; ($now.items | Where-Object id -eq $id).kind })
}
function Get-Saved { "$((Get-Pinned) -join ', ') | $((Get-Docked) -join ', ')" }
function Join-Dock([string[]]$Apps, [string[]]$Widgets) { "$($Apps -join ', ') | $($Widgets -join ', ')" }

function Assert-Saved([string]$Expected, [string]$What) {
    $right = $true
    try { Wait-Until -TimeoutMs 4000 -What $What -Condition { (Get-Saved) -eq $Expected } | Out-Null } catch { $right = $false }
    Assert $right "$What$(if (-not $right) { ": saved is '$(Get-Saved)', not '$Expected'" })"
}

# A move is judged by the order it was made in ($From): one whose end is
# the order it began with would be right without the move.
function Assert-Moved([string]$From, [string]$Expected, [string]$What) {
    if ($Expected -eq $From) { Write-NotJudged "${What}: that was the order before the move ('$From')"; return }
    Assert-Saved $Expected $What
    if ((Get-Saved) -eq $From) { Write-Host '  note: the order is the one from before the move, nothing moved' }
}

function Set-Settings([scriptblock]$Change) {
    $now = Read-Settings
    & $Change $now
    Set-Content -Path $settingsFile -Value ($now | ConvertTo-Json -Depth 12) -Encoding utf8NoBOM
    Start-Sleep -Milliseconds 1500
}

# --- the film and the pictures

function Save-Pixels([byte[]]$Bytes, [int]$Width, [int]$Height, [string]$Path) {
    $format = [Drawing.Imaging.PixelFormat]::Format32bppRgb
    $bitmap = New-Object Drawing.Bitmap $Width, $Height, $format
    $data = $bitmap.LockBits((New-Object Drawing.Rectangle 0, 0, $Width, $Height), [Drawing.Imaging.ImageLockMode]::WriteOnly, $format)
    [Runtime.InteropServices.Marshal]::Copy($Bytes, 0, $data.Scan0, $Bytes.Length)
    $bitmap.UnlockBits($data)
    $bitmap.Save($Path, [Drawing.Imaging.ImageFormat]::Jpeg)
    $bitmap.Dispose()
}

# Runs one step on film, and judges its frames. $Panel is what the panel
# does meanwhile: 'opens' (once, and then stands still), 'stays', 'closes'
# (and doesn't come back), or 'away'.
function Step([string]$Name, [ValidateSet('opens', 'stays', 'closes', 'away')] [string]$Panel, [scriptblock]$Body) {
    Write-Host "== $Name"
    if ($Panel -in 'stays', 'closes' -and -not (Test-PanelOpen)) {
        Assert $false "${Name}: the panel was open before it"
        Write-Front
        try { Open-Edit "again, for: $Name" } catch { Write-NotJudged "${Name}: the panel wasn't open for it ($($_.Exception.Message))"; return }
    }
    [void]$script:camera.Cut()
    [void]$script:front.Cut()
    $since = Get-LogLength
    try { & $Body } catch {
        Assert $false "${Name}: $($_.Exception.Message)"
        # What there was instead, for whoever has only this log.
        (Read-LogSince $since) -split "`n" | Where-Object { $_.Trim() } | Select-Object -Last 25 | ForEach-Object { Write-Host "  log | $($_.Trim())" }
        Write-Host "  the keyboard is on '$(try { $Uia::FocusedElement.Current.Name } catch { '' })'"
        Write-Front
        $script:failed++
        Save-Picture "failed-$($script:failed)-$($Name.ToLowerInvariant() -replace '[^a-z0-9]+', '-')"
    }
    Start-Sleep -Milliseconds 400
    # What the next step begins with, whatever became of this one.
    if (Get-Pinned) { $script:apps = @(Get-Pinned); $script:tiles = @(Get-Docked) }
    $shots = $script:camera.Cut()
    $hole = [math]::Round([KaleoCi.Film]::LongestGap($shots))
    $blank = @($shots | Where-Object Blank).Count
    foreach ($shot in $shots) {
        if (-not $shot.Pixels) { continue }
        $file = 'film/{0:d5}.jpg' -f $script:film.Count
        Save-Pixels $shot.Pixels $script:camera.Width $script:camera.Height (Join-Path $OutDir $file)
        $script:film.Add([ordered]@{ file = $file; at = [math]::Round($shot.At); step = $Name; panel = "$($shot.Panel)"; dock = "$($shot.Dock)" })
    }
    Write-Host "  film: $($shots.Count) frames, $(@($shots | Where-Object Pixels).Count) of them new, longest $hole ms between two"
    if ($shots.Count -lt 5) { Write-NotJudged "${Name}: only $($shots.Count) frames"; return }
    if ($blank) { Write-NotJudged "${Name}: $blank blank frames"; return }
    if ($hole -gt $HoleMs) { Write-NotJudged "${Name}: $hole ms went unseen"; return }
    $places = @([KaleoCi.Film]::Places($shots))
    $right = switch ($Panel) {
        'opens' { $places.Count -le 2 -and $places[-1] -ne 'not seen' -and ($places.Count -eq 1 -or $places[0] -eq 'not seen') }
        'stays' { $places.Count -eq 1 -and $places[0] -ne 'not seen' }
        'closes' { $places.Count -eq 2 -and $places[1] -eq 'not seen' }
        'away' { $places.Count -eq 1 -and $places[0] -eq 'not seen' }
    }
    Assert $right "${Name}: the panel $Panel in every frame ($($places -join ' -> '))"
    if (-not $right) { Write-Front }
    if ($Panel -ne 'away' -and $script:dockStays) {
        $gone = @($shots | Where-Object { -not $_.Dock.Seen }).Count
        Assert ($gone -eq 0) "${Name}: the dock is there in every frame$(if ($gone) { " (not in $gone)" })"
    }
}
$script:dockStays = $true
$script:failed = 0

function Save-Picture([string]$Name) {
    $screen = Get-MonitorRect (Get-Window $DockTitle)
    $bitmap = New-Object Drawing.Bitmap ($screen.Right - $screen.Left), ($screen.Bottom - $screen.Top)
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    $graphics.CopyFromScreen($screen.Left, $screen.Top, 0, 0, $bitmap.Size)
    $graphics.Dispose()
    $bitmap.Save((Join-Path $OutDir "$Name.png"), [Drawing.Imaging.ImageFormat]::Png)
    $bitmap.Dispose()
    Write-Host "  shot $Name"
}

function Write-Shots {
    Get-ChildItem $OutDir -Filter '*.png' | Sort-Object Name | ForEach-Object {
        $data = [Convert]::ToBase64String([IO.File]::ReadAllBytes($_.FullName))
        $size = 12000
        $count = [Math]::Ceiling($data.Length / $size)
        for ($i = 0; $i -lt $count; $i++) {
            Write-Host "KALEO_SHOT $($_.BaseName) $($i + 1)/$count $($data.Substring($i * $size, [Math]::Min($size, $data.Length - $i * $size)))"
        }
    }
}

function Write-Film {
    $frames = $script:film | ConvertTo-Json -Compress -AsArray
    $page = @"
<!doctype html><meta charset="utf-8"><title>Edit dock on Windows</title>
<style>body{margin:16px;font:14px system-ui;background:#16181d;color:#e6e6ea}img{max-width:100%;display:block}input[type=range]{width:100%}button,select{font:inherit}</style>
<p><button id="play">Play</button> <button id="back">Back</button> <button id="next">Next</button> <select id="step"></select> <span id="say"></span></p>
<input id="at" type="range" min="0" value="0"><img id="frame" alt="">
<script>
const F=$frames,g=(i)=>document.getElementById(i);let n=0,t=0;
g('at').max=F.length-1;
F.forEach((f,i)=>{if(!i||F[i-1].step!==f.step)g('step').add(new Option(f.step,i))});
function show(i){n=Math.max(0,Math.min(F.length-1,i));const f=F[n];g('frame').src=f.file;g('at').value=n;g('say').textContent=(n+1)+' of '+F.length+', '+(f.at/1000).toFixed(2)+' s, '+f.step+'. Panel: '+f.panel}
function run(){if(n>=F.length-1){stop();return}const wait=Math.min(1000,Math.max(16,F[n+1].at-F[n].at));t=setTimeout(()=>{show(n+1);run()},wait)}
function stop(){clearTimeout(t);t=0;g('play').textContent='Play'}
g('play').onclick=()=>{if(t)stop();else{g('play').textContent='Pause';run()}};
g('back').onclick=()=>{stop();show(n-1)};g('next').onclick=()=>{stop();show(n+1)};
g('at').oninput=(e)=>{stop();show(+e.target.value)};g('step').onchange=(e)=>{stop();show(+e.target.value)};
show(0);
</script>
"@
    Set-Content -Path (Join-Path $OutDir 'film.html') -Value $page -Encoding utf8NoBOM
    Write-Host "film.html: $($script:film.Count) pictures"
}

# --- opening it

# Right-clicks the dock's empty glass, presses "Edit dock" and says how long
# after the press the panel stood on screen.
function Open-Edit([string]$What = 'Edit dock') {
    $at = Get-DockEmptyPoint
    $since = Get-LogLength
    $rows = @(Open-ContextMenu $at.X $at.Y)
    $first = @($rows | Where-Object { $_ -ne 'Restart to update' -and $_ -notmatch '^Restart to update' })[0]
    Assert ($first -eq 'Edit dock') "${What}: the menu's first row is Edit dock ($($rows -join ' | '))"
    # Where the menu shows the row now: UI Automation can still have it where
    # the menu before stood, and a press there only closes this one (KD-437).
    [void](Move-ToMenuRow 'Edit dock')
    $clock = [Diagnostics.Stopwatch]::StartNew()
    Send-Button $LeftDown
    Send-Button $LeftUp
    # Seen on screen, and the app says that it has shown it: one look alone
    # can say "there" while the window is only being got ready (lane 3, run
    # 52010264370). The time is the first look that both agree on.
    $took = -1; $shown = $false
    while (-not $shown -and $clock.ElapsedMilliseconds -lt 5000) {
        if (Test-PanelOpen) {
            $took = $clock.ElapsedMilliseconds
            $shown = (Read-LogSince $since) -match 'panels: shown.* kind=Edit\b' -and (Test-PanelOpen)
        }
        if (-not $shown) { [Threading.Thread]::Sleep(1) }
    }
    if (-not $shown) { throw "the panel did not come$(if ($took -ge 0) { ', though something was seen in its place' })" }
    Write-Host "OPENED $What after $took ms"
    (Read-LogSince $since) -split "`n" | Where-Object { $_ -match 'panels: ' } | ForEach-Object { Write-Host "  log | $($_.Trim())" }
    $first = $script:openedIn -ne $script:run.Process.Id
    $script:openedIn = $script:run.Process.Id
    $most = if ($first) { $FirstMs } else { $OpenMs }
    Assert ($took -le $most) "${What}: on screen $took ms after the press (at most $most$(if ($first) { ", the exception for the first opening after a start; else $OpenMs" }))"
    # Its page has drawn what is in it.
    Wait-Until -TimeoutMs 8000 -What 'the tiles' -Condition { @(Get-TileNames).Count -gt 0 } | Out-Null
}

function Assert-Place([string]$Edge) {
    $panel = [KaleoCi.Film]::Of($Title)
    $glass = Get-DockGlassRect
    # The dock's own: this script began before the scale was set, and Windows
    # keeps telling it the one it began with.
    $scale = [KaleoCi.Native]::GetDpiForWindow((Get-Window $DockTitle)) / 96
    $work = Get-WorkArea
    $gap = Get-GapToGlass $Edge $glass $panel
    Assert ([math]::Abs($gap - 12 * $scale) -le 1) "on the $Edge edge it is 12 px from the glass ($([math]::Round($gap / $scale, 1)))"
    $along = if ($Edge -in 'top', 'bottom') { (($panel.Left + $panel.Right) - ($glass.Left + $glass.Right)) / 2 } else { (($panel.Top + $panel.Bottom) - ($glass.Top + $glass.Bottom)) / 2 }
    Assert ([math]::Abs($along) -le 2) "and centred on it (off by $along px)"
    $wide = ($panel.Right - $panel.Left) / $scale; $high = ($panel.Bottom - $panel.Top) / $scale
    $screen = Get-MonitorRect (Get-Window $DockTitle)
    Assert ([math]::Abs($wide - 720) -le 1) "720 px wide ($([math]::Round($wide)))"
    Assert ($high -le 461 -and $high -le 0.6 * ($screen.Bottom - $screen.Top) / $scale + 1) "at most 460 px and 60% of the screen high ($([math]::Round($high)))"
    Write-Host "  work area $($work | Out-String -NoNewline)"
}

function Set-Look([ValidateSet('light', 'dark')] [string]$Tone, [bool]$Transparent = $true) {
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
    $light = [int]($Tone -eq 'light')
    foreach ($name in 'AppsUseLightTheme', 'SystemUsesLightTheme') { Set-ItemProperty -Path $key -Name $name -Value $light -Type DWord }
    Set-ItemProperty -Path $key -Name EnableTransparency -Value ([int]$Transparent) -Type DWord
    $result = [UIntPtr]::Zero
    [void][KaleoCi.EditKeys]::SendMessageTimeoutW([IntPtr]0xFFFF, 0x001A, [UIntPtr]::Zero, 'ImmersiveColorSet', 2, 5000, [ref]$result)
    $path = Join-Path ([IO.Path]::GetTempPath()) "kaleo-edit-$Tone.bmp"
    $bitmap = New-Object Drawing.Bitmap 1920, 1200
    $g = [Drawing.Graphics]::FromImage($bitmap)
    $from, $to = if ($Tone -eq 'light') { '#EDE6DA', '#B9D3E8' } else { '#141820', '#3A2C4A' }
    $whole = New-Object Drawing.Rectangle 0, 0, 1920, 1200
    $g.FillRectangle((New-Object Drawing.Drawing2D.LinearGradientBrush($whole, [Drawing.ColorTranslator]::FromHtml($from), [Drawing.ColorTranslator]::FromHtml($to), 30.0)), $whole)
    $random = New-Object Random 7
    $colours = if ($Tone -eq 'light') { '#F2B134', '#E5604B', '#5FA8D3', '#F7F5F0' } else { '#5FA8D3', '#0B0D11', '#7E57C2', '#2E4057' }
    foreach ($i in 0..50) {
        $size = $random.Next(40, 320)
        $brush = New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb(150, [Drawing.ColorTranslator]::FromHtml($colours[$i % $colours.Count])))
        $g.FillEllipse($brush, $random.Next(-100, 1920), $random.Next(-100, 1200), $size, $size)
        $brush.Dispose()
    }
    $g.Dispose()
    $bitmap.Save($path, [Drawing.Imaging.ImageFormat]::Bmp)
    $bitmap.Dispose()
    [void][KaleoCi.EditKeys]::SystemParametersInfoW(0x0014, 0, $path, 3) # SPI_SETDESKWALLPAPER
    Start-Sleep -Seconds 2
}

function Start-Camera {
    # Everything the dock and the panel use, at any edge: the whole screen.
    $screen = Get-MonitorRect (Get-Window $DockTitle)
    $script:camera = New-Object KaleoCi.Film+Camera $screen.Left, $screen.Top, ($screen.Right - $screen.Left), ($screen.Bottom - $screen.Top), $Title, $DockTitle
}
function Stop-Camera { if ($script:camera) { $script:camera.Dispose(); $script:camera = $null } }

function Close-Edit {
    foreach ($try in 1..3) {
        if (-not (Test-PanelOpen)) { return }
        Send-Keys $Esc
        Start-Sleep -Milliseconds 500
    }
}

# --- parts, each with a start of its own

# A part that wasn't asked for ends here, before anything is started.
function Assert-Asked([string]$Name) { if ($Only -and $Name -notmatch $Only) { throw 'not asked for' } }

function Start-Edited {
    $since = Get-LogLength
    $script:run = Start-Dock $script:dock
    $script:sinceStart = $since
    Wait-Until -TimeoutMs 20000 -What 'panels ready' -Condition { (Read-LogSince $script:sinceStart) -match 'panels ready' } | Out-Null
    Start-Sleep -Seconds 8
}

function Start-Part([string]$Name) {
    Assert-Asked $Name
    $script:section = $Name
    $script:sectionLog = Get-LogLength
    Write-Host "=== $Name"
    $script:dockStays = $true
    if (-not $script:run -or $script:run.Process.HasExited) { Start-Edited }
    if (Test-MenuShown) { Send-Keys $Esc; Start-Sleep -Milliseconds 400 }
    Close-Edit
    if ($script:camera) { [void]$script:camera.Cut() }
    [void]$script:front.Cut()
    $script:was = Get-Saved
}

# What a part threw, and all put back for the next one.
function Stop-Part($Thrown) {
    if ($Thrown.Exception.Message -eq 'not asked for') { return }
    Send-Button $LeftUp
    Assert $false "$($script:section): $($Thrown.Exception.Message)"
    Write-Host $Thrown.ScriptStackTrace
    Write-Front
    (Read-LogSince $script:sectionLog) -split "`n" | Where-Object { $_ -match 'panels|edit dock|menus|widgets|shortcut' } | Select-Object -Last 30 | ForEach-Object { Write-Host "  log | $($_.Trim())" }
    $script:failed++
    try { Save-Picture "failed-$($script:failed)-$($script:section.ToLowerInvariant() -replace '[^a-z0-9]+', '-')" } catch { Write-Host "  no picture: $($_.Exception.Message)" }
    if ($script:full) { Stop-FullWindow $script:full; $script:full = $null }
    if ($script:other) { Stop-Process -Id $script:other.Id -Force -ErrorAction SilentlyContinue; $script:other = $null }
    if ($script:run -and -not $script:run.Process.HasExited) {
        try { Stop-Dock $script:dock $script:run.Process } catch {
            Assert $false "$($script:section): it quits after that ($($_.Exception.Message))"
            Stop-Process -Id $script:run.Process.Id -Force -ErrorAction SilentlyContinue
            Start-Sleep -Seconds 3
        }
    }
    $script:run = $null
    Stop-LeftDocks
    try {
        Set-Settings { param($s) foreach ($one in @{ edge = 'bottom'; size = 'm'; hide = 'never' }.GetEnumerator()) { $s.dock | Add-Member -NotePropertyName $one.Key -NotePropertyValue $one.Value -Force } }
    } catch { Assert $false "$($script:section): the settings can be read after that ($($_.Exception.Message))" }
}

# --- the run

try { $dock = Find-InstalledDock } catch { $dock = $null }
if (-not $dock) {
    $null = Install-Dock $Installer
    $dock = Find-InstalledDock
}
Invoke-WarmUpIfSkipped $dock
$original = Get-DisplayResolution
$animated = Get-AnimationEffects
# Not every machine has 1920 x 1200. At 1024 x 768 the dock has no room for
# its widgets: they are behind "+6", where no step finds them.
foreach ($size in @(1920, 1200), @(1920, 1080)) { if ((Set-DisplayResolution $size[0] $size[1]) -eq 0) { break } }
$now = Get-DisplayResolution
Write-Host "the screen: $($now.Width) x $($now.Height)"
if ($now.Width -lt 1920) { throw "Windows gives no screen of 1920 across here ($($now.Width) x $($now.Height))" }
Set-DisplayScale 125
Set-Look 'dark'
Set-AnimationEffects $true
try {
    $env:KALEO_LOG = 'debug'
    try {
    Assert-Asked 'Put in, move, take out, undo'
    $script:section = 'Put in, move, take out, undo'
    $script:sectionLog = Get-LogLength
    $run = Start-Dock $dock
    Wait-Until -TimeoutMs 20000 -What 'panels ready' -Condition { (Read-LogSince 0) -match 'panels ready' } | Out-Null
    Start-Sleep -Seconds 60
    $before = Get-MemorySample 'before Edit dock was opened' $run.Process.Id 60
    Start-Camera

    # Something to work with: three apps and two widgets, put in here too.
    $script:apps = @(); $script:more = @()
    Step 'Open from the menu' 'opens' {
        Open-Edit 'the first time'
        Start-Sleep -Milliseconds 1200
        Assert-Place 'bottom'
        $outside = @(Get-TileNames | Where-Object { $_ -match ', not in the dock$' } | ForEach-Object { $_ -replace ', not in the dock$' })
        $known = 'Character Map', 'Paint', 'Calculator', 'Notepad', 'Task Manager', 'Event Viewer', 'Registry Editor', 'Services', 'Resource Monitor', 'Disk Cleanup', 'Command Prompt', 'Control Panel'
        $script:more = @($known | Where-Object { $_ -in $outside })
        Write-Host "  $(@(Get-TileNames).Count) apps; to work with: $($script:more -join ', ')"
        Assert ($script:more.Count -ge 5) 'five apps that are not in the dock yet are in the list'
    }
    Step 'Put in what the rest works with' 'stays' {
        foreach ($name in $script:more[0..2]) { Click-At (Get-Tile $name 'not in the dock'); Start-Sleep -Milliseconds 300 }
        Show-Shelf 'Widgets'
        foreach ($name in 'CPU', 'Week number') { Click-At (Get-Tile $name 'not in the dock'); Start-Sleep -Milliseconds 300 }
        Wait-Until -TimeoutMs 4000 -What 'two widgets in the dock' -Condition { (Get-Docked) -contains 'weekNumber' } | Out-Null
    }
    Step 'Done' 'closes' { Click-Panel 'Done' }

    $apps = @(Get-Pinned); $widgets = @(Get-Docked)
    Write-Host "  the dock: $(Get-Saved)"
    $start = Get-Saved
    $new, $dragged = $script:more[3], $script:more[4]

    Step 'Open again' 'opens' { Open-Edit 'again'; Start-Sleep -Milliseconds 1200 }
    Step 'Add an app' 'stays' {
        Click-At (Get-Tile $new 'not in the dock')
        $script:apps = @($apps) + $new
        Assert-Saved (Join-Dock $script:apps $widgets) "$new goes behind the last pinned one"
        [void](Wait-Part $Title $Kinds::Button "^$([regex]::Escape($new)), in the dock$")
        Assert $true 'and its tile says so'
        Assert ("Take $new out of the dock" -in (Get-MinusNames)) 'and it has a minus'
    }
    $one = Join-Dock $script:apps $widgets
    Step 'Add a widget' 'stays' {
        Show-Shelf 'Widgets'
        Click-At (Get-Tile 'Uptime' 'not in the dock')
        $script:tiles = @($widgets) + 'uptime'
        Assert-Saved (Join-Dock $script:apps $script:tiles) 'Uptime goes behind the last widget'
        $now = (Read-Settings).widgets
        $up = $now.items | Where-Object kind -eq 'uptime'
        Assert ($up.x -eq -1 -and $up.y -eq -1) "and is only in the dock, not on the desktop ($($up.x), $($up.y))"
    }
    $two = Join-Dock $script:apps $script:tiles
    Step 'Drag an app in from the panel' 'stays' {
        Show-Shelf 'Apps'
        $before = Get-Saved
        $from = Get-Tile $dragged 'not in the dock'
        $slots = @(Get-Slots 'Apps')
        $to = [pscustomobject]@{ X = [int](($slots[0].X + $slots[1].X) / 2); Y = $slots[0].Y }
        Move-ByHand $from $to { Save-Picture '5-drag-in-dark' }
        $script:apps = @($script:apps[0], $dragged) + @($script:apps[1..($script:apps.Count - 1)])
        Assert-Moved $before (Join-Dock $script:apps $script:tiles) "$dragged lands between the first two, where it was let go"
    }
    Step 'Drag a widget in from the panel' 'stays' {
        Show-Shelf 'Widgets'
        $before = Get-Saved
        $from = Get-Tile 'Disk space' 'not in the dock'
        $slots = @(Get-Slots 'Widgets')
        $to = [pscustomobject]@{ X = [int]($slots[0].X - $slots[0].Width / 4); Y = $slots[0].Y }
        Move-ByHand $from $to
        $script:tiles = @('diskSpace') + $script:tiles
        Assert-Moved $before (Join-Dock $script:apps $script:tiles) 'Disk space lands in front of the first widget'
    }
    Step 'Let one go beside the dock' 'stays' {
        $was = Get-Saved
        $from = Get-Tile 'Memory' 'not in the dock'
        $panel = [KaleoCi.Film]::Of($Title)
        Move-ByHand $from ([pscustomobject]@{ X = $panel.Left - 120; Y = $panel.Top + 60 })
        Start-Sleep -Milliseconds 800
        Assert-Saved $was 'let go anywhere else, nothing changes'
    }
    Step 'Move an app in the dock' 'stays' {
        $before = Get-Saved
        $slots = @(Get-Slots 'Apps')
        Move-ByHand $slots[0] ([pscustomobject]@{ X = $slots[2].X + 4; Y = $slots[2].Y })
        $a = $script:apps
        $script:apps = @($a[1], $a[2], $a[0]) + @($a[3..($a.Count - 1)])
        Assert-Moved $before (Join-Dock $script:apps $script:tiles) "$($a[0]) goes behind the next two"
    }
    # That press was in the icon's exact middle, which the minus's 24 px to
    # hit reach (KD-623). The lower left is the icon's alone, and the minus
    # itself is a drag too once the press on it moves.
    Step 'Move the third one by its lower left' 'stays' {
        $before = Get-Saved
        $slots = @(Get-Slots 'Apps')
        $from = $slots[2]; $in = [int]($from.Width / 5)
        Move-ByHand ([pscustomobject]@{ X = $from.X - $in; Y = $from.Y + $in }) ([pscustomobject]@{ X = $slots[0].X - $in - 4; Y = $slots[0].Y + $in })
        $a = $script:apps
        $script:apps = @($a[2], $a[0], $a[1]) + @($a[3..($a.Count - 1)])
        Assert-Moved $before (Join-Dock $script:apps $script:tiles) "$($a[2]) goes in front of the two before it"
    }
    Step 'Move an app by its minus' 'stays' {
        $before = Get-Saved
        $a = $script:apps
        $minus = Get-Centre (Wait-Part $DockTitle $Kinds::Button "^Take $([regex]::Escape($a[0])) out of the dock$")
        $slots = @(Get-Slots 'Apps')
        Move-ByHand $minus ([pscustomobject]@{ X = $minus.X + ($slots[2].X - $slots[0].X) + 4; Y = $minus.Y })
        $script:apps = @($a[1], $a[2], $a[0]) + @($a[3..($a.Count - 1)])
        Assert-Moved $before (Join-Dock $script:apps $script:tiles) "$($a[0]) goes behind the next two, and is not taken out"
    }
    Step 'Move a widget in the dock' 'stays' {
        $before = Get-Saved
        $slots = @(Get-Slots 'Widgets')
        $last = $slots[-1]
        Move-ByHand $last ([pscustomobject]@{ X = $slots[0].X; Y = $slots[0].Y })
        $t = $script:tiles
        $script:tiles = @($t[-1]) + @($t[0..($t.Count - 2)])
        Assert-Moved $before (Join-Dock $script:apps $script:tiles) "$($t[-1]) goes to the front"
    }
    $undo = @(Get-Saved)
    Step 'Press the minus of a widget' 'stays' {
        Click-At (Get-Centre (Wait-Part $DockTitle $Kinds::Button '^Take Disk space out of the dock$'))
        $script:tiles = @($script:tiles | Where-Object { $_ -ne 'diskSpace' })
        Assert-Saved (Join-Dock $script:apps $script:tiles) 'Disk space is out of the dock'
        Assert (-not ((Read-Settings).widgets.items | Where-Object kind -eq 'diskSpace')) 'and nowhere else'
    }
    $undo += Get-Saved
    Step 'Press the minus of an app' 'stays' {
        Click-At (Get-Centre (Wait-Part $DockTitle $Kinds::Button "^Take $([regex]::Escape($new)) out of the dock$"))
        $script:apps = @($script:apps | Where-Object { $_ -ne $new })
        Assert-Saved (Join-Dock $script:apps $script:tiles) "$new is out of the dock"
    }
    $undo += Get-Saved
    Step 'And of one more' 'stays' {
        Click-At (Get-Centre (Wait-Part $DockTitle $Kinds::Button "^Take $([regex]::Escape($dragged)) out of the dock$"))
        $script:apps = @($script:apps | Where-Object { $_ -ne $dragged })
        Assert-Saved (Join-Dock $script:apps $script:tiles) "$dragged is out of the dock"
    }
    Step 'Undo, three times' 'stays' {
        Click-Panel 'Undo'
        Assert-Saved $undo[2] 'Undo has the last app back in its place'
        Send-Keys $CtrlZ
        Assert-Saved $undo[1] 'Ctrl+Z has the app before it back'
        Click-Panel 'Undo'
        Assert-Saved $undo[0] 'and the widget, that was only in the dock'
    }
    Step 'Press an icon while editing' 'stays' {
        $windows = @(Get-Process | Where-Object { $_.MainWindowHandle -ne [IntPtr]::Zero }).Count
        $was = Get-Saved
        Click-At (@(Get-Slots 'Apps')[0])
        Click-At (@(Get-Slots 'Widgets')[0])
        Start-Sleep -Milliseconds 1500
        Assert (@(Get-Process | Where-Object { $_.MainWindowHandle -ne [IntPtr]::Zero }).Count -le $windows) 'it opens nothing'
        Assert-Saved $was 'and changes nothing'
    }
    Step 'Done, with all of it' 'closes' { Click-Panel 'Done' }
    Assert (@(Get-MinusNames).Count -eq 0) 'no minus is left in the dock'
    $left = Get-Saved
    Write-Host "  left as: $left"

    $clock = [Diagnostics.Stopwatch]::StartNew()
    Step 'After Done' 'away' { Start-Sleep -Seconds 1 }

    # The film of a minute at rest would be the camera's own work.
    Stop-Camera
    Start-Sleep -Milliseconds ([math]::Max(0, 60000 - $clock.ElapsedMilliseconds))
    $after = Get-MemorySample '60 s after Done' $run.Process.Id 60
    # Not $more: that is the list of apps, which the pictures still need.
    $grown = [math]::Round($after.PrivateWsMB - $before.PrivateWsMB, 1)
    Write-Host "MEMORY $($before.PrivateWsMB) MB before, $($after.PrivateWsMB) MB a minute after Done"
    if ($before.PrivateWsMB -le 0 -or $after.PrivateWsMB -le 0) { Write-NotJudged 'memory: Windows gave no reading' }
    else { Assert ($grown -le $MemoryMB) "a minute after Done its memory is back ($grown MB over what it was, at most $MemoryMB)" }
    Assert ($after.Processes -le $before.Processes) "no process more than before ($($before.Processes), then $($after.Processes))"

    Stop-Dock $dock $run.Process
    Start-Edited
    Assert-Saved $left 'after a restart the dock is as it was left'
    Assert (@(Get-Slots 'Widgets').Count -eq @(Get-Docked).Count) "and draws its $(@(Get-Docked).Count) widgets"
    } catch { Stop-Part $_ }
    if (-not $script:run) { Start-Edited }
    if (-not $script:camera) { Start-Camera }

    # The keyboard alone: the dock's shortcut, the menu key, and on from there.
    $shortcut = (Read-LogSince 0) -split "`n" | Where-Object { $_ -match 'shortcut: focuses the dock' } | Select-Object -Last 1
    $keys = if ("$shortcut" -match 'Ctrl\+Win\+Alt\+D') { [byte[]](0x11, 0x5B, 0x12, 0x44) } else { [byte[]](0x5B, 0x12, 0x44) }
    function Get-Focused { try { $Uia::FocusedElement.Current.Name } catch { '' } }
    function Wait-Focused([string]$Pattern, [string]$What) {
        $script:focused = ''
        Wait-Until -TimeoutMs 3000 -What $What -Condition { $script:focused = Get-Focused; $script:focused -match $Pattern } | Out-Null
        return $script:focused
    }
    # The menu key opens the menu of what has the keyboard, and it stays. The
    # web view tells the page of that key twice, going down and coming up,
    # and the second closed the menu again (KD-489): so once as a tap and
    # once held until the menu is there, and the same with Shift+F10.
    function Send-MenuKey([int]$HeldMs, [switch]$ShiftF10) {
        $hold = if ($ShiftF10) { 0x79 } else { 0x5D }
        $more = if ($ShiftF10) { 0 } else { 1 }
        if ($ShiftF10) { [KaleoCi.EditKeys]::keybd_event(0x10, 0, 0, [UIntPtr]::Zero) }
        [KaleoCi.EditKeys]::keybd_event($hold, 0, $more, [UIntPtr]::Zero)
        Start-Sleep -Milliseconds $HeldMs
        [KaleoCi.EditKeys]::keybd_event($hold, 0, ($more -bor 2), [UIntPtr]::Zero)
        if ($ShiftF10) { [KaleoCi.EditKeys]::keybd_event(0x10, 0, 2, [UIntPtr]::Zero) }
    }
    # The dock's shortcut puts the keyboard on the app in front, or on the
    # first after Start and Search, and Tab stops at either end of the dock
    # (src/dock/keysStay.ts): Start is behind it. So first to the dock's
    # front, then on from there. Says which way it went.
    $BackTab = [byte[]]@(0x10, 0x09)
    function Set-KeyboardOn([string]$Name) {
        Send-Keys $keys
        Start-Sleep -Milliseconds 400
        $now = Get-Focused
        $went = @($now)
        foreach ($way in $BackTab, $Tab) {
            $same = 0
            foreach ($i in 1..60) {
                if ($now -eq $Name -or $same -ge 2) { break }
                Send-Keys $way
                Start-Sleep -Milliseconds 80
                $next = Get-Focused
                if ($next -eq $now) { $same++ } else { $same = 0; $went += $next }
                $now = $next
            }
        }
        return $went -join ' > '
    }
    function Test-MenuKey([string]$On, [string]$Name) {
        foreach ($way in 'a tap', 'held', 'Shift+F10') {
            $case = "the menu key on $On, $way"
            # Nothing here is judged by its film.
            [void]$script:camera.Cut()
            $went = Set-KeyboardOn $Name
            if ((Get-Focused) -ne $Name) { Write-NotJudged "${case}: the keyboard didn't get to '$Name' (it went $went)"; continue }
            $since = Get-LogLength
            Send-MenuKey $(if ($way -eq 'held') { 800 } else { 40 }) -ShiftF10:($way -eq 'Shift+F10')
            $came = try { [void](Wait-Menu $since); $true } catch { $false }
            Start-Sleep -Milliseconds 700
            $stays = $came -and (Test-MenuShown)
            Assert $stays "${case}: the menu $(if ($stays) { 'opens and stays' } elseif ($came) { 'went again by itself' } else { 'did not open' })"
            if (-not $stays) { (Read-LogSince $since) -split "`n" | Where-Object { $_ -match 'menus: ' } | ForEach-Object { Write-Host "  log | $($_.Trim())" } }
            Send-Keys $Esc
            Start-Sleep -Milliseconds 400
            if (Test-MenuShown) { Assert $false "${case}: Esc closes it" }
        }
    }
    # The first of them that isn't Start or Search.
    function Get-FirstName([string]$Of) {
        $named = New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, $Of)
        $list = $Uia::FromHandle((Get-Window $DockTitle)).FindAll($Tree::Descendants, $named) |
            Where-Object { $_.Current.ControlType -in $Kinds::List, $Kinds::Group } | Select-Object -First 1
        if ($null -eq $list) { return '' }
        # What the keyboard can be on: an app's button, or a widget's tile.
        $takes = New-Object Windows.Automation.PropertyCondition($Uia::IsKeyboardFocusableProperty, $true)
        $pinned = @(Get-Pinned)[0]
        $names = @($list.FindAll($Tree::Descendants, $takes) | ForEach-Object { $_.Current.Name })
        if ($Of -eq 'Apps') { $names = @($names | Where-Object { $pinned -and $_ -match "^$([regex]::Escape($pinned))\b" }) }
        return "$($names | Select-Object -First 1)"
    }
    try {
    Start-Part 'The menu key'
    Test-MenuKey 'Start' 'Start'
    foreach ($of in 'Apps', 'Widgets') {
        $name = Get-FirstName $of
        $what = if ($of -eq 'Apps') { 'an app' } else { 'a widget' }
        if ($name) { Test-MenuKey "$what ($name)" $name } else { Write-NotJudged "the menu key on ${what}: UI Automation names none in the dock" }
    }
    [void]$script:camera.Cut()
    } catch { Stop-Part $_ }

    try {
    Start-Part 'By keyboard'
    Step 'By keyboard: open' 'opens' {
        # To Start, whose menu is the dock's.
        Write-Host "  the keyboard went $(Set-KeyboardOn 'Start')"
        [void](Wait-Focused '^Start$' 'the keyboard on Start')
        Send-Keys $MenuKey
        [void](Wait-Menu)
        $row = Wait-Focused '^(Edit dock|Restart to update.*)$' 'the menu''s first row'
        if ($row -ne 'Edit dock') { Send-Keys ([byte[]]@(0x28)); [void](Wait-Focused '^Edit dock$' 'Edit dock') }
        Send-Keys $Enter
        [void](Wait-Focused '^Search apps and widgets$' 'the keyboard in the search field')
        Assert $true 'the menu key on Start opens the menu, Enter opens the panel, and the search field has the keyboard'
    }
    # Red without KD-489's mend. The rest of the keyboard's way is judged all
    # the same, in a panel the mouse opened.
    if (-not (Test-PanelOpen)) {
        if (Test-MenuShown) { Send-Keys $Esc; Start-Sleep -Milliseconds 400 }
        Step 'By keyboard: the panel, opened by mouse for the rest' 'opens' {
            Open-Edit 'for the keyboard'
            [void](Wait-Focused '^Search apps and widgets$' 'the keyboard in the search field')
        }
    }
    $was = Get-Saved
    Step 'By keyboard: find, in and out' 'stays' {
        Send-Text 'memory'
        [void](Wait-Part $Title $Kinds::Button '^Memory, not in the dock$')
        foreach ($i in 1..8) { if ((Get-Focused) -match ', (not )?in the dock$') { break }; Send-Keys $Tab; Start-Sleep -Milliseconds 120 }
        foreach ($i in 1..12) { if ((Get-Focused) -match '^Memory, ') { break }; Send-Keys ([byte[]]@(0x27)); Start-Sleep -Milliseconds 120 }
        [void](Wait-Focused '^Memory, not in the dock$' 'the keyboard on Memory')
        Send-Keys $Enter
        [void](Wait-Focused '^Memory, in the dock$' 'Memory says it is in the dock')
        Assert ((Get-Docked) -contains 'memory') 'Enter puts it in'
        Send-Keys $Enter
        [void](Wait-Focused '^Memory, not in the dock$' 'Memory says it is out again')
        Assert-Saved $was 'and takes it out'
    }
    Step 'By keyboard: move in the dock' 'stays' {
        Send-Keys $F6
        $first = @(Get-Pinned)[0]
        foreach ($i in 1..40) { if ((Get-Focused) -match "^$([regex]::Escape($first))\b") { break }; Send-Keys $Tab; Start-Sleep -Milliseconds 80 }
        [void](Wait-Focused "^$([regex]::Escape($first))\b" "the keyboard on $first in the dock")
        Send-Keys $AltShiftRight
        $a = @(Get-Pinned)
        Wait-Until -TimeoutMs 3000 -What 'the app moved' -Condition { @(Get-Pinned)[1] -eq $first } | Out-Null
        Assert $true "Alt+Shift+Right moves $first"
        Send-Keys $AltShiftLeft
        Assert-Saved $was 'and Alt+Shift+Left back'
        Send-Keys $F6
    }
    Step 'By keyboard: Esc clears the search' 'stays' {
        [void](Wait-Focused '.' 'the keyboard back in the panel')
        Send-Keys $Esc
        Wait-Until -TimeoutMs 3000 -What 'the whole list again' -Condition { @(Get-TileNames).Count -gt 5 } | Out-Null
    }
    Step 'By keyboard: Esc closes it' 'closes' { Send-Keys $Esc }
    } catch { Stop-Part $_ }

    # What closes it, and what doesn't.
    try {
    Start-Part 'A Scene, with the panel open'
    Step 'Open for a Scene' 'opens' { Open-Edit 'for a Scene'; Start-Sleep -Milliseconds 600 }
    Step 'Another Scene comes on' 'stays' {
        Send-Keys ([byte[]]@(0x12, 0x31)) # Alt+1
        Wait-Until -TimeoutMs 10000 -What 'a Scene is on' -Condition { (Read-Settings).scenes.on } | Out-Null
        $scene = (Read-Settings).scenes.on
        Start-Sleep -Milliseconds 1500
        [void](Wait-Part $Title $Kinds::Text "^$scene$")
        Assert $true "it stays open and says whose dock it shows ($scene)"
        $first = @(Get-Pinned)[0]
        if ($first) { [void](Wait-Part $Title $Kinds::Button "^$([regex]::Escape($first)), in the dock$") }
        Send-Keys ([byte[]]@(0x12, 0x30)) # Alt+0
        Wait-Until -TimeoutMs 10000 -What 'the Desktop is back' -Condition { -not (Read-Settings).scenes.on } | Out-Null
        Start-Sleep -Milliseconds 1500
        Assert-Saved $was 'and the Desktop''s dock is as it was'
    }
    } catch { Stop-Part $_ }

    try {
    Start-Part 'Another app'
    $clicks = Join-Path $OutDir 'other-app.log'
    $other = Start-Backdrop '#3A5A78' -ClickLog $clicks
    Step 'Open over another app' 'opens' { Open-Edit 'over another app'; Start-Sleep -Milliseconds 600 }
    Step 'Press in the other app' 'closes' { Send-Click 60 200 }
    Close-Edit
    Stop-Process -Id $other.Id -Force; $other = $null
    Start-Sleep -Milliseconds 800
    } catch { Stop-Part $_ }

    try {
    Start-Part 'A full screen'
    Step 'Open for a full screen' 'opens' { Open-Edit 'for a full screen'; Start-Sleep -Milliseconds 600 }
    $script:dockStays = $false # A full-screen app covers the dock too.
    Step 'An app takes the whole screen' 'closes' { $script:full = Start-FullWindow }
    if ($script:full) { Stop-FullWindow $script:full; $script:full = $null }
    $script:dockStays = $true
    Start-Sleep -Seconds 2
    } catch { Stop-Part $_ }

    # The same with Hide on Always, over a maximised window.
    try {
    Start-Part 'Hide on Always'
    Set-Settings { param($s) $s.dock | Add-Member -NotePropertyName hide -NotePropertyValue 'always' -Force }
    # One with a title bar: a backdrop without one that is maximised takes the
    # whole screen, and the dock is right to stay away. With words on it, so
    # a frame without the dock isn't one colour.
    $other = Start-Process pwsh -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-File', (Join-Path $PSScriptRoot 'ColourWindow.ps1'), '-Color', '#3A5A78', '-Ink', '#E6E6EA'
    Wait-Until -TimeoutMs 20000 -What 'a maximised window' -Condition { (Get-Window 'Kaleo CI window') -ne [IntPtr]::Zero } | Out-Null
    Start-Sleep -Milliseconds 1500
    $screen = Get-MonitorRect (Get-Window $DockTitle)
    function Show-HiddenDock {
        Send-PointerTo ([int](($screen.Left + $screen.Right) / 2)) ($screen.Bottom - 1)
        Wait-Until -TimeoutMs 4000 -What 'the hidden dock to come out' -Condition { [KaleoCi.Film]::Of($DockTitle).Seen -and (Get-DockGlassRect).Bottom -lt $screen.Bottom } | Out-Null
        Start-Sleep -Milliseconds 500
    }
    $script:dockStays = $false
    Step 'Hide on Always: open' 'opens' { Show-HiddenDock; Open-Edit 'with Hide on Always'; Start-Sleep -Milliseconds 600 }
    $script:dockStays = $true
    Step 'Hide on Always: the pointer is elsewhere' 'stays' {
        Send-PointerTo 100 100
        Start-Sleep -Seconds 3
        Assert ([KaleoCi.Film]::Of($DockTitle).Seen) 'the dock stays out while it is edited'
    }
    Step 'Hide on Always: add, take out, undo' 'stays' {
        Show-Shelf 'Widgets'
        Click-At (Get-Tile 'Memory' 'not in the dock')
        Wait-Until -TimeoutMs 4000 -What 'Memory in the dock' -Condition { (Get-Docked) -contains 'memory' } | Out-Null
        Start-Sleep -Milliseconds 500
        if ('Take Memory out of the dock' -in (Get-MinusNames)) {
            Click-At (Get-Centre (Wait-Part $DockTitle $Kinds::Button '^Take Memory out of the dock$'))
            Assert-Saved $was 'the minus takes it out'
        } else {
            # Without room in the dock it is behind the "+2" tile, which has no minus: out by its tile in the panel.
            Write-Host '  note: no room for Memory, it is behind the tile for the rest'
            Click-At (Get-Tile 'Memory' 'in the dock')
            Assert-Saved $was 'its tile in the panel takes it out'
        }
        Send-Keys $CtrlZ
        Wait-Until -TimeoutMs 4000 -What 'Memory back' -Condition { (Get-Docked) -contains 'memory' } | Out-Null
        Send-Keys $CtrlZ
        Assert-Saved $was 'and Undo has all as it was'
    }
    $script:dockStays = $false
    Step 'Hide on Always: Done' 'closes' {
        Click-Panel 'Done'
        Send-PointerTo 100 100
        Wait-Until -TimeoutMs 5000 -What 'the dock to hide again' -Condition { -not [KaleoCi.Film]::Of($DockTitle).Seen } | Out-Null
        Assert $true 'the dock hides again once the panel has closed'
    }
    Step 'Hide on Always: open once more' 'opens' { Show-HiddenDock; Open-Edit 'before the end'; Start-Sleep -Milliseconds 600 }

    # Never without a taskbar: the dock is ended with the panel open.
    Stop-Camera
    Write-Host '== End the dock with the panel open'
    Stop-Process -Id $run.Process.Id -Force
    $back = $true
    try { Wait-Until -TimeoutMs 10000 -What "Windows' taskbar" -Condition { (Test-TaskbarVisible) -and -not (Get-TaskbarAutoHide) } | Out-Null } catch { $back = $false }
    Assert $back "Windows' taskbar is back, as it was"
    Assert-Saved $was 'and nothing of the dock is lost'
    Stop-Process -Id $other.Id -Force; $other = $null
    Start-Sleep -Seconds 3
    Stop-LeftDocks
    Set-Settings { param($s) $s.dock | Add-Member -NotePropertyName hide -NotePropertyValue 'never' -Force }

    } catch { Stop-Part $_ }

    # What the user wrote or set in a widget is there again: after Undo, and
    # after Done, a restart and adding it once more.
    try {
    Start-Part 'What a widget taken out of the dock keeps'
    # What it judges, in order, so that a part that ends early says by name
    # what is still open (KD-636).
    $script:toKeep = [Collections.Generic.List[string]]@(
        'the four are in the dock', 'before', 'the four are out of the dock, and noted', 'Undo has the four back', 'and they are the same ones',
        'after Undo', 'the four are out again', 'pressed again in the panel they are in the dock', 'and they are the same ones after that', 'pressed again',
        'the four are out once more', 'after Done', 'after a restart', 'and the four are still out of the dock', 'added again they are in the dock',
        'and they are the same ones once more', 'added again', 'out before the dock is ended', 'after End task', 'added after End task they are in the dock',
        'and they are the same ones after End task', 'added after End task', 'out for the pictures')
    $script:went = 0
    $keepers = [ordered]@{ quickNote = 'Quick note'; todos = 'To-dos'; timer = 'Timer'; alarm = 'Alarm' }
    $widgetsFile = Join-Path (Split-Path $settingsFile) 'widgets.json'
    function Get-Kept([string]$Key) { try { (Get-Content $widgetsFile -Raw | ConvertFrom-Json).$Key.value } catch { $null } }
    function Assert-Kept([string]$When) {
        [void]$script:toKeep.Remove($When)
        foreach ($one in $script:content.GetEnumerator()) {
            $now = Get-Kept $one.Key
            $missing = @($one.Value.Words | Where-Object { -not $now -or -not $now.Contains($_) })
            Assert ($missing.Count -eq 0) "${When}: $($one.Value.Name) has what was in it$(if ($missing) { " (not: $($missing -join ', '); it has '$now')" })"
        }
    }
    function Get-TakenOut { @((Read-Settings).takenOut | Where-Object { $_ } | ForEach-Object { $_.kind }) }
    function Wait-Docked([bool]$In, [string]$When) {
        $script:wanted = $In
        $right = $true
        try {
            Wait-Until -TimeoutMs 6000 -What $When -Condition {
                $docked = @(Get-Docked); $gone = @(Get-TakenOut)
                @($keepers.Keys | Where-Object { ($_ -in $docked) -eq $script:wanted -and ($_ -in $gone) -ne $script:wanted }).Count -eq 4
            } | Out-Null
        } catch { $right = $false }
        [void]$script:toKeep.Remove($When)
        Assert $right "$When$(if (-not $right) { ": the dock has $((Get-Docked) -join ', '); taken out are $((Get-TakenOut) -join ', ')" })"
    }
    function Assert-Same([string]$When) {
        [void]$script:toKeep.Remove($When)
        $now = Get-Ids
        Assert ($now -eq $ids) "$When$(if ($now -ne $ids) { " (was $ids, now $now)" })"
    }
    # The panel is open. It can go by itself while this script asks the page
    # something (KD-628): that is judged further down, not here, so it is
    # opened again and the part goes on, five times at most.
    function Resume-Panel([string]$For) {
        if (Test-PanelOpen) { return }
        $script:went++
        $byItself = @((Read-LogSince $script:sectionLog) -split "`n" | Where-Object { $_ -match 'Edit dock closed, (another app|it is not in front)' })
        if ($byItself.Count -ge $script:went) { Write-Host "  the panel went (KD-628), $($script:went) of at most 5, ${For}: $("$($byItself[-1])".Trim())" }
        else { Assert $false "${For}: the panel is still open, and it didn't go as in KD-628" }
        Write-Front 6
        if ($script:went -gt 5) { throw "the panel went more than five times, $For" }
        Open-Edit "again, $For"
    }
    # Every keeper in the dock, or out of it: only those that aren't yet are
    # pressed. The last tiles are behind "+3" in a full dock, so by the panel.
    function Set-Keepers([bool]$In, [string]$For) {
        $script:wanted = $In
        $state = if ($In) { 'not in the dock' } else { 'in the dock' }
        while ($true) {
            Resume-Panel $For
            $docked = @(Get-Docked)
            $left = @($keepers.Keys | Where-Object { ($_ -in $docked) -ne $In })
            if (-not $left.Count) { return }
            try {
                Show-Shelf 'Widgets'
                foreach ($kind in $left) {
                    $at = Get-Tile $keepers[$kind] $state
                    if (-not (Test-PanelOpen)) { break }
                    Click-At $at
                    # Saved as it is made, so a press that counted isn't made twice.
                    $script:pressed = $kind
                    Wait-Until -TimeoutMs 3000 -What "$kind to be saved" -Condition { ($script:pressed -in @(Get-Docked)) -eq $script:wanted } | Out-Null
                    Start-Sleep -Milliseconds 300
                }
            } catch { if (Test-PanelOpen) { throw } }
        }
    }
    function Close-ByDone([string]$For) {
        while ($true) {
            Start-Sleep -Milliseconds 700
            Resume-Panel $For
            try { Click-Panel 'Done' } catch { if (Test-PanelOpen) { throw } else { continue } }
            Start-Sleep -Milliseconds 700
            if (-not (Test-PanelOpen)) { return }
            throw "Done didn't close the panel, $For"
        }
    }
    function Get-Ids { $items = (Read-Settings).widgets.items; @($keepers.Keys | ForEach-Object { $kind = $_; ($items | Where-Object kind -eq $kind | Select-Object -Last 1).id }) -join ',' }
    Open-Edit 'to add the four'
    Set-Keepers $true 'to add the four'
    Wait-Docked $true 'the four are in the dock'
    Close-ByDone 'with the four in the dock'
    Start-Sleep -Seconds 2
    $ids = Get-Ids
    $timerId, $alarmId = ($ids -split ',')[2, 3]
    Stop-Dock $dock $run.Process
    # As if typed: the app's own copy of what the widgets keep, newer than theirs.
    $at = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
    $script:content = [ordered]@{
        'kd.notes.0' = @{ Name = 'Quick note'; Words = @('Call Sam'); Value = ConvertTo-Json @(@{ id = 1; text = 'Call Sam'; items = @(); edited = $at }) -Compress -Depth 5 }
        'kd.todos.0' = @{ Name = 'To-dos'; Words = @('Water the plants'); Value = ConvertTo-Json @(@{ id = 1; text = 'Water the plants'; due = $null; doneAt = $null }) -Compress -Depth 5 }
        "kd.timer.$timerId" = @{ Name = 'Timer'; Words = @('Pasta', "$at"); Value = ConvertTo-Json @(@{ id = 1; name = 'Pasta'; length = 7200000; since = $at; left = 7200000 }) -Compress -Depth 5 }
        "kd.alarms.$alarmId" = @{ Name = 'Alarm'; Words = @('Up early', '"at":420', '"on":true'); Value = ConvertTo-Json @{ list = @(@{ id = 1; at = 420; days = @(0, 1, 2, 3, 4, 5, 6); name = 'Up early'; on = $true; once = $null }); stopped = 0; snoozed = $null } -Compress -Depth 5 }
    }
    $file = if (Test-Path $widgetsFile) { Get-Content $widgetsFile -Raw | ConvertFrom-Json -AsHashtable } else { @{} }
    foreach ($one in $script:content.GetEnumerator()) { $file[$one.Key] = @{ at = $at; value = $one.Value.Value } }
    Set-Content -Path $widgetsFile -Value ($file | ConvertTo-Json -Depth 6 -Compress) -Encoding utf8NoBOM
    $run = Start-Dock $dock
    Start-Sleep -Seconds 8
    Assert-Kept 'before'
    Open-Edit 'to take the four out'
    # Undo knows only what was done since the panel was opened: all four are
    # taken out in one go, or put back and taken out once more.
    while ($true) {
        $before = $script:went
        Set-Keepers $false 'to take the four out'
        Start-Sleep -Milliseconds 700
        if ($script:went -eq $before -and (Test-PanelOpen)) { break }
        Set-Keepers $true 'to put the four back before Undo'
    }
    Wait-Docked $false 'the four are out of the dock, and noted'
    foreach ($time in 1..4) { Send-Keys $CtrlZ; Start-Sleep -Milliseconds 400 }
    Wait-Docked $true 'Undo has the four back'
    Assert-Same 'and they are the same ones'
    Assert-Kept 'after Undo'
    Set-Keepers $false 'to take the four out again'
    Wait-Docked $false 'the four are out again'
    Set-Keepers $true 'to press the four again'
    Wait-Docked $true 'pressed again in the panel they are in the dock'
    Assert-Same 'and they are the same ones after that'
    Assert-Kept 'pressed again'
    Set-Keepers $false 'to take the four out once more'
    Wait-Docked $false 'the four are out once more'
    Close-ByDone 'with the four out'
    Start-Sleep -Seconds 3
    Assert-Kept 'after Done'
    Stop-Dock $dock $run.Process
    $run = Start-Dock $dock
    Start-Sleep -Seconds 8
    Assert-Kept 'after a restart'
    Wait-Docked $false 'and the four are still out of the dock'
    Open-Edit 'to add the four after a restart'
    Set-Keepers $true 'to add the four after a restart'
    Wait-Docked $true 'added again they are in the dock'
    Assert-Same 'and they are the same ones once more'
    Start-Sleep -Seconds 2
    Assert-Kept 'added again'
    Save-Picture 'kept-added-again'
    # Out, and the dock is ended with the panel open.
    Set-Keepers $false 'to take the four out before the dock is ended'
    Wait-Docked $false 'out before the dock is ended'
    Resume-Panel 'before the dock is ended'
    Stop-Process -Id $run.Process.Id -Force
    Start-Sleep -Seconds 3
    Stop-LeftDocks
    $run = Start-Dock $dock
    Start-Sleep -Seconds 8
    Assert-Kept 'after End task'
    Open-Edit 'to add the four after End task'
    Set-Keepers $true 'to add the four after End task'
    Wait-Docked $true 'added after End task they are in the dock'
    Assert-Same 'and they are the same ones after End task'
    Start-Sleep -Seconds 2
    Assert-Kept 'added after End task'
    Set-Keepers $false 'to take the four out for the pictures'
    Wait-Docked $false 'out for the pictures'
    Close-ByDone 'with the four out for the pictures'
    Start-Sleep -Seconds 1
    } catch { Stop-Part $_ }
    if ($null -ne $script:toKeep) {
        Write-Host "KEPT $(23 - $script:toKeep.Count) of 23 steps judged; the panel went $($script:went) times"
        foreach ($step in $script:toKeep) { Write-NotJudged "What a widget taken out of the dock keeps: '$step'" }
    }

    # KD-628: with the last timer or alarm the desktop widgets' own window
    # goes, and once the panel went a third of a second later, "another app
    # came forward". In every other round this script asks the panel something
    # through UI Automation at that very time, as it did then, so the two can
    # be told apart.
    try {
    Start-Part 'Take the last widget out, twelve times (KD-628)'
    if ('alarm' -in @(Get-Docked) -or 'timer' -in @(Get-Docked)) { Write-Host "  note: the dock has one already: $(Get-Saved)" }
    Open-Edit 'for the last widget'
    Show-Shelf 'Widgets'
    $judged = 0
    foreach ($round in 1..12) {
        $asks = $round % 2 -eq 0
        $what = "round $round, $(if ($asks) { 'asked right after' } else { 'left alone' })"
        try {
            if (-not (Test-PanelOpen)) { Open-Edit "for $what"; Show-Shelf 'Widgets' }
            $script:roundLog = Get-LogLength
            Click-At (Get-Tile 'Alarm' 'not in the dock')
            Wait-Until -TimeoutMs 6000 -What 'the widgets'' window' -Condition { (Read-LogSince $script:roundLog) -match 'widgets: window made' } | Out-Null
            Start-Sleep -Milliseconds 1500
            $at = Get-Tile 'Alarm' 'in the dock'
            $script:roundLog = Get-LogLength
            [void]$script:front.Cut()
            Click-At $at
            Start-Sleep -Milliseconds 300
            if ($asks) { try { Show-Shelf 'Widgets' } catch { Write-Host "  note: $($_.Exception.Message)" } }
            Start-Sleep -Milliseconds 1700
            $log = Read-LogSince $script:roundLog
            if ($log -notmatch 'widgets: window closed, none out') { Write-NotJudged "${what}: the widgets' window didn't go" }
            else {
                $judged++
                $stays = Test-PanelOpen
                Assert $stays "${what}: the panel stays when the last widget is taken out"
                if (-not $stays) { $log -split "`n" | Where-Object { $_.Trim() } | ForEach-Object { Write-Host "  log | $($_.Trim())" } }
            }
        } catch { Assert $false "${what}: $($_.Exception.Message)" }
        Write-Front
    }
    Write-Host "LAST WIDGET $judged of 12 rounds judged"
    if ($judged -lt 10) { Write-NotJudged "the last widget: only $judged rounds" }
    } catch { Stop-Part $_ }

    # What a program that reads the screen does (a screen reader, a writing
    # helper, dictation): it presses or focuses something by UI Automation,
    # and the page's own window comes to the front for 2 to 5 ms (run
    # 52210602359). Edit dock took that for another app whenever it looked
    # just then. The other panels and the menus close when Windows says that
    # their window isn't the active one any more; whether it says so then is
    # judged here too. Forty times each, and after them a click into another
    # app, which has to close each of them all the same.
    try {
    Start-Part 'Pressed by a screen reader, forty times (KD-628)'
    $control = 'Kaleo Dock Control Center'
    $icon = @(Get-Slots 'Apps')[0]
    $surfaces = @(
        @{
            Name = 'Edit dock'; Does = 'presses'; Is = { Test-PanelOpen }
            Open = { Open-Edit 'for a screen reader' }
            Act = {
                $shelf = Wait-Part $Title $Kinds::RadioButton "^$(if ($press % 2) { 'Widgets' } else { 'Apps' })$"
                $shelf.GetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern).Select()
            }
        }
        @{
            # Only focused: a press there would change a setting of Windows'.
            Name = 'Control Center'; Does = 'focuses'; Is = { [KaleoCi.Film]::Of($control).Seen }
            Open = {
                Click-At (Get-Centre (Wait-Part $DockTitle $Kinds::Button '^(Ethernet|Wi-Fi|Internet)'))
                Wait-Until -TimeoutMs 4000 -What 'Control Center' -Condition { [KaleoCi.Film]::Of($control).Seen } | Out-Null
            }
            Act = { Set-NextFocus @(Get-Parts $control $Kinds::Button) }
        }
        @{
            Name = "an app's menu"; Does = 'focuses'; Is = { Test-MenuShown }
            Open = { [void](Open-ContextMenu $icon.X $icon.Y) }
            Act = { Set-NextFocus @(Get-MenuRows) }
        }
    )
    function Set-NextFocus($Of) {
        $can = @($Of | Where-Object { $_.Current.IsKeyboardFocusable })
        if (-not $can.Count) { throw 'nothing in it takes the focus' }
        $can[$press % $can.Count].SetFocus()
    }
    foreach ($surface in $surfaces) {
        $name = $surface.Name
        $script:surface = $surface
        try {
            $gone = @(); $met = 0; $done = 0; $notes = @()
            foreach ($press in 1..40) {
                if (-not (& $surface.Is)) { & $surface.Open; Start-Sleep -Milliseconds 700 }
                [void]$script:front.Cut()
                $since = Get-LogLength
                try { & $surface.Act; $done++ } catch { $notes += $_.Exception.Message }
                Start-Sleep -Milliseconds 400
                $changes = @($script:front.Cut())
                if (@($changes | Where-Object { $_ -match ", in '" }).Count) { $met++ }
                if (-not (& $surface.Is)) {
                    $gone += $press
                    if ($gone.Count -le 5) {
                        $changes | Select-Object -Last 6 | ForEach-Object { Write-Host "  front | $_" }
                        (Read-LogSince $since) -split "`n" | Where-Object { $_ -match 'panels: |menus: ' } | ForEach-Object { Write-Host "  log | $($_.Trim())" }
                    }
                }
            }
            $notes | Group-Object | ForEach-Object { Write-Host "  note: $($_.Count) times: $($_.Name)" }
            Write-Host "SCREEN READER ${name}: $done of 40 $($surface.Does), the page's own window came to the front in $met, it closed in $($gone.Count)"
            if ($done -lt 30) { Write-NotJudged "$name and a screen reader: only $done of 40 $($surface.Does)" }
            elseif (-not $met -and -not $gone.Count) { Write-NotJudged "$name and a screen reader: the page's own window never came to the front" }
            Assert ($gone.Count -eq 0) "$name stays when a screen reader $($surface.Does) something in it$(if ($gone.Count) { " (gone after $($gone -join ', '))" })"
            # And another app still closes it.
            if (& $surface.Is) { Send-Keys $Esc; Start-Sleep -Milliseconds 500 }
            $script:other = Start-Backdrop '#3A5A78'
            & $surface.Open
            Start-Sleep -Milliseconds 700
            if (-not (& $surface.Is)) { Write-NotJudged "a click into another app, with ${name}: it wasn't open" }
            else {
                [void]$script:front.Cut()
                Send-Click 60 200
                $closed = try { Wait-Until -TimeoutMs 1500 -What "$name to close" -Condition { -not (& $script:surface.Is) } | Out-Null; $true } catch { $false }
                Assert $closed "a click into another app closes $name"
                if (-not $closed) { Write-Front 6 }
            }
        } catch {
            Assert $false "a screen reader and ${name}: $($_.Exception.Message)"
            Write-Host $_.ScriptStackTrace
        }
        if ($script:other) { Stop-Process -Id $script:other.Id -Force -ErrorAction SilentlyContinue; $script:other = $null; Start-Sleep -Milliseconds 800 }
        if (& $surface.Is) { Send-Keys $Esc; Start-Sleep -Milliseconds 500 }
    }
    } catch { Stop-Part $_ }

    # The other way out: the menu of a tile that is only in the dock.
    try {
    Start-Part 'Unpin from dock'
    $at = [array]::IndexOf(@(Get-Docked), 'uptime')
    $slots = @(Get-Slots 'Widgets')
    if ($at -lt 0 -or $at -ge $slots.Count) { Write-NotJudged 'Unpin from dock: Uptime has no tile to press' }
    else {
        $id = ((Read-Settings).widgets.items | Where-Object kind -eq 'uptime').id
        [void](Open-ContextMenu $slots[$at].X $slots[$at].Y)
        Invoke-MenuItem 'Unpin from dock'
        Start-Sleep -Seconds 1
        $noted = (Read-Settings).takenOut | Where-Object kind -eq 'uptime'
        Assert ($noted.id -eq $id -and 'uptime' -notin @(Get-Docked)) "Unpin from dock notes Uptime by its number (was $id, noted $($noted.id))"
        Open-Edit 'to add Uptime'
        Show-Shelf 'Widgets'
        Click-At (Get-Tile 'Uptime' 'not in the dock')
        Start-Sleep -Seconds 1
        $now = ((Read-Settings).widgets.items | Where-Object kind -eq 'uptime').id
        Assert ($now -eq $id) "and added again it is the same one (was $id, now $now)"
        Click-Panel 'Done'
        Start-Sleep -Seconds 1
    }
    } catch { Stop-Part $_ }

    # The dock's list of widgets without room (KD-639, found by the owner):
    # Claude Code's sign was black, and a row whose tile does nothing had a
    # button's look. In L the last ones have no room. Stopwatch is there as
    # the row that does light up: without it "no light" would prove nothing.
    function Get-ListRow([string]$Name) {
        $script:listName = $Name; $script:listAt = $null
        Wait-Until -TimeoutMs 3000 -What "the row $Name at rest in the list" -Condition {
            $before = $script:listAt
            $row = Get-MenuRows | Where-Object { $_.Current.Name -match "^$($script:listName)(,|$)" } | Select-Object -First 1
            $script:listAt = if ($row) { $row.Current.BoundingRectangle }
            $menu = Get-WindowRect (Get-MenuWindow)
            $null -ne $before -and $null -ne $script:listAt -and -not $script:listAt.IsEmpty -and $before -eq $script:listAt -and
                $script:listAt.Top -ge $menu.Top - 1 -and $script:listAt.Bottom -le $menu.Bottom + 1
        } | Out-Null
        return $script:listAt
    }
    function Move-ToRow($Row) { Move-Pointer ([int]($Row.X + $Row.Width / 2)) ([int]($Row.Y + $Row.Height / 2)); Start-Sleep -Milliseconds 500 }
    # The middle colour of the row's bare ground, left of its sign.
    function Get-RowGround($Row) {
        $scale = $Row.Height / 32
        $picture = Get-ScreenBitmap ([int]($Row.X + 5 * $scale)) ([int]($Row.Y + 10 * $scale)) ([int](4 * $scale)) ([int](12 * $scale))
        try {
            $all = foreach ($x in 0..($picture.Width - 1)) { foreach ($y in 0..($picture.Height - 1)) { $picture.GetPixel($x, $y) } }
            return @('R', 'G', 'B' | ForEach-Object { $part = $_; ($all | Measure-Object -Property $part -Average).Average })
        } finally { $picture.Dispose() }
    }
    # How much brighter or darker it gets with the pointer on it.
    function Get-RowLight([string]$Name) {
        Move-Pointer 4 200; Start-Sleep -Milliseconds 500
        $row = Get-ListRow $Name
        $off = Get-RowGround $row
        Move-ToRow $row
        $on = Get-RowGround $row
        return [math]::Round((0..2 | ForEach-Object { [math]::Abs($on[$_] - $off[$_]) } | Measure-Object -Maximum).Maximum, 1)
    }
    function Open-List {
        if (Test-MenuShown) { Send-Keys $Esc; Start-Sleep -Milliseconds 600 }
        $since = Get-LogLength
        Click-At (Get-Centre (Wait-Part $DockTitle $Kinds::Button '^More widgets, \d+' 10000))
        [void](Wait-Menu $since)
        Start-Sleep -Milliseconds 400
    }
    foreach ($tone in 'dark', 'light') {
        $kept = $null
        try {
        Assert-Asked "Widgets without room, $tone"
        Stop-Camera
        if ($script:run -and -not $script:run.Process.HasExited) { Stop-Dock $dock $script:run.Process }
        $script:run = $null
        # Alone, this part comes before the dock has ever run: its first start writes the file.
        if (-not (Test-Path $settingsFile)) { Start-Edited; Stop-Dock $dock $script:run.Process; $script:run = $null }
        $kept = Get-Content $settingsFile -Raw
        Set-Look $tone
        $env:KALEO_BLUR = 'off'
        Set-Settings {
            param($s)
            $id = 900
            $items = @('cpu', 'memory', 'weekNumber', 'diskSpace', 'date', 'analogClock', 'quickNote', 'stickyNote', 'volume', 'stopwatch', 'claudeCode', 'networkSpeed', 'uptime' | ForEach-Object { $id++; [pscustomobject]@{ id = $id; kind = $_; size = 'S'; x = -1; y = -1 } })
            $s | Add-Member -NotePropertyName widgets -NotePropertyValue ([pscustomobject]@{ items = $items; dock = @($items.id); waiting = @($items.id) }) -Force
            $s.dock | Add-Member -NotePropertyName size -NotePropertyValue 'l' -Force
        }
        Start-Part "Widgets without room, $tone"
        Open-List
        Write-Host "  the list: $($script:menuItems -join ' | ')"
        foreach ($name in 'Stopwatch', 'Claude Code usage', 'Network speed', 'Uptime') {
            if (-not @($script:menuItems | Where-Object { $_ -match "^$name(,|$)" }).Count) { throw "$name has room in the dock, so it isn't in the list" }
        }
        $sign = Get-ListRow 'Claude Code usage'
        Move-Pointer 4 200; Start-Sleep -Milliseconds 500
        Save-Picture "9-list-$tone"

        # Its sign: 16 px, 12 px from the row's left. The mark fills about half of that.
        $scale = $sign.Height / 32
        $side = [int](16 * $scale)
        $picture = Get-ScreenBitmap ([int]($sign.X + 12 * $scale)) ([int]($sign.Y + 8 * $scale)) $side $side
        try {
            $all = foreach ($x in 0..($side - 1)) { foreach ($y in 0..($side - 1)) { $picture.GetPixel($x, $y) } }
            $own = @($all | Where-Object { [math]::Abs($_.R - 217) -le 30 -and [math]::Abs($_.G - 119) -le 30 -and [math]::Abs($_.B - 87) -le 30 }).Count
            $black = @($all | Where-Object { $_.R -le 12 -and $_.G -le 12 -and $_.B -le 12 }).Count
            $share = [math]::Round(100 * $own / $all.Count); $dark = [math]::Round(100 * $black / $all.Count)
            Write-Host "LIST ${tone}: Claude Code's sign is $share % in its own orange, $dark % black, the ground beside it $((Get-RowGround $sign | ForEach-Object { [math]::Round($_) }) -join ',')"
            Assert ($share -ge 20 -and $dark -lt 10) "Claude Code's sign has its own colour in the list, $tone ($share % of it, $dark % black)"
        } finally { $picture.Dispose() }

        $lit = Get-RowLight 'Stopwatch'
        $still = Get-RowLight 'Uptime'
        Save-Picture "9-list-on-uptime-$tone"
        Write-Host "LIST ${tone}: with the pointer on it Stopwatch's row changes by $lit of 255, Uptime's by $still"
        if ($lit -lt 2) { Write-NotJudged "no light on Uptime's row, ${tone}: Stopwatch's shows none either ($lit)" }
        else { Assert ($still -lt 1) "Uptime's row, which opens nothing, doesn't light up under the pointer, $tone ($still)" }

        $since = Get-LogLength
        $row = Get-ListRow 'Uptime'
        Send-Click ([int]($row.X + $row.Width / 2)) ([int]($row.Y + $row.Height / 2))
        Start-Sleep -Milliseconds 1000
        $stays = (Test-MenuShown) -and @(Get-MenuRows | Where-Object { $_.Current.Name -match '^Claude Code usage' }).Count -eq 1
        Assert $stays "a click on Uptime's row leaves the list open, $tone"
        Assert ((Read-LogSince $since) -notmatch 'menus: opened|panels: shown') "and opens nothing, $tone"

        if (-not $stays) { Open-List }
        $row = Get-ListRow 'Uptime'
        Send-Click ([int]($row.X + $row.Width / 2)) ([int]($row.Y + $row.Height / 2)) $true
        $menu = try { Wait-Until -TimeoutMs 4000 -What "Uptime's own menu" -Condition { (Test-MenuShown) -and @(Get-MenuRows | Where-Object { $_.Current.Name -eq 'Unpin from dock' }).Count -eq 1 } | Out-Null; $true } catch { $false }
        Assert $menu "a right-click on it opens its own menu, $tone"
        if ($menu) { Save-Picture "9-list-own-menu-$tone" }
        Send-Keys $Esc; Start-Sleep -Milliseconds 600

        $wifi = @(Get-NetAdapter -Physical -ErrorAction SilentlyContinue | Where-Object { "$($_.PhysicalMediaType)" -match '802\.11' }).Count
        if (-not $wifi) { Write-NotJudged "a click on Network speed, ${tone}: this machine has no Wi-Fi, only the owner's PC can show it" }
        else {
            Open-List
            $row = Get-ListRow 'Network speed'
            $script:frontWas = [KaleoCi.Native]::GetForegroundWindow()
            $script:ours = @((Get-MenuWindow), (Get-Window $DockTitle), [IntPtr]::Zero, $script:frontWas)
            Send-Click ([int]($row.X + $row.Width / 2)) ([int]($row.Y + $row.Height / 2))
            $came = try { Wait-Until -TimeoutMs 4000 -What "Windows' networks" -Condition { [KaleoCi.Native]::GetForegroundWindow() -notin $script:ours } | Out-Null; $true } catch { $false }
            Write-Host "  front | now $([KaleoCi.Front]::Now())"
            Assert $came "a click on Network speed opens Windows' networks, $tone"
            Save-Picture "9-list-network-$tone"
            Send-Keys $Esc
        }
        } catch { Stop-Part $_ } finally {
            if ($kept) {
                if (Test-MenuShown) { Send-Keys $Esc; Start-Sleep -Milliseconds 400 }
                if ($script:run -and -not $script:run.Process.HasExited) { Stop-Dock $dock $script:run.Process }
                $script:run = $null
                Set-Content -Path $settingsFile -Value $kept -Encoding utf8NoBOM -NoNewline
                Remove-Item Env:\KALEO_BLUR -ErrorAction SilentlyContinue
            }
        }
    }

    # The orchestrator's eight pictures, Dark and Light. The sixth is on the
    # left edge, the last is every other edge and size. Each is on its own.
    function Shoot([string]$What, [scriptblock]$Body) {
        Write-Host "== Picture: $What"
        [void]$script:front.Cut()
        $since = Get-LogLength
        try { & $Body } catch {
            Assert $false "${What}: $($_.Exception.Message)"
            Write-Host $_.ScriptStackTrace
            Write-Front
            (Read-LogSince $since) -split "`n" | Where-Object { $_ -match 'panels|edit dock|menus|placement|edge' } | Select-Object -Last 12 | ForEach-Object { Write-Host "  log | $($_.Trim())" }
            $script:failed++
            try { Save-Picture "failed-$($script:failed)-$($What -replace '[^a-z0-9]+', '-')" } catch { Write-Host "  no picture: $($_.Exception.Message)" }
        } finally {
            Send-Button $LeftUp
            if (Test-MenuShown) { Send-Keys $Esc; Start-Sleep -Milliseconds 400 }
            Close-Edit
        }
    }
    # On a side edge: the glass between the last app and what comes after it.
    function Get-SideEmptyPoint {
        $glass = Get-DockGlassRect
        $end = (@(Get-Slots 'Apps') | ForEach-Object { $_.Y + $_.Height / 2 } | Measure-Object -Maximum).Maximum
        $next = (@(Get-Slots 'Widgets') | ForEach-Object { $_.Y - $_.Height / 2 } | Measure-Object -Minimum).Minimum
        $x = [int](($glass.Left + $glass.Right) / 2)
        if ($null -ne $end -and $null -ne $next -and $next - $end -ge 4) { return [pscustomobject]@{ X = $x; Y = [int](($end + $next) / 2) } }
        # Between Start and the glass's own edge.
        return [pscustomobject]@{ X = $x; Y = $glass.Top + 5 }
    }
    foreach ($tone in 'dark', 'light') {
        try {
        Assert-Asked "Pictures, $tone"
        Stop-Camera
        if ($script:run -and -not $script:run.Process.HasExited) { Stop-Dock $dock $script:run.Process }
        $script:run = $null
        Set-Look $tone
        # These machines draw no blur, and there the dock is solid whatever
        # is chosen (KD-071), so all 24 pictures of run 52210602359 showed
        # Solid. They ask for the glass without its blur, as design.ps1's do.
        $env:KALEO_BLUR = 'off'
        Start-Part "Pictures, $tone"
        if ((Read-LogSince $script:sinceStart) -notmatch 'transparency effects: on, surfaces glass') { Write-NotJudged "pictures, ${tone}: the dock isn't glass, so they show Solid" }
        Shoot "the apps and an undo, $tone" {
            Open-Edit "pictures, $tone"
            Start-Sleep -Milliseconds 1200
            Move-Pointer 4 200
            Save-Picture "1-apps-$tone"
            $one = $script:more | Where-Object { $_ -notin @(Get-Pinned) -and $_ -ne 'Services' } | Select-Object -Last 1
            Click-At (Get-Tile $one 'not in the dock')
            $hover = Get-Tile 'Services'
            Move-Pointer $hover.X $hover.Y
            Start-Sleep -Milliseconds 500
            Save-Picture "2-hover-undo-$tone"
            Send-Keys $CtrlZ
            Assert-Saved $script:was "$one is out again after the picture"
        }
        Shoot "the widgets, $tone" {
            Open-Edit "the widgets, $tone"
            Show-Shelf 'Widgets'
            Move-Pointer 4 200
            Start-Sleep -Milliseconds 500
            Save-Picture "3-widgets-$tone"
            if ($tone -eq 'light') {
                $from = Get-Tile 'Memory' 'not in the dock'
                $slot = @(Get-Slots 'Widgets')[0]
                $panel = [KaleoCi.Film]::Of($Title)
                Send-PointerTo $from.X $from.Y; Start-Sleep -Milliseconds 200; Send-Button $LeftDown
                foreach ($step in 1..24) { Send-PointerTo ([int]($from.X + ($slot.X - $from.X) * $step / 24)) ([int]($from.Y + ($slot.Y - $from.Y) * $step / 24)); Start-Sleep -Milliseconds 16 }
                Start-Sleep -Milliseconds 500
                Save-Picture "5-drag-in-$tone"
                # Off the dock again, so nothing is changed.
                foreach ($step in 1..10) { Send-PointerTo ([int]($slot.X + ($panel.Left - 120 - $slot.X) * $step / 10)) ([int]($slot.Y + ($panel.Top - $slot.Y) * $step / 10)); Start-Sleep -Milliseconds 16 }
                Send-Button $LeftUp
                Assert-Saved $script:was 'let go off the dock, nothing changes'
            }
        }
        Shoot "the search, $tone" {
            Open-Edit "the search, $tone"
            Click-At (Get-Centre (Wait-Part $Title $Kinds::Edit '^Search apps and widgets$'))
            Send-Text 're'
            Start-Sleep -Milliseconds 700
            Save-Picture "4-search-$tone"
        }
        foreach ($edge in 'left', 'top', 'right') {
            Shoot "the $edge edge, $tone" {
                Set-DockEdge $edge
                Start-Sleep -Milliseconds 800
                $at = if ($edge -eq 'top') { Get-DockEmptyPoint } else { Get-SideEmptyPoint }
                [void](Open-ContextMenu $at.X $at.Y)
                # Not Invoke-MenuItem: that waits for the menu's window to go,
                # and the panel comes in the same one.
                [void](Move-ToMenuRow 'Edit dock')
                Send-Button $LeftDown
                Send-Button $LeftUp
                Wait-Until -TimeoutMs 5000 -What "the panel on the $edge edge" -Condition { Test-PanelOpen } | Out-Null
                Start-Sleep -Milliseconds 1200
                Assert-Place $edge
                Assert (@(Get-MinusNames).Count -gt 0) "on the $edge edge the apps have their minus"
                Save-Picture $(if ($edge -eq 'left') { "6-left-$tone" } else { "8-minus-$edge-$tone" })
            }
        }
        Shoot "back at the bottom, $tone" { Set-DockEdge 'bottom'; Start-Sleep -Milliseconds 800 }
        foreach ($size in 's', 'l') {
            Shoot "size $size, $tone" {
                Set-Settings { param($s) $s.dock | Add-Member -NotePropertyName size -NotePropertyValue $size -Force }
                Open-Edit "size $size, $tone"
                Start-Sleep -Milliseconds 1200
                Assert-Place 'bottom'
                Move-Pointer 4 200
                Save-Picture "8-minus-size-$size-$tone"
            }
        }
        Set-Settings { param($s) $s.dock | Add-Member -NotePropertyName size -NotePropertyValue 'm' -Force }
        Set-Look $tone $false
        Shoot "solid, $tone" {
            Open-Edit "solid, $tone"
            Start-Sleep -Milliseconds 1200
            Move-Pointer 4 200
            Save-Picture "7-solid-$tone"
        }
        } catch { Stop-Part $_ }
    }
    if ($script:run -and -not $script:run.Process.HasExited) { Stop-Dock $dock $script:run.Process }
} catch {
    Assert $false $_.Exception.Message
    Write-Host $_.ScriptStackTrace
    (Read-LogSince 0) -split "`n" | Where-Object { $_ -match 'panels|edit dock|menus|widgets' } | Select-Object -Last 30 | ForEach-Object { Write-Host "  log | $($_.Trim())" }
} finally {
    Remove-Item Env:\KALEO_LOG, Env:\KALEO_BLUR -ErrorAction SilentlyContinue
    Stop-Camera
    if ($other) { Stop-Process -Id $other.Id -Force -ErrorAction SilentlyContinue }
    Stop-LeftDocks
    Set-AnimationEffects $animated
    Set-Look 'light'
    Set-DisplayScale 100
    $script:front.Dispose()
    [void](Set-DisplayResolution $original.Width $original.Height)
    Write-Film
    Write-Shots
}
foreach ($line in $script:failures) { Write-Host "FAILED: $line" }
if ($script:failures.Count -or $script:notJudged.Count) {
    throw "$($script:failures.Count) check(s) failed; $($script:notJudged.Count) NOT JUDGED: $($script:notJudged -join '; ')"
}
Write-Host "Edit dock$(if ($Only) { ", only the part /$Only/" }): every step passed, every frame judged; 0 NOT JUDGED"
