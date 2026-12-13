# Research probe for mirroring other apps' tray icons in the dock (step 5).
# Question: with Explorer's taskbar hidden the way the dock hides it
# (auto-hide on, then SW_HIDE), can we still read the notification area's
# icons through UI Automation and the shell's own data, and forward left,
# right and double clicks so the apps react as if their icon was clicked?
#
# TrayProbe.cs is the app on the other end: it logs every callback message
# its icons get. Each try here prints what reached the app. The taskbar and
# auto-hide are put back however this script ends.
param([string]$OutDir = (Join-Path $PWD 'tray-probe-out'))

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'Win32.ps1')
Add-Type -AssemblyName System.Drawing, System.Windows.Forms, UIAutomationClient, UIAutomationTypes

Add-Type -Namespace KaleoProbe -Name Native -MemberDefinition @'
[StructLayout(LayoutKind.Sequential)]
public struct PT { public int X, Y; }
public delegate bool EnumProc(System.IntPtr hwnd, System.IntPtr param);
[DllImport("user32.dll")] public static extern bool EnumChildWindows(System.IntPtr parent, EnumProc proc, System.IntPtr param);
[DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc proc, System.IntPtr param);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassNameW(System.IntPtr hwnd, System.Text.StringBuilder name, int max);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowTextW(System.IntPtr hwnd, System.Text.StringBuilder text, int max);
[DllImport("user32.dll")] public static extern System.IntPtr GetParent(System.IntPtr hwnd);
[DllImport("user32.dll")] public static extern bool PostMessageW(System.IntPtr hwnd, uint msg, System.IntPtr w, System.IntPtr l);
[DllImport("user32.dll")] public static extern bool ScreenToClient(System.IntPtr hwnd, ref PT p);
[DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, System.UIntPtr extra);
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(System.IntPtr hwnd, out uint pid);
[DllImport("user32.dll")] public static extern bool PrintWindow(System.IntPtr hwnd, System.IntPtr hdc, uint flags);
'@

$uiaRefs = @([Windows.Automation.AutomationElement].Assembly.Location, [Windows.Automation.AutomationProperty].Assembly.Location)
Add-Type -ReferencedAssemblies $uiaRefs -TypeDefinition @'
using System;
using System.Runtime.CompilerServices;
using System.Text;
using System.Windows.Automation;
// UI Automation events arrive on other threads, where a PowerShell script
// block cannot run: queue them here and read the queue from the script.
public static class KaleoTrayEvents
{
    static readonly StringBuilder seen = new StringBuilder();
    // Synchronized, not lock: lock needs System.Threading.Monitor, which
    // this compile's references don't carry.
    [MethodImpl(MethodImplOptions.Synchronized)]
    static void Add(string line) { seen.Append(line).Append('\n'); }
    [MethodImpl(MethodImplOptions.Synchronized)]
    public static string Drain() { var all = seen.ToString(); seen.Clear(); return all; }
    // The last tray icon a UI Automation event came from: alive even when
    // a fresh search under the hidden taskbar finds nothing.
    public static AutomationElement LastIcon;
    static void Keep(object sender)
    {
        var e = sender as AutomationElement;
        try { if (e != null && e.Current.AutomationId == "NotifyItemIcon") LastIcon = e; }
        catch (ElementNotAvailableException) { }
    }
    static string Describe(object sender)
    {
        var e = sender as AutomationElement;
        try { return e == null ? "?" : e.Current.AutomationId + " '" + e.Current.Name + "'"; }
        catch (ElementNotAvailableException) { return "(gone)"; }
    }
    public static void Watch(AutomationElement root)
    {
        Automation.AddAutomationPropertyChangedEventHandler(root, TreeScope.Subtree,
            (s, e) => { Keep(s); Add("property " + e.Property.ProgrammaticName + " -> " + e.NewValue + " on " + Describe(s)); },
            AutomationElement.NameProperty, AutomationElement.BoundingRectangleProperty, AutomationElement.IsOffscreenProperty);
        Automation.AddStructureChangedEventHandler(root, TreeScope.Subtree,
            (s, e) => Add("structure " + e.StructureChangeType + " on " + Describe(s)));
    }
    public static void Stop() { Automation.RemoveAllEventHandlers(); }
}
'@

$Uia = [Windows.Automation.AutomationElement]
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$work = Join-Path $env:RUNNER_TEMP 'tray-probe'
Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path $work | Out-Null
$log = Join-Path $work 'probe.log'
$settingsKey = 'HKCU:\Control Panel\NotifyIconSettings'

