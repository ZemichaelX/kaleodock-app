# Whether a minimised window picked in the dock comes to the front while one
# of Windows' own flyouts is open and holds it (Wi-Fi list, quick settings,
# notifications). On the owner's PC it did not, twice (KD-691).
param([Parameter(Mandatory)] [string]$Installer, [string]$OutDir = (Join-Path $env:RUNNER_TEMP 'front-window'))
. $PSScriptRoot/Kaleo.ps1
. $PSScriptRoot/Win32.ps1
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing
$null = New-Item -ItemType Directory -Force $OutDir
foreach ($exe in 'wsl.exe', 'wslconfig.exe') { $key = "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\$exe"; $null = New-Item -Force $key; Set-ItemProperty $key -Name Debugger -Value 'systray.exe' }
Get-Process wsl -ErrorAction SilentlyContinue | Stop-Process -Force
Add-Type -Namespace KaleoCi -Name Keys -MemberDefinition '[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, System.UIntPtr extra);  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(System.IntPtr hwnd, out uint pid); [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassNameW(System.IntPtr hwnd, System.Text.StringBuilder name, int max);'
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
    $cases = [ordered]@{
        'nothing open' = {}
        'quick settings, Win+A' = { Send-Key ([byte[]](0x5B, 0x41)) }
        'quick settings, by its link' = { Start-Process 'ms-actioncenter:controlcenter/&showFooter=true' }
        'Wi-Fi list' = { Start-Process 'ms-availablenetworks:' }
        'notifications, Win+N' = { Send-Key ([byte[]](0x5B, 0x4E)) }
        'Start' = { Send-Key ([byte[]](0x5B)) }
        'search, Win+S' = { Send-Key ([byte[]](0x5B, 0x53)) }
        'clipboard, Win+V' = { Send-Key ([byte[]](0x5B, 0x56)) }
    }
    $n = 0
    foreach ($case in $cases.Keys) {
        foreach ($both in $true, $false) {
            $n++
            # Both minimised: its previews and a click on one. One closed... the
            # other way: a click on the icon of an app with one window in front.
            foreach ($m in $maps) { [void][KaleoCi.Native]::ShowWindow($m.MainWindowHandle, 6) }
            Start-Sleep -Milliseconds 900
            Move-Pointer 300 300; Start-Sleep -Milliseconds 500
            & $cases[$case]
            Start-Sleep -Milliseconds 2500
            $before = Say-Front
            Save-Screen "$n-a"
            $b = Get-Button 'Character Map*'
            $log = Get-LogLength
            Move-Pointer $b.X $b.Y; Start-Sleep -Milliseconds 300
            if ($both) { Send-Click $b.X $b.Y } 
            $p = [IntPtr]::Zero
            try { Wait-Until -TimeoutMs 5000 -What 'previews' -Condition { $script:p = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock previews'); $script:p -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($script:p) } | Out-Null } catch { Write-Host "  no previews: $_" }
            Start-Sleep -Milliseconds 700
            $r = Get-WindowRect $script:p
            Save-Screen "$n-b"
            $at = @([int]($r.Left + ($r.Right - $r.Left) / 4), [int]($r.Top + ($r.Bottom - $r.Top) * 0.65))
            Send-Click $at[0] $at[1]
            Start-Sleep -Milliseconds 1500
            $after = Say-Front
            $up = @($maps | Where-Object { -not [KaleoCi.Native]::IsIconic($_.MainWindowHandle) }).Count
            $front = @($maps | Where-Object { $_.MainWindowHandle -eq [KaleoCi.Native]::GetForegroundWindow() }).Count
            Save-Screen "$n-c"
            $ok = $front -eq 1
            if (-not $ok) { $bad++ }
            Write-Host "$(if ($ok) { '  ok  ' } else { '  FAIL' }) $case, $(if ($both) { 'clicked' } else { 'hovered' }): in front before $before; after $after; restored $up"
            (Read-LogSince $log) -split "`n" | Where-Object { $_ -match 'apps: |popups: |full screen' } | Select-Object -Last 10 | ForEach-Object { Write-Host "       log | $($_.Trim() -replace '^\S+T', '' )" }
            Send-Key ([byte[]](0x1B)); Start-Sleep -Milliseconds 600; Send-Key ([byte[]](0x1B)); Start-Sleep -Milliseconds 600
        }
    }
} finally { Stop-Dock $dock $run.Process }
if ($bad) { throw "$bad case(s) where the picked window did not come to the front" }
