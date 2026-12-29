# What Windows 10's kind of shell has where the app looks for Windows 11's:
# the tray's windows and what UI Automation sees of its icons, where
# Windows keeps its record of tray icons, where it saves Do not disturb
# (Focus assist), and its records of microphone, camera and location use.
# It reads only, apart from one test tray icon it adds and takes away, and
# installs nothing. For the Windows 10 run's first job (ci.yml).
param([Parameter(Mandatory)] [string]$OutDir)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
namespace KaleoCi {
public static class Facts {
    delegate bool EnumProc(IntPtr hwnd, IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr parent, EnumProc proc, IntPtr data);
    [DllImport("user32.dll")] static extern IntPtr GetParent(IntPtr hwnd);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr hwnd, StringBuilder text, int max);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr hwnd, StringBuilder name, int max);
    static string Class(IntPtr hwnd) { var name = new StringBuilder(128); GetClassNameW(hwnd, name, 128); return name.ToString(); }
    static string Title(IntPtr hwnd) { var text = new StringBuilder(128); GetWindowTextW(hwnd, text, 128); return text.ToString(); }
    // Every window under `root`, as "depth class 'title' shown".
    public static string[] Tree(IntPtr root) {
        var lines = new List<string>();
        EnumChildWindows(root, (hwnd, data) => {
            int depth = 0;
            for (IntPtr at = GetParent(hwnd); at != IntPtr.Zero && at != root; at = GetParent(at)) depth++;
            lines.Add(new string(' ', 2 * depth) + Class(hwnd) + " '" + Title(hwnd) + "'" + (IsWindowVisible(hwnd) ? "" : " (not shown)"));
            return true;
        }, IntPtr.Zero);
        return lines.ToArray();
    }
}
}
'@
New-Item -ItemType Directory -Force $OutDir | Out-Null
$script:lines = [System.Collections.Generic.List[string]]::new()
function Say([string]$Line) { Write-Host $Line; $script:lines.Add($Line) }
function Section([string]$Name) { Say ''; Say "#### $Name"; Say '' }

# The buttons UI Automation sees under a window, with what a click needs.
function Show-Buttons([IntPtr]$Hwnd, [int]$Most = 40) {
    $Uia = [Windows.Automation.AutomationElement]
    $buttons = New-Object Windows.Automation.PropertyCondition($Uia::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
    $found = @($Uia::FromHandle($Hwnd).FindAll([Windows.Automation.TreeScope]::Descendants, $buttons))
    Say "- $($found.Count) button(s) for UI Automation"
    if ($found.Count -eq 0) {
        # No buttons: what it does see, of any kind, in both views.
        $all = @($Uia::FromHandle($Hwnd).FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition))
        Say "- $($all.Count) element(s) of any kind in the control view"
        foreach ($one in ($all | Select-Object -First $Most)) {
            $c = $one.Current
            Say "  - $($c.ControlType.ProgrammaticName) '$($c.Name)' id '$($c.AutomationId)' class '$($c.ClassName)'"
        }
        $walker = [Windows.Automation.TreeWalker]::RawViewWalker
        $raw = 0
        $queue = New-Object System.Collections.Queue
        $queue.Enqueue($Uia::FromHandle($Hwnd))
        while ($queue.Count -and $raw -lt 400) {
            $at = $queue.Dequeue()
            for ($child = $walker.GetFirstChild($at); $null -ne $child; $child = $walker.GetNextSibling($child)) { $raw++; $queue.Enqueue($child) }
        }
        Say "- $raw element(s) in the raw view (counted up to 400), this thread is $([Threading.Thread]::CurrentThread.GetApartmentState())"
    }
    foreach ($button in ($found | Select-Object -First $Most)) {
        $c = $button.Current
        $invoke = $null
        $can = $button.TryGetCurrentPattern([Windows.Automation.InvokePattern]::Pattern, [ref]$invoke)
        Say "  - '$($c.Name)' id '$($c.AutomationId)' class '$($c.ClassName)' framework '$($c.FrameworkId)'$(if ($can) { ', can be invoked' } else { '' })"
    }
}

Section "The tray's windows"
$taskbar = [KaleoCi.Native]::FindWindowW('Shell_TrayWnd', [NullString]::Value)
if ($taskbar -eq [IntPtr]::Zero) { Say '- no Shell_TrayWnd' }
else { [KaleoCi.Facts]::Tree($taskbar) | ForEach-Object { Say "    $_" } }
$overflow = [KaleoCi.Native]::FindWindowW('NotifyIconOverflowWindow', [NullString]::Value)
Say "- Windows 10's overflow window (NotifyIconOverflowWindow): $(if ($overflow -ne [IntPtr]::Zero) { 'there' } else { 'not there' })"
$xaml = [KaleoCi.Native]::FindWindowW('TopLevelWindowForOverflowXamlIsland', [NullString]::Value)
Say "- Windows 11's overflow window (TopLevelWindowForOverflowXamlIsland): $(if ($xaml -ne [IntPtr]::Zero) { 'there' } else { 'not there' })"