function Section([string]$Title) { Write-Host ''; Write-Host "=== $Title" }

function Get-ClassName([IntPtr]$Hwnd) {
    $sb = New-Object Text.StringBuilder 256
    [void][KaleoProbe.Native]::GetClassNameW($Hwnd, $sb, 256)
    $sb.ToString()
}

function Get-WindowText([IntPtr]$Hwnd) {
    $sb = New-Object Text.StringBuilder 256
    [void][KaleoProbe.Native]::GetWindowTextW($Hwnd, $sb, 256)
    $sb.ToString()
}

function Get-Taskbar { [KaleoCi.Native]::FindWindowW('Shell_TrayWnd', [NullString]::Value) }

function Get-ChildWindows([IntPtr]$Parent) {
    $found = New-Object Collections.Generic.List[IntPtr]
    $proc = [KaleoProbe.Native+EnumProc] { param($h, $p) $found.Add($h); $true }
    [void][KaleoProbe.Native]::EnumChildWindows($Parent, $proc, [IntPtr]::Zero)
    $found
}

function Show-WindowTree([IntPtr]$Root) {
    foreach ($h in Get-ChildWindows $Root) {
        $r = Get-WindowRect $h
        $parent = [KaleoProbe.Native]::GetParent($h)
        Write-Host ("  {0} parent {1} '{2}' '{3}' visible={4} rect={5},{6},{7},{8}" -f $h, $parent, (Get-ClassName $h), (Get-WindowText $h),
            [KaleoCi.Native]::IsWindowVisible($h), $r.Left, $r.Top, $r.Right, $r.Bottom)
    }
}

# Top-level windows of Explorer whose class says they host a tray flyout.
function Show-ShellPopups([string]$When) {
    $taskbar = Get-Taskbar
    [uint32]$shellPid = 0
    [void][KaleoProbe.Native]::GetWindowThreadProcessId($taskbar, [ref]$shellPid)
    $found = New-Object Collections.Generic.List[IntPtr]
    $proc = [KaleoProbe.Native+EnumProc] { param($h, $p) $found.Add($h); $true }
    [void][KaleoProbe.Native]::EnumWindows($proc, [IntPtr]::Zero)
    Write-Host "  Explorer top-level windows ($When):"
    foreach ($h in $found) {
        [uint32]$owner = 0
        [void][KaleoProbe.Native]::GetWindowThreadProcessId($h, [ref]$owner)
        if ($owner -ne $shellPid) { continue }
        $class = Get-ClassName $h
        $visible = [KaleoCi.Native]::IsWindowVisible($h)
        if (-not $visible -and $class -notmatch 'Overflow|Notify|Tray|Xaml') { continue }
        $r = Get-WindowRect $h
        Write-Host ("    {0} '{1}' '{2}' visible={3} rect={4},{5},{6},{7}" -f $h, $class, (Get-WindowText $h), $visible, $r.Left, $r.Top, $r.Right, $r.Bottom)
    }
}

function Format-Element($E) {
    $c = $E.Current
    $r = $c.BoundingRectangle
    $patterns = ($E.GetSupportedPatterns() | ForEach-Object { $_.ProgrammaticName -replace 'PatternIdentifiers.Pattern', '' }) -join ','
    "{0} '{1}' id='{2}' class='{3}' rect={4},{5},{6}x{7} offscreen={8} hwnd={9} [{10}]" -f
    ($c.ControlType.ProgrammaticName -replace 'ControlType.', ''), $c.Name, $c.AutomationId, $c.ClassName,
    [int]$r.Left, [int]$r.Top, [int]$r.Width, [int]$r.Height, $c.IsOffscreen, $c.NativeWindowHandle, $patterns
}

# The raw UI Automation tree under an element, as deep as $Depth.
function Show-UiaTree($Element, [int]$Depth = 14) {
    $walker = [Windows.Automation.TreeWalker]::RawViewWalker
    $count = 0
    $stack = New-Object Collections.Stack
    $stack.Push(@($Element, 0))
    while ($stack.Count -gt 0 -and $count -lt 600) {
        $item = $stack.Pop()
        $e = $item[0]; $d = $item[1]
        try { Write-Host ('  ' + ('  ' * $d) + (Format-Element $e)) } catch { Write-Host "  $('  ' * $d)(gone: $($_.Exception.Message))"; continue }
        $count++
        if ($d -ge $Depth) { continue }
        $children = New-Object Collections.Generic.List[object]
        $child = $walker.GetFirstChild($e)
        while ($null -ne $child) { $children.Add($child); $child = $walker.GetNextSibling($child) }
        for ($i = $children.Count - 1; $i -ge 0; $i--) { $stack.Push(@($children[$i], ($d + 1))) }
    }
}

