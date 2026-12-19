# The glitch watcher's corner check: every popup shows only its rounded
# shape and its soft shadow, with what is behind it in the corners. For each
# popup (window previews, the app menu, Start's tooltip, the Control
# Center, the clock's flyout, Hidden icons where this PC has the chevron),
# at 100%, 125%, 150% and 175%, in Light, Dark and Solid (transparency
# effects off): the pixels just outside each rounded corner, popup open,
# against the same pixels with it closed (Corners.cs). Anything more than
# the popup's own shadow there fails: a square patch of the blur, the web
# view's background or a backdrop drawn to the whole rectangle.
#
# Windows' blur stays on, as on a person's PC. This runner draws it black
# (blur-check.ps1), which shows at once wherever it is not clipped to the
# card's corners.
#
# -Expect caught: fail unless some corner is off (the build the owner saw
# it on). -Expect clean: fail on any corner off. Corners that fail are saved
# as PNGs and printed into the log (PNG64 lines), open and closed.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$Name,
    [Parameter(Mandatory)] [string]$OutDir,
    [Parameter(Mandatory)] [ValidateSet('clean', 'caught')] [string]$Expect
)
$ErrorActionPreference = 'Stop'
. $PSScriptRoot/Kaleo.ps1
. $PSScriptRoot/Win32.ps1
Add-Type -AssemblyName System.Drawing
Add-Type -Path (Join-Path $PSScriptRoot 'Corners.cs')
Add-Type -Namespace KaleoCi -Name Look -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern System.IntPtr SendMessageTimeoutW(System.IntPtr hwnd, uint msg, System.UIntPtr w, string l, uint flags, uint timeout, out System.UIntPtr result);
[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, System.UIntPtr extra);
'@

$OutDir = Join-Path $OutDir ($Name -replace '\W+', '-')
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$summary = [Collections.Generic.List[string]]::new()
function Note([string]$Line) { Write-Host $Line; $summary.Add($Line) }