Section 'A test tray icon, as UI Automation sees it'
$log = Join-Path $OutDir 'tray-test-app.log'
$tip = 'Kaleo test icon for the facts'
$pwsh = (Get-Process -Id $PID).Path
$app = Start-Process $pwsh -PassThru -WindowStyle Hidden -ArgumentList "-NoProfile -STA -File `"$(Join-Path $PSScriptRoot 'tray-test-app.ps1')`" -Log `"$log`" -Tip `"$tip`""
try {
    Wait-Until -TimeoutMs 30000 -What 'the test app added its icon' -Condition { (Test-Path $log) -and ((Get-Content $log) -contains 'ready') } | Out-Null
    Start-Sleep -Seconds 3
    if ($taskbar -ne [IntPtr]::Zero) { Say 'On the taskbar:'; Show-Buttons $taskbar }
    if ($overflow -ne [IntPtr]::Zero) { Say 'In the overflow window:'; Show-Buttons $overflow }
    # The same with Windows' own UI Automation client, which the app uses.
    Say "With Windows' own UI Automation client:"
    try {
        & powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot 'windows10-tray-uia.ps1') -OutDir $OutDir -Tip $tip -Log $log 2>&1 |
            ForEach-Object { if ("$_" -like 'KALEO_SHOT *') { Write-Host "$_" } else { Say "$_" } }
        Start-Sleep -Seconds 2
        $clicks = @(Get-Content $log | Where-Object { $_ -like 'click*' })
        Say "- the test app heard: $(if ($clicks.Count) { $clicks -join ', ' } else { 'no click' })"
    } catch { Say "- not read: $_" }
    # Explorer's own interface for the tray, with the test icon alive: its
    # picture, its program, and a new tooltip half way through.
    try {
        & powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot 'windows10-tray-notify.ps1') -Tip $tip -Log $log -ListenMs 9000 2>&1 |
            ForEach-Object { if ("$_" -like 'KALEO_SHOT *') { Write-Host "$_" } else { Say "$_" } }
        if ($LASTEXITCODE) { Say ("- Explorer's tray interface: the script ended with 0x{0:X8}" -f $LASTEXITCODE) }
    } catch { Say "- Explorer's tray interface not read: $_" }
} catch {
    Say "- not read: $_"
} finally {
    Set-Content "$log.stop" 'stop'
    Start-Sleep -Seconds 1
    if (-not $app.HasExited) { Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue }
}

Section 'An app that ends without taking its icon away'
# Explorer keeps such an icon until something makes it look at the app
# again; on a shown taskbar that is the pointer moving over it.
$ghostLog = Join-Path $OutDir 'tray-ghost-app.log'
$ghostTip = 'Kaleo test icon that is left behind'
$ghost = Start-Process $pwsh -PassThru -WindowStyle Hidden -ArgumentList "-NoProfile -STA -File `"$(Join-Path $PSScriptRoot 'tray-test-app.ps1')`" -Log `"$ghostLog`" -Tip `"$ghostTip`""
try {
    Wait-Until -TimeoutMs 30000 -What 'the second test app added its icon' -Condition { (Test-Path $ghostLog) -and ((Get-Content $ghostLog) -contains 'ready') } | Out-Null
    Start-Sleep -Seconds 3
    Stop-Process -Id $ghost.Id -Force
    Start-Sleep -Seconds 2
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot 'windows10-tray-uia.ps1') -OutDir $OutDir -Tip $ghostTip -Log $ghostLog -Ghost 2>&1 |
        ForEach-Object { Say "$_" }
    # And what Explorer's own interface says of that icon.
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot 'windows10-tray-notify.ps1') -Tip $ghostTip -ListenMs 1500 2>&1 |
        Where-Object { "$_" -notmatch '^    event' } | ForEach-Object { Say "$_" }
    if ($LASTEXITCODE) { Say ("- Explorer's tray interface: the script ended with 0x{0:X8}" -f $LASTEXITCODE) }
} catch {
    Say "- not read: $_"
} finally {
    if (-not $ghost.HasExited) { Stop-Process -Id $ghost.Id -Force -ErrorAction SilentlyContinue }
}

Section "Windows' record of tray icons"
foreach ($key in 'HKCU:\Control Panel\NotifyIconSettings', 'HKCU:\Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\TrayNotify') {
    if (Test-Path $key) {
        $item = Get-Item $key
        Say "- ${key}: there, $($item.SubKeyCount) key(s), values: $(($item.GetValueNames() | Sort-Object) -join ', ')"
        $mine = @(Get-ChildItem $key -ErrorAction SilentlyContinue | Where-Object { (Get-ItemProperty $_.PSPath).InitialTooltip -eq $tip })
        if ($mine.Count) { Say "  - the test icon's record: $((($mine[0] | Get-ItemProperty).PSObject.Properties | Where-Object { $_.Name -notlike 'PS*' } | ForEach-Object { $_.Name }) -join ', ')" }
    } else { Say "- ${key}: not there" }
}