function Get-TrayButtons {
    $root = $Uia::FromHandle((Get-Taskbar))
    $cond = New-Object Windows.Automation.PropertyCondition($Uia::AutomationIdProperty, 'NotifyItemIcon')
    @($root.FindAll([Windows.Automation.TreeScope]::Descendants, $cond))
}

# Lines the ITrayNotify reader wrote since the last call.
$script:notifyAt = 0
function Show-Notify([string]$When) {
    $file = Join-Path $work 'notify.log'
    if (-not (Test-Path $file)) { Write-Host "  tray data ($When): no log"; return }
    $stream = [IO.File]::Open($file, 'Open', 'Read', 'ReadWrite')
    try { $all = @((New-Object IO.StreamReader $stream).ReadToEnd() -split "`r?`n" | Where-Object { $_ }) } finally { $stream.Dispose() }
    $new = @($all | Select-Object -Skip $script:notifyAt)
    $script:notifyAt = $all.Count
    Write-Host "  tray data ($When): $($new.Count) new lines"
    foreach ($line in ($new | Select-Object -First 30)) { Write-Host "    $line" }
}

function Get-ProbeButton([string]$Tip) {
    Get-TrayButtons | Where-Object { $_.Current.Name -like "$Tip*" } | Select-Object -First 1
}

function Show-TrayButtons([string]$When) {
    $all = Get-TrayButtons
    Write-Host "  NotifyItemIcon buttons ($When): $($all.Count)"
    foreach ($b in $all) { Write-Host "    $(Format-Element $b)" }
}

# Log lines the probe app wrote since $From (a line count).
function Read-Log {
    $stream = [IO.File]::Open($log, 'Open', 'Read', 'ReadWrite')
    try { $reader = New-Object IO.StreamReader $stream; @($reader.ReadToEnd() -split "`r?`n" | Where-Object { $_ }) }
    finally { $stream.Dispose() }
}

function Send-Probe([string]$Command) {
    $at = @(Read-Log).Count
    Set-Content -Path (Join-Path $work 'cmd.txt') -Value $Command
    $deadline = [Diagnostics.Stopwatch]::StartNew()
    while ($deadline.ElapsedMilliseconds -lt 3000) {
        if (@(Read-Log | Select-Object -Skip $at | Where-Object { $_ -match "cmd $([regex]::Escape($Command))" }).Count -gt 0) { return }
        Start-Sleep -Milliseconds 50
    }
    Write-Host "  probe did not take '$Command'"
}

# Runs $Action, waits $WaitMs and prints what the probe app got from it.
function Try-Action([string]$Name, [scriptblock]$Action, [int]$WaitMs = 900, [string]$Shot = '') {
    Write-Host ''
    Write-Host "--- $Name"
    $at = @(Read-Log).Count
    try { & $Action } catch { Write-Host "  action threw: $($_.Exception.Message)" }
    Start-Sleep -Milliseconds $WaitMs
    if ($Shot) { Save-Screen $Shot }
    $got = @(Read-Log | Select-Object -Skip $at)
    if ($got.Count -eq 0) { Write-Host '  app got: nothing' }
    foreach ($line in $got) { Write-Host "  app got: $line" }
    # Close whatever the action opened: the probe's menu, the probe's window.
    if ($got -match 'menu shown' -and -not ($got -match 'menu closed')) {
        [KaleoProbe.Native]::keybd_event(0x1B, 0, 0, [UIntPtr]::Zero)
        [KaleoProbe.Native]::keybd_event(0x1B, 0, 2, [UIntPtr]::Zero)
        Start-Sleep -Milliseconds 300
    }
    if ($got -match 'window shown') { Send-Probe 'hidewin 0' }
    $events = @([KaleoTrayEvents]::Drain() -split "`n" | Where-Object { $_ })
    foreach ($line in ($events | Select-Object -First 12)) { Write-Host "  uia event: $line" }
    if ($events.Count -gt 12) { Write-Host "  uia events: $($events.Count) in all" }
}