$Uia = [Windows.Automation.AutomationElement]
$Tree = [Windows.Automation.TreeScope]
function Get-DockHwnd { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock') }
function Find-Window([string]$Title) { [KaleoCi.Native]::FindWindowW([NullString]::Value, $Title) }

function Get-DockControls {
    $hwnd = Get-DockHwnd
    if ($hwnd -eq [IntPtr]::Zero) { return @() }
    $any = New-Object Windows.Automation.PropertyCondition($Uia::IsControlElementProperty, $true)
    return @($Uia::FromHandle($hwnd).FindAll($Tree::Descendants, $any) | Where-Object { $_.Current.Name -ne '' })
}
function Find-Control([string]$Pattern, [int]$TimeoutMs = 8000) {
    $script:found = $null
    try {
        Wait-Until -TimeoutMs $TimeoutMs -What "dock control $Pattern" -Condition {
            $script:found = Get-DockControls | Where-Object { $_.Current.Name -match $Pattern } | Select-Object -First 1
            $null -ne $script:found
        } | Out-Null
    } catch { return $null }
    $r = $script:found.Current.BoundingRectangle
    return [pscustomobject]@{ X = [int]($r.X + $r.Width / 2); Y = [int]($r.Y + $r.Height / 2) }
}
function Send-Escape {
    [KaleoCi.Look]::keybd_event(0x1B, 0, 0, [UIntPtr]::Zero)
    [KaleoCi.Look]::keybd_event(0x1B, 0, 2, [UIntPtr]::Zero)
}

function Set-Transparency([bool]$On) {
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
    Set-ItemProperty -Path $key -Name EnableTransparency -Value ([int]$On) -Type DWord
    $result = [UIntPtr]::Zero
    [void][KaleoCi.Look]::SendMessageTimeoutW([IntPtr]0xFFFF, 0x001A, [UIntPtr]::Zero, 'ImmersiveColorSet', 2, 5000, [ref]$result)
}
function Set-AppTheme([string]$Tone) {
    $light = if ($Tone -eq 'light') { 1 } else { 0 }
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
    Set-ItemProperty -Path $key -Name AppsUseLightTheme -Value $light -Type DWord
    Set-ItemProperty -Path $key -Name SystemUsesLightTheme -Value $light -Type DWord
}

# The screen's pixels in a box: B, G, R, unused a pixel.
function Get-Grab([int]$Left, [int]$Top, [int]$Width, [int]$Height) {
    $bitmap = Get-ScreenBitmap $Left $Top $Width $Height
    $format = [Drawing.Imaging.PixelFormat]::Format32bppRgb
    $data = $bitmap.LockBits((New-Object Drawing.Rectangle 0, 0, $Width, $Height), [Drawing.Imaging.ImageLockMode]::ReadOnly, $format)
    $bytes = New-Object byte[] ($Width * $Height * 4)
    for ($row = 0; $row -lt $Height; $row++) {
        [Runtime.InteropServices.Marshal]::Copy([IntPtr]($data.Scan0.ToInt64() + $row * $data.Stride), $bytes, $row * $Width * 4, $Width * 4)
    }
    $bitmap.UnlockBits($data)
    $bitmap.Dispose()
    return , $bytes
}

# A square of a grab as a PNG in the output folder and, base64 in lines of
# 3000, in the log.
$script:pngs = 0
function Write-Corner([byte[]]$Grab, [int]$Width, [int]$Left, [int]$Top, [int]$Size, [string]$File) {
    if ($script:pngs -ge 48) { return }
    $script:pngs++
    $format = [Drawing.Imaging.PixelFormat]::Format32bppRgb
    $bitmap = New-Object Drawing.Bitmap $Size, $Size, $format
    $data = $bitmap.LockBits((New-Object Drawing.Rectangle 0, 0, $Size, $Size), [Drawing.Imaging.ImageLockMode]::WriteOnly, $format)
    for ($row = 0; $row -lt $Size; $row++) {
        [Runtime.InteropServices.Marshal]::Copy($Grab, (($Top + $row) * $Width + $Left) * 4, [IntPtr]($data.Scan0.ToInt64() + $row * $data.Stride), $Size * 4)
    }
    $bitmap.UnlockBits($data)
    $path = Join-Path $OutDir "$File.png"
    $bitmap.Save($path, [Drawing.Imaging.ImageFormat]::Png)
    $bitmap.Dispose()
    $text = [Convert]::ToBase64String([IO.File]::ReadAllBytes($path))
    $parts = [math]::Ceiling($text.Length / 3000)
    for ($i = 0; $i -lt $parts; $i++) {
        Write-Host "PNG64 $(($Name -replace '\W+', '-'))-$File $($i + 1)/$parts $($text.Substring($i * 3000, [math]::Min(3000, $text.Length - $i * 3000)))"
    }
}

$script:off = 0
$script:judged = 0
# Opens a popup, reads its window and grabs it (the grabs aren't named
# $open and $closed: PowerShell names ignore case, so those are the
# script blocks); closes it and grabs the
# same box again; judges the corners.
function Test-Corners([string]$Case, [string]$Title, [double]$RadiusDip, [scriptblock]$Open, [scriptblock]$Close) {
    $hwnd = [IntPtr]::Zero
    try {
        & $Open
        Wait-Until -TimeoutMs 5000 -What "$Case shown" -Condition {
            $script:popup = Find-Window $Title
            $script:popup -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($script:popup) -and (Test-Revealed $script:popup)
        } | Out-Null
        $hwnd = $script:popup
        # Fades and Windows' blur (which comes on once a panel has faded
        # in) settle.
        Start-Sleep -Milliseconds 900
        $box = Get-WindowRect $hwnd
        $w = $box.Right - $box.Left; $h = $box.Bottom - $box.Top
        $shotOpen = Get-Grab $box.Left $box.Top $w $h
        & $Close
        Wait-Until -TimeoutMs 4000 -What "$Case closed" -Condition { -not [KaleoCi.Native]::IsWindowVisible($hwnd) -or -not (Test-Revealed $hwnd) } | Out-Null
        Start-Sleep -Milliseconds 700
        $shotClosed = Get-Grab $box.Left $box.Top $w $h
    } catch {
        Note "  - $Case`: not judged ($($_.Exception.Message))"
        try { & $Close } catch { Write-Host "  (closing: $($_.Exception.Message))" }
        return
    }
    $radius = [int][math]::Round($RadiusDip * $script:scale)
    $detail = ''
    $bad = [KaleoCi.Corners]::Judge($shotOpen, $shotClosed, $w, $h, $radius, $script:scale, [ref]$detail)
    $script:judged++
    $offCorners = @($bad | Where-Object { $_ -gt 2 }).Count
    if ($offCorners -gt 0) {
        $script:off++
        Note "  - $Case`: $offCorners of 4 corners off ($w x $h, radius $radius): $detail"
        $size = [Math]::Min([Math]::Min($w, $h), $radius + 8)
        $file = "$($Case -replace '\W+', '-')"
        Write-Corner $shotOpen $w 0 0 $size "$file-top-left-open"
        Write-Corner $shotClosed $w 0 0 $size "$file-top-left-closed"
        Write-Corner $shotOpen $w 0 ($h - $size) $size "$file-bottom-left-open"
        Write-Corner $shotClosed $w 0 ($h - $size) $size "$file-bottom-left-closed"
    } else {
        Write-Host "  ok $Case ($w x $h, radius $radius): $detail"
    }
}

# Shown with its card's shape: a rounded region as big as the window (the
# previews, menus, panels and tooltip), not the one clear pixel a popup
# waits behind while its page lays out.
function Test-Revealed([IntPtr]$Hwnd) {
    $p = Get-WindowRect $Hwnd
    $box = New-Object KaleoCi.Native+RECT
    $kind = [KaleoCi.Native]::GetWindowRgnBox($Hwnd, [ref]$box)
    return $kind -eq 3 -and ($box.Right - $box.Left) -eq ($p.Right - $p.Left) -and ($box.Bottom - $box.Top) -eq ($p.Bottom - $p.Top)
}

Write-Host "Installing $Installer"
Start-Process -FilePath $Installer -ArgumentList '/S' -Wait
$dock = Find-InstalledDock
$apps = @(
    Start-Process notepad -PassThru
    Start-Process notepad -PassThru
)
Start-Sleep -Seconds 2

# 150% and 175% need room: Windows offers a scale only while the screen
# stays at least 1024 x 720 points, and the runner's own screen allows 125%
# at most.
$original = Get-DisplayResolution
$resized = Set-DisplayResolution 1920 1080
$now = Get-DisplayResolution
Note "Screen $($now.Width) x $($now.Height) (was $($original.Width) x $($original.Height), change result $resized)"
$script:unapplied = 0

$looks = @(
    @{ Look = 'Light'; Backdrop = '#ECE8E0'; Theme = 'light'; Glass = $true }
    @{ Look = 'Dark'; Backdrop = '#3A3F4A'; Theme = 'dark'; Glass = $true }
    @{ Look = 'Solid'; Backdrop = '#ECE8E0'; Theme = 'light'; Glass = $false }
)
try {
    foreach ($percent in 100, 125, 150, 175) {
        Set-DisplayScale $percent
        Start-Sleep -Seconds 2
        $script:scale = $percent / 100
        $skip = $false
        foreach ($look in $looks) {
            if ($skip) { continue }
            Note "### $Name, $percent%, $($look.Look)"
            Set-AppTheme $look.Theme
            Set-Transparency $look.Glass
            $backdrop = Start-Backdrop $look.Backdrop
            $at = Get-LogLength
            $run = Start-Dock $dock
            try {
                Wait-Until -TimeoutMs 15000 -What 'popups ready' -Condition { (Read-LogSince $at) -match 'panels ready' } | Out-Null
                # The scale the dock really has, which Windows may have
                # refused to change.
                $dpi = [KaleoCi.Native]::GetDpiForWindow((Get-DockHwnd))
                if ([math]::Round($dpi * 100 / 96) -ne $percent) {
                    Note "  - $percent% not applied: the dock is at $([math]::Round($dpi * 100 / 96))%, so nothing at this scale is judged"
                    $script:unapplied++
                    $skip = $true
                    continue
                }
                $glass = @((Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'backdrop:' })
                if ($glass.Count -gt 0 -and $percent -eq 100 -and $look.Glass) { Note "  $($glass[0].Trim())" }
                Move-Pointer 5 5
                Start-Sleep -Milliseconds 800
                $tag = "$percent $($look.Look)"

                $notepad = Find-Control '^Notepad, 2 windows'
                if ($notepad) {
                    Test-Corners "previews $tag" 'Kaleo Dock previews' 20 { Move-Pointer $notepad.X $notepad.Y } { Move-Pointer 5 5 }
                    Test-Corners "app menu $tag" 'Kaleo Dock menu' 16 { Send-Click $notepad.X $notepad.Y $true } { Send-Escape; Move-Pointer 5 5 }
                } else { Note "  - previews and app menu $tag`: no Notepad in the dock, not judged" }

                $start = Find-Control '^Start$'
                if ($start) {
                    Test-Corners "tooltip $tag" 'Kaleo Dock tooltip' 10 { Move-Pointer $start.X $start.Y } { Move-Pointer 5 5 }
                } else { Note "  - tooltip $tag`: no Start button, not judged" }

                $network = Find-Control '^(Ethernet|Wi-Fi)'
                if ($network) {
                    Test-Corners "Control Center $tag" 'Kaleo Dock Control Center' 20 { Send-Click $network.X $network.Y; Move-Pointer 5 5 } { Send-Click $network.X $network.Y; Move-Pointer 5 5 }
                } else { Note "  - Control Center $tag`: no network tile, not judged" }

                $clock = Find-Control '^\d{1,2}:\d{2}\b'
                if ($clock) {
                    Test-Corners "clock flyout $tag" 'Kaleo Dock clock' 20 { Send-Click $clock.X $clock.Y; Move-Pointer 5 5 } { Send-Click $clock.X $clock.Y; Move-Pointer 5 5 }
                } else { Note "  - clock flyout $tag`: no clock, not judged" }

                $chevron = Find-Control '^Show hidden icons$' 1500
                if ($chevron) {
                    Test-Corners "Hidden icons $tag" 'Kaleo Dock hidden icons' 20 { Send-Click $chevron.X $chevron.Y; Move-Pointer 5 5 } { Send-Click $chevron.X $chevron.Y; Move-Pointer 5 5 }
                } elseif ($percent -eq 100 -and $look.Look -eq 'Light') { Note '  - Hidden icons: no chevron on this PC (no hidden tray icons), not judged' }
            } finally {
                Stop-Dock $dock $run.Process
                $backdrop | Stop-Process -Force -ErrorAction SilentlyContinue
            }
        }
    }
} finally {
    Set-Transparency $true
    Set-DisplayScale 100
    [void](Set-DisplayResolution $original.Width $original.Height)
    $apps | Stop-Process -Force -ErrorAction SilentlyContinue
}

$verdict = "$Name`: $($script:off) of $($script:judged) popups with a corner off"
Note "### $verdict"
"## Popup corners, $Name`n`n$($summary -join "`n")`n" | Out-File -Append -FilePath $env:GITHUB_STEP_SUMMARY
if ($script:judged -eq 0) { Write-Host '::error::no popup was judged'; exit 1 }
if ($script:unapplied -gt 0) { Write-Host "::error::$Name`: $($script:unapplied) display scale(s) did not apply, so not every scale was judged"; exit 1 }
if ($Expect -eq 'clean' -and $script:off -gt 0) { Write-Host "::error::$verdict"; exit 1 }
if ($Expect -eq 'caught' -and $script:off -eq 0) { Write-Host "::error::$Name`: the check saw no corner off on the build it must catch"; exit 1 }
exit 0