Section "Windows 10's record of tray icons, as it is laid out (IconStreams)"
# The app pairs an icon with its program by Windows' record. Windows 11's
# is one registry key an icon; Windows 10's is this one value. Every text
# in it is ROT13. Each run of text in a record is shown with where it
# starts, so the layout can be read off.
function ConvertFrom-Rot13([string]$Text) {
    -join ($Text.ToCharArray() | ForEach-Object {
        $c = [int]$_
        if ($c -ge 65 -and $c -le 90) { [char](65 + (($c - 65 + 13) % 26)) }
        elseif ($c -ge 97 -and $c -le 122) { [char](97 + (($c - 97 + 13) % 26)) }
        else { $_ }
    })
}
$streams = (Get-ItemProperty 'HKCU:\Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\TrayNotify' -ErrorAction SilentlyContinue).IconStreams
if (-not $streams) { Say '- no IconStreams value' }
else {
    $size = 1640
    Say "- $($streams.Length) bytes; the first 20: $((($streams[0..19]) | ForEach-Object { $_.ToString('X2') }) -join ' '); (length - 20) / $size = $(($streams.Length - 20) / $size)"
    $count = [math]::Floor(($streams.Length - 20) / $size)
    for ($r = 0; $r -lt [math]::Min($count, 10); $r++) {
        $at = 20 + $r * $size
        $runs = @(); $start = -1; $text = ''
        for ($i = 0; $i -le $size - 2; $i += 2) {
            $c = $streams[$at + $i] + 256 * $streams[$at + $i + 1]
            if (($c -ge 32 -and $c -le 126) -or ($c -ge 161 -and $c -lt 0xD800)) {
                if ($start -lt 0) { $start = $i; $text = '' }
                $text += [char]$c
            } else {
                if ($start -ge 0 -and $text.Length -ge 3) { $runs += "@$start '$(ConvertFrom-Rot13 $text)'" }
                $start = -1
            }
        }
        if ($start -ge 0 -and $text.Length -ge 3) { $runs += "@$start '$(ConvertFrom-Rot13 $text)'" }
        $words = foreach ($o in 528, 532, 536, 540, 1632, 1636) { "@$o=$([BitConverter]::ToUInt32($streams, $at + $o))" }
        Say "  - record ${r}: $($runs -join '; ') | numbers $($words -join ' ')"
    }
}

Section 'Where Windows saves Do not disturb (Focus assist)'
foreach ($store in 'HKCU:\Software\Microsoft\Windows\CurrentVersion\CloudStore\Store\DefaultAccount\Current', 'HKCU:\Software\Microsoft\Windows\CurrentVersion\CloudStore\Store\Cache\DefaultAccount') {
    if (-not (Test-Path $store)) { Say "- ${store}: not there"; continue }
    $keys = @(Get-ChildItem $store -ErrorAction SilentlyContinue | Where-Object { $_.PSChildName -match 'quiet|donotdisturb|focus' })
    Say "- ${store}: $((Get-Item $store).SubKeyCount) key(s), $($keys.Count) about quiet hours"
    foreach ($key in $keys) {
        Say "  - $($key.PSChildName)"
        Get-ChildItem $key.PSPath -ErrorAction SilentlyContinue | ForEach-Object { Say "    - $($_.PSChildName): $(($_.GetValueNames()) -join ', ')" }
    }
}

Section "Windows' records of microphone, camera and location use"
foreach ($what in 'microphone', 'webcam', 'location') {
    $key = "HKCU:\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\$what"
    if (-not (Test-Path $key)) { Say "- $what`: no record"; continue }
    $desktop = Join-Path $key 'NonPackaged'
    $apps = if (Test-Path $desktop) { @(Get-ChildItem $desktop) } else { @() }
    $names = if ($apps.Count) { ($apps[0].GetValueNames() | Sort-Object) -join ', ' } else { 'none yet' }
    Say "- $what`: there, value '$((Get-ItemProperty $key).Value)', desktop apps on record: $($apps.Count), their values: $names"
}

Section 'Input languages'
$preload = Get-ItemProperty 'HKCU:\Keyboard Layout\Preload' -ErrorAction SilentlyContinue
$layouts = if ($preload) { ($preload.PSObject.Properties | Where-Object { $_.Name -match '^\d+$' } | ForEach-Object { "$($_.Name)=$($_.Value)" }) -join ', ' } else { 'no record' }
Say "- keyboard layouts loaded at sign-in: $layouts"

if ($env:GITHUB_STEP_SUMMARY) { "### Windows 10 kind of shell: what it has`n" + ($script:lines -join "`n") + "`n" | Out-File -Append $env:GITHUB_STEP_SUMMARY }
$script:lines | Set-Content (Join-Path $OutDir 'facts.txt')
# A look that failed is said above; the job itself has nothing to fail on.
exit 0