function Save-Screen([string]$Name) {
    $b = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    $bitmap = New-Object Drawing.Bitmap $b.Width, $b.Height
    $g = [Drawing.Graphics]::FromImage($bitmap)
    $g.CopyFromScreen($b.Left, $b.Top, 0, 0, $bitmap.Size)
    $g.Dispose()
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
            $chunk = $data.Substring($i * $size, [Math]::Min($size, $data.Length - $i * $size))
            Write-Host "KALEO_SHOT $($_.BaseName) $($i + 1)/$count $chunk"
        }
    }
}

# The shell's own record of each icon it has seen: one subkey per icon.
function Get-ProbeSettings {
    @(Get-ChildItem $settingsKey -ErrorAction SilentlyContinue | Where-Object {
            (Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue).ExecutablePath -like '*KaleoTrayProbe.exe'
        })
}

function Show-ProbeSettings([string]$When) {
    Write-Host "  NotifyIconSettings for the probe ($When):"
    foreach ($key in Get-ProbeSettings) {
        $item = Get-Item $key.PSPath
        $values = foreach ($name in $item.GetValueNames()) {
            $v = $item.GetValue($name)
            if ($v -is [byte[]]) {
                $hash = [BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($v), 0, 6)
                "$name=bytes[$($v.Length)] head=$([BitConverter]::ToString($v, 0, [Math]::Min(8, $v.Length))) sha=$hash"
            }
            else { "$name=$v" }
        }
        Write-Host "    $($key.PSChildName): $($values -join '; ')"
    }
}

function Save-Snapshots([string]$Suffix) {
    foreach ($key in Get-ProbeSettings) {
        $bytes = (Get-Item $key.PSPath).GetValue('IconSnapshot')
        if ($bytes -is [byte[]] -and $bytes.Length -gt 8 -and $bytes[1] -eq 0x50 -and $bytes[2] -eq 0x4E) {
            $tip = (Get-ItemProperty $key.PSPath).InitialTooltip -replace '[^A-Za-z]', ''
            [IO.File]::WriteAllBytes((Join-Path $OutDir "snapshot-$tip-$Suffix.png"), $bytes)
            Write-Host "  IconSnapshot for $tip is a PNG, saved"
        }
    }
}

function Send-Keys([byte[]]$Down) {
    foreach ($k in $Down) { [KaleoProbe.Native]::keybd_event($k, 0, 0, [UIntPtr]::Zero) }
    [array]::Reverse($Down)
    foreach ($k in $Down) { [KaleoProbe.Native]::keybd_event($k, 0, 2, [UIntPtr]::Zero) }
}

# Posts a mouse click to the window that hosts the button's XAML, at the
# button's centre, without moving the pointer or showing anything.
function Send-PostedClick($Button, [bool]$Right, [bool]$Double = $false) {
    $hwnd = [IntPtr]::Zero
    $walker = [Windows.Automation.TreeWalker]::RawViewWalker
    $e = $Button
    while ($null -ne $e -and $hwnd -eq [IntPtr]::Zero) {
        if ($e.Current.NativeWindowHandle -ne 0) { $hwnd = [IntPtr]$e.Current.NativeWindowHandle }
        $e = $walker.GetParent($e)
    }
    if ($hwnd -eq [IntPtr]::Zero) { throw 'no window above the button' }
    # The XAML island takes input through its InputSite child window.
    $site = Get-ChildWindows $hwnd | Where-Object { (Get-ClassName $_) -like '*InputSite*' } | Select-Object -First 1
    if ($null -ne $site) { $hwnd = $site }
    $r = $Button.Current.BoundingRectangle
    $p = New-Object KaleoProbe.Native+PT
    $p.X = [int]($r.Left + $r.Width / 2); $p.Y = [int]($r.Top + $r.Height / 2)
    [void][KaleoProbe.Native]::ScreenToClient($hwnd, [ref]$p)
    $lp = [IntPtr](($p.Y -shl 16) -bor ($p.X -band 0xFFFF))
    Write-Host "  posting to $hwnd '$(Get-ClassName $hwnd)' at client $($p.X),$($p.Y)"
    $down, $up, $dbl, $mk = if ($Right) { 0x204, 0x205, 0x206, 2 } else { 0x201, 0x202, 0x203, 1 }
    [void][KaleoProbe.Native]::PostMessageW($hwnd, 0x200, [IntPtr]::Zero, $lp)
    [void][KaleoProbe.Native]::PostMessageW($hwnd, $down, [IntPtr]$mk, $lp)
    [void][KaleoProbe.Native]::PostMessageW($hwnd, $up, [IntPtr]::Zero, $lp)
    if ($Double) {
        [void][KaleoProbe.Native]::PostMessageW($hwnd, $dbl, [IntPtr]$mk, $lp)
        [void][KaleoProbe.Native]::PostMessageW($hwnd, $up, [IntPtr]::Zero, $lp)
    }
}

