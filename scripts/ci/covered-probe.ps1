param([Parameter(Mandatory)] [string]$Installer)
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
$env:KALEO_LOG = 'debug'
Add-Type -Namespace KaleoCi -Name Probe -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(System.IntPtr hwnd);
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(System.IntPtr hwnd, out uint pid);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassNameW(System.IntPtr hwnd, System.Text.StringBuilder name, int max);
[DllImport("user32.dll")] public static extern bool GetLayeredWindowAttributes(System.IntPtr hwnd, out uint key, out byte alpha, out uint flags);
public delegate bool Each(System.IntPtr hwnd, System.IntPtr l);
[DllImport("user32.dll")] public static extern bool EnumWindows(Each each, System.IntPtr l);
public static System.Collections.Generic.List<System.IntPtr> All() { var l = new System.Collections.Generic.List<System.IntPtr>(); EnumWindows((h, x) => { l.Add(h); return true; }, System.IntPtr.Zero); return l; }
'@
function Describe([IntPtr]$h) {
    $c = [Text.StringBuilder]::new(128); [void][KaleoCi.Probe]::GetClassNameW($h, $c, 128)
    $id = [uint32]0; $t = [KaleoCi.Probe]::GetWindowThreadProcessId($h, [ref]$id)
    $f = New-Object KaleoCi.Native+RECT; $hr = [KaleoCi.Native]::DwmGetWindowAttribute($h, 9, [ref]$f, 16)
    $k = [uint32]0; $a = [byte]0; $g = [uint32]0; $l = [KaleoCi.Probe]::GetLayeredWindowAttributes($h, [ref]$k, [ref]$a, [ref]$g)
    "$h class=$c exe=$((Get-Process -Id $id -ErrorAction SilentlyContinue).ProcessName) thread=$t ex=0x$('{0:x}' -f [KaleoCi.Native]::GetWindowLongW($h, -20)) style=0x$('{0:x}' -f [KaleoCi.Native]::GetWindowLongW($h, -16)) frame=$($f.Left),$($f.Top),$($f.Right),$($f.Bottom) hr=$hr layered=$l/$a/$g"
}
function State([string]$when) {
    "--- $([DateTime]::UtcNow.ToString('HH:mm:ss.fff')) $when"
    "  front: $(Describe ([KaleoCi.Native]::GetForegroundWindow()))"
    if ($window) { "  app:   $(Describe $window)" }
    $w = New-Object KaleoCi.Native+RECT; [void][KaleoCi.Native]::SystemParametersInfoW(0x30, 0, [ref]$w, 0)
    "  work area $($w.Left),$($w.Top),$($w.Right),$($w.Bottom)"
}
function Did([long]$o) { "  log: $((((Read-LogSince $o) -split "`n") | Where-Object { $_ -match 'widgets: page|cover:|work area|hook failed' } | ForEach-Object Trim) -join ' || ')" }
Start-Process -FilePath $Installer -ArgumentList '/S' -Wait
$dock = Find-InstalledDock
$run = Start-Dock $dock; Start-Sleep 3; Stop-Dock $dock $run.Process; Start-Sleep 2
$file = Join-Path $script:DataDir 'settings.json'
$s = Get-Content $file -Raw | ConvertFrom-Json
$s | Add-Member -NotePropertyName widgets -NotePropertyValue ([pscustomobject]@{ items = @(
    [pscustomobject]@{ id = 1; kind = 'analogClock'; size = 'L'; x = 24; y = 24 }
    [pscustomobject]@{ id = 2; kind = 'cpu'; size = 'M'; x = 384; y = 24 }) }) -Force
Set-Content $file ($s | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM
$window = $null
State 'before the dock'
$o = Get-LogLength; $run = Start-Dock $dock; Start-Sleep 4; State 'dock up'; Did $o
$app = Start-Process notepad -PassThru
Wait-Until -What 'the app window' -Condition { $app.Refresh(); $app.MainWindowHandle -ne [IntPtr]::Zero } | Out-Null
$window = $app.MainWindowHandle
Start-Sleep 2; State 'app open'
$o = Get-LogLength; [void][KaleoCi.Native]::ShowWindow($window, 3); Start-Sleep 4; State 'maximised as it was'; Did $o
"  every window over the work area:"
[KaleoCi.Probe]::All() | ForEach-Object { $d = Describe $_; if ([KaleoCi.Native]::IsWindowVisible($_) -and $d -match 'frame=(-?\d+),(-?\d+),(\d+),(\d+)' -and [int]$Matches[1] -le 2 -and [int]$Matches[2] -le 2 -and [int]$Matches[3] -ge 1000 -and [int]$Matches[4] -ge 600) { "    $d" } }
$o = Get-LogLength; [void][KaleoCi.Native]::ShowWindow($window, 9); Start-Sleep 2; State 'restored'; Did $o
$o = Get-LogLength; [KaleoCi.Native]::mouse_event(1, 0, 0, 0, [UIntPtr]::Zero); "  to front: $([KaleoCi.Probe]::SetForegroundWindow($window))"; Start-Sleep 2; State 'app in front'; Did $o
$o = Get-LogLength; [void][KaleoCi.Native]::ShowWindow($window, 3); Start-Sleep 3; State 'maximised in front'; Did $o
$o = Get-LogLength; [void][KaleoCi.Native]::ShowWindow($window, 9); Start-Sleep 2; State 'restored'; Did $o
$o = Get-LogLength; [void][KaleoCi.Native]::ShowWindow($window, 3); Start-Sleep 3; [void][KaleoCi.Native]::ShowWindow($window, 6); Start-Sleep 2; State 'maximised, minimised'; Did $o
$o = Get-LogLength; [void][KaleoCi.Native]::ShowWindow($window, 3); Start-Sleep 3; State 'maximised from the taskbar'; Did $o
$o = Get-LogLength; $app | Stop-Process -Force; Start-Sleep 2; $window = $null; State 'closed'; Did $o
foreach ($look in 'opaque', 'clear', 'half', 'dimmed', 'perPixel', 'topmost', 'cloaked') {
    $o = Get-LogLength
    $p = Start-Process pwsh -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-Sta', '-File', "`"$PSScriptRoot\over-all.ps1`"", '-Look', $look -RedirectStandardError "$env:TEMP\over-$look.txt"
    for ($i = 0; $i -lt 100; $i++) { $window = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo CI over all'); if ($window -ne [IntPtr]::Zero -or $p.HasExited) { break }; Start-Sleep -Milliseconds 200 }
    Start-Sleep 3; State "over all: $look (exited $($p.HasExited))"; Did $o
    Get-Content "$env:TEMP\over-$look.txt" -ErrorAction SilentlyContinue
    $o = Get-LogLength; if (-not $p.HasExited) { $p | Stop-Process -Force }; Start-Sleep 2; $window = $null; "  closed"; Did $o
}
Stop-Dock $dock $run.Process
