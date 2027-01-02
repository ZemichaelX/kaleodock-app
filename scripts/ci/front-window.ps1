# Whether a window picked in the dock comes to the front while something of
# Windows' own is open and holds it: the Wi-Fi list, quick settings,
# notifications (KD-691), Start or its search (KD-693). It stayed behind
# them on a real PC. Picked by its preview; with Start and search also by its
# icon, minimised and only covered, and with Alt+Tab.
param([Parameter(Mandatory)] [string]$Installer, [string]$OutDir = (Join-Path $env:RUNNER_TEMP 'front-window'))
. $PSScriptRoot/Kaleo.ps1
. $PSScriptRoot/Win32.ps1
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing
$null = New-Item -ItemType Directory -Force $OutDir
foreach ($exe in 'wsl.exe', 'wslconfig.exe') { $key = "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\$exe"; $null = New-Item -Force $key; Set-ItemProperty $key -Name Debugger -Value 'systray.exe' }
Get-Process wsl -ErrorAction SilentlyContinue | Stop-Process -Force
Add-Type -Namespace KaleoCi -Name Keys -MemberDefinition '[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, System.UIntPtr extra);  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(System.IntPtr hwnd, out uint pid); [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassNameW(System.IntPtr hwnd, System.Text.StringBuilder name, int max); [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern System.IntPtr FindWindowExW(System.IntPtr parent, System.IntPtr after, string cls, string title); [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(System.IntPtr hwnd, int attribute, out int value, int size); [StructLayout(LayoutKind.Sequential)] public struct Spot { public int X, Y; } [DllImport("user32.dll")] public static extern System.IntPtr WindowFromPoint(Spot at); [DllImport("user32.dll")] public static extern System.IntPtr GetAncestor(System.IntPtr hwnd, uint flags);'
function Send-Key([byte[]]$Keys) {
    foreach ($key in $Keys) { [KaleoCi.Keys]::keybd_event($key, 0, $(if ($key -eq 0x5B) { 1 } else { 0 }), [UIntPtr]::Zero) }
    $up = [byte[]]$Keys.Clone(); [array]::Reverse($up)
    foreach ($key in $up) { [KaleoCi.Keys]::keybd_event($key, 0, $(if ($key -eq 0x5B) { 3 } else { 2 }), [UIntPtr]::Zero) }
}
function Get-Button([string]$Like) {
    $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock')
    $all = [Windows.Automation.AutomationElement]::FromHandle($hwnd).FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)
    foreach ($e in $all) { if ($e.Current.Name -like $Like) { $r = $e.Current.BoundingRectangle; return [pscustomobject]@{ Name = $e.Current.Name; X = [int]($r.X + $r.Width / 2); Y = [int]($r.Y + $r.Height / 2) } } }
}
function Say-Front {
    $f = [KaleoCi.Native]::GetForegroundWindow(); $id = [uint32]0; [void][KaleoCi.Keys]::GetWindowThreadProcessId($f, [ref]$id)
    $c = New-Object Text.StringBuilder 200; [void][KaleoCi.Keys]::GetClassNameW($f, $c, 200)
    $t = New-Object Text.StringBuilder 200; [void][KaleoCi.Native]::GetWindowTextW($f, $t, 200)
    "$((Get-Process -Id $id -ErrorAction SilentlyContinue).ProcessName) [$c] '$t'"
}
# Windows 11's search with the taskbar's search box on lays its pill over the
# middle of the dock (KD-681): a press there never comes to the dock.
function Test-Covered($b) {
    $at = New-Object KaleoCi.Keys+Spot; $at.X = $b.X; $at.Y = $b.Y
    [KaleoCi.Keys]::GetAncestor([KaleoCi.Keys]::WindowFromPoint($at), 2) -ne [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock')
}
# Windows' Start or search is on the screen: shown and not cloaked.
function Test-Start {
    $h = [IntPtr]::Zero
    while (($h = [KaleoCi.Keys]::FindWindowExW([IntPtr]::Zero, $h, 'Windows.UI.Core.CoreWindow', [NullString]::Value)) -ne [IntPtr]::Zero) {
        $cloaked = 0
        if (-not [KaleoCi.Native]::IsWindowVisible($h) -or [KaleoCi.Keys]::DwmGetWindowAttribute($h, 14, [ref]$cloaked, 4) -ne 0 -or $cloaked) { continue }
        $id = [uint32]0; [void][KaleoCi.Keys]::GetWindowThreadProcessId($h, [ref]$id)
        if ((Get-Process -Id $id -ErrorAction SilentlyContinue).ProcessName -in 'StartMenuExperienceHost', 'SearchHost', 'SearchApp') { return $true }
    }
    $false
}
function Save-Screen([string]$Name) {
    $w = [KaleoCi.Native]::GetSystemMetrics(0); $h = [KaleoCi.Native]::GetSystemMetrics(1)
    $b = New-Object Drawing.Bitmap $w, $h; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $g.Dispose()
    $small = New-Object Drawing.Bitmap $b, ([int]($w / 2)), ([int]($h / 2)); $b.Dispose(); $small.Save((Join-Path $OutDir "$Name.jpg"), [Drawing.Imaging.ImageFormat]::Jpeg); $small.Dispose()
}
Get-Process WWAHost, CloudExperienceHost*, UserOOBEBroker, WebExperienceHostApp -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
$dock = Install-Dock $Installer
Get-CimInstance Win32_OperatingSystem | ForEach-Object { Write-Host "Windows: $($_.Caption) $($_.Version)" }
$env:KALEO_LOG = 'debug'
$run = Start-Dock $dock
$bad = 0
try {
    Start-Sleep -Seconds 10
    $maps = 1..2 | ForEach-Object { Start-Process charmap.exe -PassThru; Start-Sleep -Milliseconds 1500 }
    $maps | ForEach-Object { $_.Refresh(); Write-Host "  charmap $($_.Id) window $($_.MainWindowHandle)" }
    $one = Start-Process msinfo32.exe -PassThru
    Wait-Until -TimeoutMs 30000 -What 'the app with one window' -Condition { $one.Refresh(); $one.MainWindowHandle -ne [IntPtr]::Zero } | Out-Null
    Start-Sleep -Seconds 2
    Write-Host "  msinfo32 $($one.Id) window $($one.MainWindowHandle)"
    $open = [ordered]@{
        'nothing open' = {}
        'quick settings, Win+A' = { Send-Key ([byte[]](0x5B, 0x41)) }
        'quick settings, by its link' = { Start-Process 'ms-actioncenter:controlcenter/&showFooter=true' }
        'Wi-Fi list' = { Start-Process 'ms-availablenetworks:' }
        'notifications, Win+N' = { Send-Key ([byte[]](0x5B, 0x4E)) }
        'Start, the Windows key' = { Send-Key ([byte[]](0x5B)) }
        'Start, its button' = { $b = Get-Button 'Start'; Send-Click $b.X $b.Y; Start-Sleep -Milliseconds 300; Move-Pointer 300 300 }
        'search, Win+S' = { Send-Key ([byte[]](0x5B, 0x53)) }
    }
    $n = 0
    foreach ($case in $open.Keys) {
        $picks = if ($case -match '^(Start|search|nothing)') { 'preview', 'icon', 'icon of a covered one', 'Alt+Tab' } else { 'preview', 'icon' }
        foreach ($pick in $picks) { foreach ($round in 1, 2) {
            $n++
            $all = @($maps) + $one
            # What the test machine opened by itself, and what the last case left.
            if (Test-Start) { Send-Key ([byte[]](0x1B)); Start-Sleep -Milliseconds 700 }
            foreach ($w in $all) { [void][KaleoCi.Native]::ShowWindow($w.MainWindowHandle, 6) }
            Start-Sleep -Milliseconds 500
            if ($pick -in 'icon of a covered one', 'Alt+Tab') {
                # A window comes up on top of those restored before it.
                foreach ($w in @($one) + $maps) { [void][KaleoCi.Native]::ShowWindow($w.MainWindowHandle, 9); Start-Sleep -Milliseconds 250 }
            }
            Start-Sleep -Milliseconds 900
            Move-Pointer 300 300; Start-Sleep -Milliseconds 500
            & $open[$case]
            Start-Sleep -Milliseconds 2500
            $before = Say-Front
            Save-Screen "$n-a"
            $log = Get-LogLength
            $want = @($all)
            $over = if ($pick -ne 'Alt+Tab') { Test-Covered (Get-Button $(if ($pick -eq 'preview') { 'Character Map*' } else { 'System Information*' })) }
            switch -Wildcard ($pick) {
                'preview' {
                    $want = @($maps)
                    $b = Get-Button 'Character Map*'
                    Move-Pointer $b.X $b.Y
                    $seen = { $script:p = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock previews'); $script:p -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($script:p) }
                    if ($case -match '^(Start|search)') {
                        # Under Start they can't be seen or pressed whole: none
                        # on a rest, and a click on the app closes Start and
                        # shows them (KD-694).
                        Start-Sleep -Milliseconds 1500
                        if (& $seen) { $bad++; Write-Host "  FAIL $n $case`: previews under Windows' Start" }
                        Save-Screen "$n-under"
                        Send-Click $b.X $b.Y
                    }
                    try { Wait-Until -TimeoutMs 5000 -What 'previews' -Condition $seen | Out-Null } catch { Write-Host "  no previews: $_" }
                    Start-Sleep -Milliseconds 700
                    $r = Get-WindowRect $script:p
                    $at = @([int]($r.Left + ($r.Right - $r.Left) / 4), [int]($r.Top + ($r.Bottom - $r.Top) * 0.65))
                    Save-Screen "$n-b"
                    Write-Host "       front as it is pressed: $(Say-Front); previews shown $([KaleoCi.Native]::IsWindowVisible($script:p)) at $($r.Left),$($r.Top)-$($r.Right),$($r.Bottom)"
                    Send-Click $at[0] $at[1]
                }
                'icon*' {
                    $want = @($one)
                    $b = Get-Button 'System Information*'
                    Save-Screen "$n-b"
                    Send-Click $b.X $b.Y
                }
                'Alt+Tab' {
                    [KaleoCi.Keys]::keybd_event(0x12, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60
                    [KaleoCi.Keys]::keybd_event(0x09, 0, 0, [UIntPtr]::Zero); [KaleoCi.Keys]::keybd_event(0x09, 0, 2, [UIntPtr]::Zero)
                    Start-Sleep -Milliseconds 900; Save-Screen "$n-b"
                    [KaleoCi.Keys]::keybd_event(0x12, 0, 2, [UIntPtr]::Zero)
                }
            }
            Start-Sleep -Milliseconds 1500
            $after = Say-Front
            $front = @($want | Where-Object { $_.MainWindowHandle -eq [KaleoCi.Native]::GetForegroundWindow() }).Count
            # Alt+Tab takes the window it marked, which can be one the machine
            # has open itself: any app's window will do, not the desktop.
            if ($pick -eq 'Alt+Tab' -and $after -notmatch '\[(Progman|WorkerW|Windows\.UI\.Core\.CoreWindow|ApplicationManager_DesktopShellWindow|Shell_TrayWnd)\]') { $front = 1 }
            $left = Test-Start
            Save-Screen "$n-c"
            $ok = $front -eq 1 -and -not $left
            # A press that never came to the dock says nothing of the window.
            $lost = -not $ok -and $over -and (Read-LogSince $log) -notmatch 'apps: click '
            if (-not $ok -and -not $lost) { $bad++ }
            Write-Host "$(if ($ok) { '  ok  ' } elseif ($lost) { "  NOT JUDGED: KD-681, lane 2, the first update: Windows' search lay over the icon and took the press:" } else { '  FAIL' }) $n $case, $pick, round $round`: in front before $before; after $after; Start or search still open $left"
            (Read-LogSince $log) -split "`n" | Where-Object { $_ -match 'apps: |popups: |full screen|preview|Alt\+Tab chose' } | Select-Object -Last 10 | ForEach-Object { Write-Host "       log | $($_.Trim() -replace '^\S+T', '' )" }
            Send-Key ([byte[]](0x1B)); Start-Sleep -Milliseconds 600; Send-Key ([byte[]](0x1B)); Start-Sleep -Milliseconds 600
        } }
    }
} finally {
    @($maps) + $one | Where-Object { $_ } | Stop-Process -Force -ErrorAction SilentlyContinue
    Remove-Item Env:\KALEO_LOG -ErrorAction SilentlyContinue
    Stop-Dock $dock $run.Process
}
if ($bad) { throw "$bad case(s) where the picked window did not come to the front" }