# What PrintWindow draws for the taskbar, and how much of it isn't black.
function Save-PrintWindow([string]$Name) {
    $tb = Get-Taskbar
    $r = $Uia::FromHandle($tb).Current.BoundingRectangle
    $w = [Math]::Max(1, [int]$r.Width); $h = [Math]::Max(1, [int]$r.Height)
    $bitmap = New-Object Drawing.Bitmap $w, $h
    $g = [Drawing.Graphics]::FromImage($bitmap)
    $hdc = $g.GetHdc()
    $ok = [KaleoProbe.Native]::PrintWindow($tb, $hdc, 2)
    $g.ReleaseHdc($hdc); $g.Dispose()
    $lit = 0; $total = 0
    for ($y = 0; $y -lt $h; $y += 4) { for ($x = 0; $x -lt $w; $x += 4) { $total++; $c = $bitmap.GetPixel($x, $y); if ($c.R + $c.G + $c.B -gt 30) { $lit++ } } }
    $bitmap.Save((Join-Path $OutDir "$Name.png"), [Drawing.Imaging.ImageFormat]::Png)
    $bitmap.Dispose()
    Write-Host "  PrintWindow ($Name): ok=$ok ${w}x$h, $lit of $total samples not black"
}

# NotifyItemIcon buttons found from the XAML bridge window itself.
function Show-BridgeButtons([string]$When) {
    $cond = New-Object Windows.Automation.PropertyCondition($Uia::AutomationIdProperty, 'NotifyItemIcon')
    foreach ($hwnd in Get-ChildWindows (Get-Taskbar)) {
        $class = Get-ClassName $hwnd
        if ($class -notlike '*DesktopWindowContentBridge*' -and $class -notlike '*InputSite*') { continue }
        try {
            $found = @($Uia::FromHandle($hwnd).FindAll([Windows.Automation.TreeScope]::Descendants, $cond))
            Write-Host "  from $hwnd '$class' ($When): $($found.Count) NotifyItemIcon"
        } catch { Write-Host "  from $hwnd '$class' ($When): threw $($_.Exception.Message)" }
    }
}

function Invoke-Button($Button) {
    $Button.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
}

function Click-Center($Button, [bool]$Right = $false) {
    $r = $Button.Current.BoundingRectangle
    Send-Click ([int]($r.Left + $r.Width / 2)) ([int]($r.Top + $r.Height / 2)) $Right
}

function Get-Chevron {
    $root = $Uia::FromHandle((Get-Taskbar))
    $all = $root.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)
    $all | Where-Object { $_.Current.ClassName -like '*Chevron*' -or $_.Current.AutomationId -like '*Chevron*' -or $_.Current.Name -match 'hidden icons' } | Select-Object -First 1
}

# All the ways to forward each kind of click, tried on one button.
function Test-Forwarding([string]$State, [string]$Tip) {
    $b = Get-ProbeButton $Tip
    if ($null -eq $b) { Write-Host "  no button for '$Tip' ($State)"; return }
    Write-Host ''
    Write-Host "  $Tip ($State): $(Format-Element $b)"
    Try-Action "$State, $Tip, left: UIA Invoke" { Invoke-Button (Get-ProbeButton $Tip) }
    Try-Action "$State, $Tip, double: UIA Invoke twice" { $x = Get-ProbeButton $Tip; Invoke-Button $x; Invoke-Button $x }
    Try-Action "$State, $Tip, left: posted mouse click" { Send-PostedClick (Get-ProbeButton $Tip) $false }
    Try-Action "$State, $Tip, double: posted double click" { Send-PostedClick (Get-ProbeButton $Tip) $false $true }
    Try-Action "$State, $Tip, right: posted mouse click" { Send-PostedClick (Get-ProbeButton $Tip) $true } -Shot "right-posted-$State-$($Tip -replace '\W', '')"
    Try-Action "$State, $Tip, right: UIA focus, Shift+F10" { (Get-ProbeButton $Tip).SetFocus(); Send-Keys @(0x10, 0x79) } -Shot "right-shiftf10-$State-$($Tip -replace '\W', '')"
    Try-Action "$State, $Tip, right: UIA focus, menu key" { (Get-ProbeButton $Tip).SetFocus(); Send-Keys @(0x5D) }
    Try-Action "$State, $Tip, left: UIA focus, Enter" { (Get-ProbeButton $Tip).SetFocus(); Send-Keys @(0x0D) }
    Try-Action "$State, $Tip, left: UIA focus, Space" { (Get-ProbeButton $Tip).SetFocus(); Send-Keys @(0x20) }
}

$taskbar = Get-Taskbar
$savedAutoHide = Get-TaskbarAutoHide
$promoted = @{}
$probe = $null
$notify = $null
try {
    Section 'System'
    $cv = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
    Write-Host "  $($cv.ProductName) $($cv.DisplayVersion) build $($cv.CurrentBuild).$($cv.UBR)"
    Write-Host "  explorer $((Get-Item "$env:WINDIR\explorer.exe").VersionInfo.FileVersion)"
    Write-Host "  taskbar $taskbar visible=$(Test-TaskbarVisible) autohide=$savedAutoHide"

    Section 'Probe app'
    $csc = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
    $exe = Join-Path $work 'KaleoTrayProbe.exe'
    & $csc /nologo /target:winexe "/out:$exe" /r:System.Windows.Forms.dll /r:System.Drawing.dll (Join-Path $PSScriptRoot 'TrayProbe.cs') | Out-Host
    if (-not (Test-Path $exe)) { throw 'the probe app did not compile' }
    New-Item -ItemType File -Path $log -Force | Out-Null
    $probe = Start-Process -FilePath $exe -ArgumentList "`"$work`"" -PassThru
    $deadline = [Diagnostics.Stopwatch]::StartNew()
    while (@(Read-Log | Where-Object { $_ -match 'added [12] ' }).Count -lt 2 -and $deadline.ElapsedMilliseconds -lt 10000) { Start-Sleep -Milliseconds 100 }
    Read-Log | ForEach-Object { Write-Host "  app: $_" }
    Start-Sleep -Milliseconds 1500

    Section "The shell's own tray data (ITrayNotify)"
    $notifyExe = Join-Path $work 'KaleoTrayNotify.exe'
    & $csc /nologo /target:winexe "/out:$notifyExe" /r:System.Drawing.dll (Join-Path $PSScriptRoot 'TrayNotifyProbe.cs') | Out-Host
    if (Test-Path $notifyExe) {
        $notify = Start-Process -FilePath $notifyExe -ArgumentList "`"$work`" `"$OutDir`"" -PassThru
        Start-Sleep -Milliseconds 2500
        Show-Notify 'on register'
        if ($notify.HasExited) { Write-Host "  reader exited with $($notify.ExitCode)" }
    } else { Write-Host '  the reader did not compile' }

    Section 'Taskbar visible: windows, UI Automation tree, shell data'
    Save-Screen 'a-visible'
    Show-WindowTree $taskbar
    Show-UiaTree ($Uia::FromHandle($taskbar))
    Show-TrayButtons 'visible'
    Show-ProbeSettings 'first seen'
    Save-Snapshots 'first'
    $chevron = Get-Chevron
    Write-Host "  chevron: $(if ($chevron) { Format-Element $chevron } else { 'none found' })"

    Section 'Promote the probe icons (IsPromoted=1), as a user dragging them out of Hidden icons would'
    foreach ($key in Get-ProbeSettings) {
        $promoted[$key.PSPath] = (Get-ItemProperty $key.PSPath).IsPromoted
        Set-ItemProperty $key.PSPath -Name IsPromoted -Value 1 -Type DWord
    }
    Start-Sleep -Milliseconds 2000
    Show-TrayButtons 'after IsPromoted=1'
    Show-Notify 'after IsPromoted=1'
    Save-Screen 'b-promoted'

    [KaleoTrayEvents]::Watch($Uia::FromHandle($taskbar))

    Section 'Baseline with the taskbar visible: real clicks and UIA'
    foreach ($tip in 'Kaleo probe modern', 'Kaleo probe legacy') {
        $b = Get-ProbeButton $tip
        if ($null -eq $b) { Write-Host "  '$tip' is not on the visible bar"; continue }
        Try-Action "visible, $tip, real left click" { Click-Center (Get-ProbeButton $tip) }
        Try-Action "visible, $tip, real right click" { Click-Center (Get-ProbeButton $tip) $true } -Shot "right-real-visible-$($tip -replace '\W', '')"
        Try-Action "visible, $tip, real double click" { $x = Get-ProbeButton $tip; Click-Center $x; Click-Center $x }
    }
    Test-Forwarding 'visible' 'Kaleo probe modern'
    Try-Action 'visible, balloon on the modern icon' { Send-Probe 'balloon 1 Probe balloon|Shown with the taskbar visible' } -WaitMs 2500 -Shot 'c-balloon-visible'

    Save-PrintWindow 'g-printwindow-visible'
    $cached = @{ modern = (Get-ProbeButton 'Kaleo probe modern'); legacy = (Get-ProbeButton 'Kaleo probe legacy') }
    Write-Host "  cached while visible: modern=$($null -ne $cached.modern) legacy=$($null -ne $cached.legacy)"

    Section 'Hide the taskbar like the dock (auto-hide on, then SW_HIDE)'
    Set-TaskbarAutoHide $true
    Start-Sleep -Milliseconds 600
    [void][KaleoCi.Native]::ShowWindow($taskbar, 0)
    Start-Sleep -Milliseconds 800
    Write-Host "  taskbar visible=$([KaleoCi.Native]::IsWindowVisible($taskbar))"
    Save-Screen 'd-hidden'
    Show-TrayButtons 'hidden'
    Show-UiaTree ($Uia::FromHandle($taskbar)) 3

    Section 'Forwarding with the taskbar hidden'
    Test-Forwarding 'hidden' 'Kaleo probe modern'
    Test-Forwarding 'hidden' 'Kaleo probe legacy'

    Section 'Other routes with the taskbar hidden'
    Show-BridgeButtons 'hidden'
    Save-PrintWindow 'h-printwindow-hidden'
    foreach ($which in 'modern', 'legacy') {
        $e = $cached[$which]
        if ($null -eq $e) { Write-Host "  no cached $which button"; continue }
        try { Write-Host "  cached $which now: $(Format-Element $e)" } catch { Write-Host "  cached $which now: gone ($($_.Exception.Message))" }
        Try-Action "hidden, cached $which, UIA Invoke" { Invoke-Button $cached[$which] }
        Try-Action "hidden, cached $which, UIA focus, Shift+F10" { $cached[$which].SetFocus(); Send-Keys @(0x10, 0x79) } -Shot "right-cached-hidden-$which"
        Try-Action "hidden, cached $which, UIA focus, menu key" { $cached[$which].SetFocus(); Send-Keys @(0x5D) }
    }

    Section 'Shown again but collapsed (auto-hide still on, SW_SHOWNA): what a click needs for a moment'
    $clock = [Diagnostics.Stopwatch]::StartNew()
    [void][KaleoCi.Native]::ShowWindow($taskbar, 8)
    $count = 0
    while ($clock.ElapsedMilliseconds -lt 3000) {
        $count = @(Get-TrayButtons).Count
        if ($count -gt 0) { break }
        Start-Sleep -Milliseconds 20
    }
    Write-Host "  NotifyItemIcon buttons after SW_SHOWNA: $count in $($clock.ElapsedMilliseconds) ms; visible=$([KaleoCi.Native]::IsWindowVisible($taskbar))"
    Save-Screen 'i-collapsed'
    Show-TrayButtons 'collapsed'
    Save-PrintWindow 'j-printwindow-collapsed'
    Try-Action 'collapsed, modern, UIA Invoke' { Invoke-Button (Get-ProbeButton 'Kaleo probe modern') } -Shot 'k-after-collapsed-invoke'
    Try-Action 'collapsed, modern, UIA focus, Shift+F10' { (Get-ProbeButton 'Kaleo probe modern').SetFocus(); Send-Keys @(0x10, 0x79) } -Shot 'l-collapsed-shiftf10'
    Try-Action 'collapsed, legacy, UIA Invoke' { Invoke-Button (Get-ProbeButton 'Kaleo probe legacy') }
    $clock = [Diagnostics.Stopwatch]::StartNew()
    [void][KaleoCi.Native]::ShowWindow($taskbar, 0)
    Write-Host "  hidden again in $($clock.ElapsedMilliseconds) ms; visible=$([KaleoCi.Native]::IsWindowVisible($taskbar))"
    Start-Sleep -Milliseconds 500

    Section 'Updates with the taskbar hidden'
    Try-Action 'hidden, tooltip change' { Send-Probe 'tip 1 Kaleo probe modern, 3 unread' }
    Show-TrayButtons 'after the tooltip change'
    Show-Notify 'after the tooltip change, hidden'
    Try-Action 'hidden, icon change' { Send-Probe 'icon 1 #C42B1C' } -WaitMs 1500
    Show-ProbeSettings 'after the icon change'
    Show-Notify 'after the icon change, hidden'
    $last = [KaleoTrayEvents]::LastIcon
    if ($null -ne $last) {
        try { Write-Host "  the icon change's event element: $(Format-Element $last)" } catch { Write-Host "  the icon change's event element: gone" }
        Try-Action 'hidden, the event element, UIA Invoke' { Invoke-Button ([KaleoTrayEvents]::LastIcon) }
    } else { Write-Host '  no event came from a tray icon' }
    Save-Snapshots 'changed'
    Try-Action 'hidden, a new icon' { Send-Probe 'add 3' } -WaitMs 1500
    Show-TrayButtons 'after a new icon'
    Show-ProbeSettings 'after a new icon'
    Show-Notify 'after a new icon, hidden'
    Try-Action 'hidden, balloon on the modern icon' { Send-Probe 'balloon 1 Probe balloon|Shown with the taskbar hidden' } -WaitMs 2500 -Shot 'e-balloon-hidden'

    Section 'Hidden icons flyout with the taskbar hidden'
    Show-ShellPopups 'before'
    $chevron = Get-Chevron
    if ($null -ne $chevron) {
        Try-Action 'hidden, chevron Invoke' { Invoke-Button (Get-Chevron) } -WaitMs 1200 -Shot 'f-overflow-hidden'
        Show-ShellPopups 'after the chevron'
        $flyouts = Get-TrayButtons
        Write-Host "  NotifyItemIcon under the taskbar now: $($flyouts.Count)"
        $desktop = $Uia::RootElement
        $cond = New-Object Windows.Automation.PropertyCondition($Uia::AutomationIdProperty, 'NotifyItemIcon')
        $everywhere = @($desktop.FindAll([Windows.Automation.TreeScope]::Descendants, $cond))
        Write-Host "  NotifyItemIcon anywhere on the desktop: $($everywhere.Count)"
        foreach ($b in $everywhere) { Write-Host "    $(Format-Element $b)" }
        Send-Keys @(0x1B)
        Start-Sleep -Milliseconds 500
    }

    Section 'Explorer restart with the taskbar hidden'
    Get-Process explorer | Stop-Process -Force
    $deadline = [Diagnostics.Stopwatch]::StartNew()
    while ((Get-Taskbar) -eq [IntPtr]::Zero -and $deadline.ElapsedMilliseconds -lt 20000) { Start-Sleep -Milliseconds 200 }
    if ((Get-Taskbar) -eq [IntPtr]::Zero) { Start-Process explorer.exe; Start-Sleep -Seconds 5 }
    Start-Sleep -Seconds 4
    $taskbar = Get-Taskbar
    Write-Host "  new taskbar $taskbar visible=$([KaleoCi.Native]::IsWindowVisible($taskbar))"
    Read-Log | Select-Object -Last 6 | ForEach-Object { Write-Host "  app: $_" }
    Show-TrayButtons 'after Explorer restart'
    Show-ProbeSettings 'after Explorer restart'
    Show-Notify 'after Explorer restart'
    if ($null -ne $notify) { Write-Host "  reader still running: $(-not $notify.HasExited)" }
}
finally {
    Section 'Restore'
    [KaleoTrayEvents]::Stop()
    $taskbar = Get-Taskbar
    if ($taskbar -ne [IntPtr]::Zero) { [void][KaleoCi.Native]::ShowWindow($taskbar, 5) }
    Set-TaskbarAutoHide $savedAutoHide
    foreach ($path in $promoted.Keys) {
        if ($null -eq $promoted[$path]) { Remove-ItemProperty $path -Name IsPromoted -ErrorAction SilentlyContinue }
        else { Set-ItemProperty $path -Name IsPromoted -Value $promoted[$path] -Type DWord }
    }
    if ($null -ne $probe -and -not $probe.HasExited) {
        Set-Content -Path (Join-Path $work 'cmd.txt') -Value 'quit 0'
        if (-not $probe.WaitForExit(3000)) { Stop-Process -Id $probe.Id -Force }
    }
    if ($null -ne $notify -and -not $notify.HasExited) {
        New-Item -ItemType File -Force -Path (Join-Path $work 'notify-quit') | Out-Null
        if (-not $notify.WaitForExit(3000)) { Stop-Process -Id $notify.Id -Force }
        Show-Notify 'on quit'
    }
    Write-Host "  taskbar visible=$(Test-TaskbarVisible) autohide=$(Get-TaskbarAutoHide)"
    Write-Shots
}
