# The widgets stay on the desktop when Windows shows it (KD-447): Win+D, the
# strip at the dock's end, "Show desktop" in the dock's menu and Win+M. Each
# way in and out twice: every widget is seen on the desktop, and none is over
# a window once the windows are back. Then a new window, a Scene and a new
# Explorer while the desktop is shown, and Win+comma.
#
# Judged by whose window is at the middle of each widget, by the picture of
# it beside one of the bare desktop, and from the key on by a look each few
# ms: a widget over a window for one of them is said, and is red.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$OutDir
)
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
. "$PSScriptRoot\Toast.ps1"
Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing.Common, System.Drawing.Primitives, System.Threading.Thread, System.Collections, System.Runtime.InteropServices -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
namespace KaleoCi {
    public static class OnDesktop {
        [StructLayout(LayoutKind.Sequential)] struct Spot { public int X, Y; }
        [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Spot at);
        [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr hwnd, uint flags);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr hwnd, StringBuilder name, int max);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr hwnd, StringBuilder text, int max);
        [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
        [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr hwnd, IntPtr after, int x, int y, int w, int h, uint flags);

        public static IntPtr At(int x, int y) { return GetAncestor(WindowFromPoint(new Spot { X = x, Y = y }), 2); }
        public static string Class(IntPtr hwnd) { var name = new StringBuilder(128); GetClassNameW(hwnd, name, 128); return name.ToString(); }
        // The menu that asks for the desktop lies over a widget while it is
        // open, and is no window that came back (run 51960852804: Date was
        // seen again as it closed, and that was called a flash).
        static bool IsPopup(IntPtr hwnd) { var title = new StringBuilder(64); GetWindowTextW(hwnd, title, 64); var t = title.ToString(); return t == "Kaleo Dock menu" || t == "Kaleo Dock previews" || t == "Kaleo Dock tooltip"; }
        // W the widgets, D the desktop, k a menu of Kaleo's own, and a any
        // other window.
        static char Kind(int x, int y, IntPtr widgets) {
            var hwnd = At(x, y);
            if (hwnd == widgets) return 'W';
            var name = Class(hwnd);
            return name == "Progman" || name == "WorkerW" ? 'D' : IsPopup(hwnd) ? 'k' : 'a';
        }
        public static string Look(int[] spots, IntPtr widgets) {
            var kinds = new StringBuilder();
            for (int i = 0; i < spots.Length; i += 2) kinds.Append(Kind(spots[i], spots[i + 1], widgets));
            return kinds.ToString();
        }

        static volatile bool filming;
        static Thread thread;
        static List<KeyValuePair<long, string>> film;
        static int looks;
        public static void Start(int[] spots, IntPtr widgets) {
            film = new List<KeyValuePair<long, string>>();
            looks = 0; filming = true;
            thread = new Thread(() => {
                var clock = Stopwatch.StartNew();
                string last = null;
                while (filming) {
                    var now = Look(spots, widgets);
                    looks++;
                    if (now != last) { film.Add(new KeyValuePair<long, string>(clock.ElapsedMilliseconds, now)); last = now; }
                    Thread.Sleep(1);
                }
                film.Add(new KeyValuePair<long, string>(clock.ElapsedMilliseconds, "end"));
            });
            thread.Start();
        }
        // Each change as "ms:kinds".
        public static string[] Stop() {
            filming = false; thread.Join();
            var said = new List<string>();
            foreach (var one in film) said.Add(one.Key + ":" + one.Value);
            return said.ToArray();
        }
        public static int Looks { get { return looks; } }

        // The part of the picture that is another colour, 0 to 1.
        public static double Differs(Bitmap one, Bitmap other, Rectangle part) {
            BitmapData a = one.LockBits(part, ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
            BitmapData b = other.LockBits(part, ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
            try {
                var p = new byte[a.Stride * part.Height]; var q = new byte[b.Stride * part.Height];
                Marshal.Copy(a.Scan0, p, 0, p.Length); Marshal.Copy(b.Scan0, q, 0, q.Length);
                int off = 0;
                for (int y = 0; y < part.Height; y++) for (int x = 0; x < part.Width; x++) {
                    int i = y * a.Stride + x * 4;
                    if (Math.Abs(p[i] - q[i]) > 24 || Math.Abs(p[i + 1] - q[i + 1]) > 24 || Math.Abs(p[i + 2] - q[i + 2]) > 24) off++;
                }
                return (double)off / (part.Width * part.Height);
            } finally { one.UnlockBits(a); other.UnlockBits(b); }
        }
    }
}
'@
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

$results = [Collections.Generic.List[object]]::new()
function Skip-Case([string]$Why) { Write-Host "  NOT JUDGED: $Why"; $script:unjudged = $Why }
function Assert([bool]$Condition, [string]$Message) { if (-not $Condition) { throw $Message } }
function Record([string]$Name, [scriptblock]$Body) {
    Write-Host "::group::$Name"
    $script:unjudged = $null
    try {
        & $Body
        if ($Covered.Count -and -not $script:unjudged) { Skip-Case "a window of Windows' own lies over $(($Covered | ForEach-Object { $Names[$_.kind] }) -join ', ')" }
        $result = if ($script:unjudged) { 'NOT JUDGED' } else { 'pass' }
        $results.Add([pscustomobject]@{ Case = $Name; Result = $result; Detail = "$script:unjudged" })
        Write-Host "$($result.ToUpperInvariant()) $Name"
    } catch {
        $results.Add([pscustomobject]@{ Case = $Name; Result = 'FAIL'; Detail = "$_" })
        Write-Host "::error::FAIL $Name : $_"
        Get-Content $script:LogFile -Tail 25 | ForEach-Object { Write-Host "  kaleo.log: $_" }
        Save-Picture "fail-$($results.Count)"
    } finally { Write-Host '::endgroup::' }
}

function Send-Keys([byte[]]$Keys) {
    $kind = { param($key) if ($key -eq 0x5B) { 1 } else { 0 } }
    foreach ($key in $Keys) { [KaleoCi.OnDesktop]::keybd_event($key, 0, (& $kind $key), [UIntPtr]::Zero) }
    Start-Sleep -Milliseconds 30
    $up = [byte[]]$Keys.Clone()
    [array]::Reverse($up)
    foreach ($key in $up) { [KaleoCi.OnDesktop]::keybd_event($key, 0, ((& $kind $key) -bor 2), [UIntPtr]::Zero) }
}
$WinD = [byte[]](0x5B, 0x44); $WinM = [byte[]](0x5B, 0x4D); $WinShiftM = [byte[]](0x5B, 0x10, 0x4D)

# The desktop above the dock, for a person to look at: half size, in the log
# too.
function Get-Picture {
    $work = Get-WindowRect (Get-Widgets)
    Get-ScreenBitmap $work.Left $work.Top ($work.Right - $work.Left) ($work.Bottom - $work.Top)
}
function Save-Picture([string]$Name) {
    $full = Get-ScreenBitmap 0 0 ([KaleoCi.Native]::GetSystemMetrics(0)) ([KaleoCi.Native]::GetSystemMetrics(1))
    $half = [Drawing.Bitmap]::new($full, [int]($full.Width / 2), [int]($full.Height / 2))
    $full.Dispose()
    $path = Join-Path $OutDir "$Name.png"
    $half.Save($path, [Drawing.Imaging.ImageFormat]::Png)
    $half.Dispose()
    $data = [Convert]::ToBase64String([IO.File]::ReadAllBytes($path))
    $count = [Math]::Ceiling($data.Length / 12000)
    for ($i = 0; $i -lt $count; $i++) {
        Write-Host "KALEO_SHOT on-desktop-$Name $($i + 1)/$count $($data.Substring($i * 12000, [Math]::Min(12000, $data.Length - $i * 12000)))"
    }
}

function Get-Widgets { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock widgets') }
$Sizes = @{ S = 164, 164; M = 344, 164; L = 344, 344 }
$Placed = @(
    [pscustomobject]@{ id = 1; kind = 'analogClock'; size = 'L'; x = 24; y = 24 }
    [pscustomobject]@{ id = 2; kind = 'memory'; size = 'M'; x = 384; y = 24 }
    [pscustomobject]@{ id = 3; kind = 'cpu'; size = 'M'; x = 384; y = 204 }
    [pscustomobject]@{ id = 4; kind = 'date'; size = 'S'; x = 384; y = 384 }
    [pscustomobject]@{ id = 5; kind = 'quickNote'; size = 'S'; x = 564; y = 384 }
)
# A window of Windows' own that clear-desk.ps1 couldn't close, each place as
# "left,top,right,bottom": the widgets under it are left out, the others are
# judged as ever, and no case counts as passed.
$Names = @{ analogClock = 'the clock'; memory = 'Memory'; cpu = 'CPU'; date = 'Date'; quickNote = 'Quick note' }
$Over = @("$env:KALEO_DESK_COVERED" -split ';' | Where-Object { $_ } | ForEach-Object { $l, $t, $r, $b = [int[]]($_ -split ','); [Drawing.Rectangle]::FromLTRB($l, $t, $r, $b) })
$Covered = @($Placed | Where-Object { $one = [Drawing.Rectangle]::new($_.x, $_.y, $Sizes[$_.size][0], $Sizes[$_.size][1]); @($Over | Where-Object { $_.IntersectsWith($one) }).Count })
$Judged = @($Placed | Where-Object { $_ -notin $Covered })
if ($Covered.Count) { Write-Host "::warning::a window of Windows' own lies over $(($Covered | ForEach-Object { $Names[$_.kind] }) -join ', '): no case here can pass" }
$Seen = 'W' * $Judged.Count; $Under = 'a' * $Judged.Count
$Named = ($Judged | ForEach-Object { $Names[$_.kind] }) -join ', '
$Spots = [int[]]@($Judged | ForEach-Object { $_.x + $Sizes[$_.size][0] / 2; $_.y + $Sizes[$_.size][1] / 2 })
function Get-Look { [KaleoCi.OnDesktop]::Look($Spots, (Get-Widgets)) }

# Windows lifts the desktop to right under the windows that are always on
# top. The widgets go between them, and must not become one of those.
function Assert-NotTopmost([string]$What) {
    $style = [KaleoCi.Native]::GetWindowLongW((Get-Widgets), -20)
    Assert (($style -band 0x8) -eq 0) "$What`: the widgets' window should not be always on top (its extended style is 0x$('{0:x8}' -f $style))"
}

# All of them on the desktop within $TimeoutMs of its being up, and for 1 s
# after, drawn as on the bare desktop but for what moves in them. Windows may
# take 2 s to answer Win+D (run 52065754195), so that wait is one of its own,
# and how long the desktop was there without them is said each time.
function Assert-OnDesktop([string]$What, [int]$TimeoutMs = 2000, [switch]$Typing) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ((Get-Look) -cmatch 'a' -and $clock.ElapsedMilliseconds -lt 5000) { Start-Sleep -Milliseconds 10 }
    $up = $clock.ElapsedMilliseconds
    while ((Get-Look) -ne $Seen -and $clock.ElapsedMilliseconds - $up -lt $TimeoutMs) { Start-Sleep -Milliseconds 10 }
    $bare = $clock.ElapsedMilliseconds - $up
    $clock.Restart()
    while ($clock.ElapsedMilliseconds -lt 1000) {
        $look = Get-Look
        if ($look -ne $Seen) {
            Save-Picture ($What -replace '\W+', '-')
            throw "$What`: every widget should be on the desktop; at $Named there is $look (W the widget, D the desktop, a a window)"
        }
        Start-Sleep -Milliseconds 20
    }
    if ($script:bare) {
        $now = Get-Picture
        try {
            foreach ($one in $Judged) {
                $part = [Drawing.Rectangle]::new($one.x + 12, $one.y + 12, $Sizes[$one.size][0] - 24, $Sizes[$one.size][1] - 24)
                $off = [KaleoCi.OnDesktop]::Differs($script:bare, $now, $part)
                if ($off -gt 0.3) {
                    Save-Picture ($What -replace '\W+', '-')
                    throw "$What`: $($one.kind) should look as on the bare desktop, $([int]($off * 100)) % of it is another colour"
                }
            }
        } finally { $now.Dispose() }
    }
    $front = [KaleoCi.Native]::GetForegroundWindow()
    if (-not $Typing) { Assert ($front -ne (Get-Widgets)) "$What`: the widgets should not take the keyboard" }
    Assert-NotTopmost $What
    Write-Host "  $What`: the desktop was up after $up ms at most and bare for $bare ms; in front: $([KaleoCi.OnDesktop]::Class($front))"
}
# The window in front is over all of them again, and they are under it.
function Assert-UnderWindows([string]$What) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ((Get-Look) -ne $Under -and $clock.ElapsedMilliseconds -lt 4000) { Start-Sleep -Milliseconds 10 }
    Start-Sleep -Milliseconds 800
    $look = Get-Look
    if ($look -ne $Under) { Save-Picture ($What -replace '\W+', '-') }
    Assert ($look -eq $Under) "$What`: the windows should be over every widget again; there is $look (W the widget, D the desktop, a a window)"
    Assert-NotTopmost $What
}
# Films $Act from its start for 2.5 s. A widget seen after a window was back
# over it lay over that window.
function Invoke-Filmed([string]$What, [scriptblock]$Act) {
    [KaleoCi.OnDesktop]::Start($Spots, (Get-Widgets))
    & $Act
    Start-Sleep -Milliseconds 2500
    $film = [KaleoCi.OnDesktop]::Stop()
    Write-Host "  $What (ms:$Named, $([KaleoCi.OnDesktop]::Looks) looks): $($film -join ' ')"
    return $film
}
function Assert-NoFlash([string]$What, [string[]]$Film) {
    for ($spot = 0; $spot -lt $Judged.Count; $spot++) {
        $back = $false
        foreach ($one in $Film) {
            $ms, $kinds = $one -split ':'
            if ($kinds -eq 'end') { break }
            if ($kinds[$spot] -eq 'a') { $back = $true }
            elseif ($back -and $kinds[$spot] -ne 'k') { throw "$What`: $($Names[$Judged[$spot].kind]) flashed over a window $ms ms after the key" }
        }
    }
}

function Find-InDock([string]$Pattern) {
    $root = [Windows.Automation.AutomationElement]::FromHandle([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock'))
    $button = New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
    $root.FindAll([Windows.Automation.TreeScope]::Descendants, $button) | Where-Object { $_.Current.Name -match $Pattern } | Select-Object -First 1
}
function Invoke-DockButton([string]$Pattern) {
    Move-Pointer 0 0
    Start-Sleep -Milliseconds 600
    Wait-Until -What "$Pattern in the dock" -Condition { $script:button = Find-InDock $Pattern; $null -ne $script:button } | Out-Null
    $r = $script:button.Current.BoundingRectangle
    Send-Click ([int]($r.X + $r.Width / 2)) ([int]($r.Y + $r.Height / 2))
}
function Select-ShowDesktop {
    $at = Get-DockEmptyPoint
    [void](Open-ContextMenu $at.X $at.Y)
    Invoke-MenuItem 'Show desktop'
}
function Open-App([switch]$Maximised) {
    $app = Start-Process notepad -PassThru
    Wait-Until -What 'the app window' -Condition { $app.Refresh(); $app.MainWindowHandle -ne [IntPtr]::Zero } | Out-Null
    if ($Maximised) { [void][KaleoCi.Native]::ShowWindow($app.MainWindowHandle, 3) }
    # Over all of them, and not maximised.
    else { [void][KaleoCi.OnDesktop]::SetWindowPos($app.MainWindowHandle, [IntPtr]::Zero, 10, 10, 780, 560, 0x40) }
    return $app
}

# Both up again, whatever a case left: minimised first, as Windows brings a
# window to the front for a script only from there.
function Restore-Apps {
    foreach ($app in $apps) {
        [void][KaleoCi.Native]::ShowWindow($app.MainWindowHandle, 6)
        Start-Sleep -Milliseconds 300
        [void][KaleoCi.Native]::ShowWindow($app.MainWindowHandle, 9)
        Start-Sleep -Milliseconds 300
    }
}

$null = Install-Dock $Installer
$dock = Find-InstalledDock
$settingsFile = Join-Path $script:DataDir 'settings.json'
if (-not (Test-Path $settingsFile)) {
    $first = Start-Dock $dock
    Wait-Until -What 'settings.json' -Condition { Test-Path $settingsFile } | Out-Null
    Stop-Dock $dock $first.Process
}
$settingsWere = Get-Content $settingsFile -Raw
$run = $null
$apps = @()
$script:bare = $null
Start-UiAutomation
try {
    $settings = $settingsWere | ConvertFrom-Json
    $settings | Add-Member -NotePropertyName widgets -NotePropertyValue ([pscustomobject]@{ items = $Placed }) -Force
    Set-Content -Path $settingsFile -Value ($settings | ConvertTo-Json -Depth 12) -Encoding utf8NoBOM
    # The runner keeps a terminal of its own open.
    (New-Object -ComObject Shell.Application).MinimizeAll()
    Start-Sleep -Milliseconds 1500
    Move-Pointer 0 0
    $run = Start-Dock $dock
    Wait-Until -What 'the widgets window' -Condition { $w = Get-Widgets; $w -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($w) } | Out-Null
    Start-Sleep -Seconds 5

    Record 'The bare desktop has all its widgets' {
        Assert-OnDesktop 'bare desktop'
        $script:bare = Get-Picture
        Save-Picture 'bare'
    }
    # One maximised, so the widgets' page rests under it, and one that isn't.
    $apps += Open-App -Maximised
    $apps += Open-App
    Assert-UnderWindows 'two apps open'

    $ways = @(
        @{ Name = 'Win+D'; In = { Send-Keys $WinD }; Out = { Send-Keys $WinD } }
        @{ Name = 'the strip at the dock''s end'; In = { Invoke-DockButton '^Show desktop$' }; Out = { Invoke-DockButton '^Show desktop$' } }
        @{ Name = '"Show desktop" in the dock''s menu'; In = { Select-ShowDesktop }; Out = { Select-ShowDesktop } }
        @{ Name = 'Win+M'; In = { Send-Keys $WinM }; Out = { Send-Keys $WinShiftM } }
    )
    foreach ($way in $ways) {
        Record "$($way.Name): every widget is on the desktop, twice, and under the windows after it" {
            foreach ($n in 1, 2) {
                [void](Invoke-Filmed "$($way.Name), shown, $n of 2" $way.In)
                Assert-OnDesktop "$($way.Name), shown, $n of 2"
                if ($n -eq 1) { Save-Picture ("shown-by-$($way.Name)" -replace '\W+', '-') }
                $film = Invoke-Filmed "$($way.Name), back, $n of 2" $way.Out
                Assert-UnderWindows "$($way.Name), back, $n of 2"
                Assert-NoFlash "$($way.Name), back, $n of 2" $film
                foreach ($app in $apps) { $app.Refresh(); Assert (-not $app.HasExited -and -not [KaleoCi.Native]::IsIconic($app.MainWindowHandle)) "$($way.Name): both windows should be back" }
            }
        }
    }

    # The windows come back one by one there, and a widget was over one of them
    # for 2 to 15 ms, in some rounds only (KD-482): so more of them, and how
    # many it was in is said.
    Record 'Win+M, twenty more times: no widget is over a window as they come back' {
        $flashes = [Collections.Generic.List[string]]::new()
        $rounds = 20
        foreach ($n in 1..$rounds) {
            Send-Keys $WinM
            Assert-OnDesktop "Win+M, shown, $n of $rounds more"
            $film = Invoke-Filmed "Win+M, back, $n of $rounds more" { Send-Keys $WinShiftM }
            Assert-UnderWindows "Win+M, back, $n of $rounds more"
            try { Assert-NoFlash "round $n" $film } catch { $flashes.Add("$_") }
        }
        Write-Host "  a widget over a window in $($flashes.Count) of $rounds rounds"
        Assert ($flashes.Count -eq 0) "in $($flashes.Count) of $rounds rounds: $($flashes -join '; ')"
    }

    # What a user does next: press a widget, and type in one. $free is the
    # desktop beside the widgets, where both apps lie when they are up.
    Record 'A click on a widget and a word typed in one leave the desktop shown, and Win+D brings the windows back' {
        function Assert-DesktopStays([string]$What) {
            $free = [KaleoCi.OnDesktop]::Class([KaleoCi.OnDesktop]::At(760, 500))
            if ($free -notin 'Progman', 'WorkerW') { Save-Picture ($What -replace '\W+', '-') }
            Assert ($free -in 'Progman', 'WorkerW') "$What`: the desktop should stay, there is a '$free' beside the widgets"
        }
        Restore-Apps
        Assert-UnderWindows 'the apps, up'
        Send-Keys $WinD
        Assert-OnDesktop 'Win+D'
        Send-Click $Spots[0] $Spots[1]
        Start-Sleep -Milliseconds 700
        Assert-OnDesktop 'after a click on the clock'
        Assert-DesktopStays 'after a click on the clock'
        Send-Keys $WinD
        Assert-UnderWindows 'Win+D after the click on the clock'

        Send-Keys $WinD
        Assert-OnDesktop 'Win+D, before the note'
        $edit = New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Edit)
        Wait-Until -What 'the note to type in' -Condition {
            $script:note = [Windows.Automation.AutomationElement]::FromHandle((Get-Widgets)).FindFirst([Windows.Automation.TreeScope]::Descendants, $edit)
            $null -ne $script:note
        } | Out-Null
        $read = {
            $value = $null
            if ($script:note.TryGetCurrentPattern([Windows.Automation.ValuePattern]::Pattern, [ref]$value)) { $value.Current.Value }
        }
        $was = & $read
        $r = $script:note.Current.BoundingRectangle
        Send-Click ([int]($r.X + $r.Width / 2)) ([int]($r.Y + $r.Height / 2))
        Start-Sleep -Milliseconds 700
        foreach ($key in 0x44, 0x45, 0x53, 0x4B) { Send-Keys ([byte[]]@($key)); Start-Sleep -Milliseconds 60 }
        Start-Sleep -Milliseconds 700
        $typed = & $read
        Save-Picture 'typed-in-a-note'
        Assert ("$typed" -match 'desk') "the word typed should stand in the note; it was '$was' and is '$typed'"
        Assert-OnDesktop 'after typing in the note' -Typing
        Assert-DesktopStays 'after typing in the note'
        Send-Keys $WinD
        Assert-UnderWindows 'Win+D after typing in the note'
    }
    Record 'The desktop''s own icons can be clicked beside the widgets' {
        Send-Keys $WinD
        Assert-OnDesktop 'Win+D'
        $class = [KaleoCi.OnDesktop]::Class([KaleoCi.OnDesktop]::At(760, 500))
        Assert ($class -in 'Progman', 'WorkerW') "beside the widgets a click should reach the desktop, it reaches a '$class'"
        Send-Click 760 500
        Start-Sleep -Milliseconds 700
        Assert-OnDesktop 'after a click on the desktop'
    }
    Record 'A new window opens over the widgets while the desktop is shown' {
        if ((Get-Look) -ne $Seen) { Send-Keys $WinD; Assert-OnDesktop 'Win+D' }
        $new = $null
        try {
            $new = Open-App
            Start-Sleep -Seconds 1
            Assert-UnderWindows 'a new window over the shown desktop'
        } finally { if ($new) { $new | Stop-Process -Force -ErrorAction SilentlyContinue }; Start-Sleep -Seconds 1 }
    }
    Restore-Apps

    Record 'A Scene and the desktop again, by key, while the desktop is shown' {
        if ((Get-Look) -ne $Seen) { Send-Keys $WinD }
        Assert-OnDesktop 'Win+D'
        Send-Keys ([byte[]](0x12, 0x36))
        Start-Sleep -Seconds 4
        Send-Keys ([byte[]](0x12, 0x30))
        Start-Sleep -Seconds 4
        Assert-OnDesktop 'after Code and back'
    }
    Record 'Explorer starts again: the widgets are on the new desktop, and Win+D shows them' {
        $at = Get-LogLength
        Get-Process explorer | Stop-Process -Force
        Start-Sleep -Seconds 3
        if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe }
        Wait-Until -TimeoutMs 30000 -What 'the dock back with the new Explorer' -Condition { (Read-LogSince $at) -match 'Explorer restarted; claiming the dock band again' } | Out-Null
        Start-Sleep -Seconds 6
        foreach ($app in $apps) { [void][KaleoCi.Native]::ShowWindow($app.MainWindowHandle, 6) }
        (New-Object -ComObject Shell.Application).MinimizeAll()
        Start-Sleep -Seconds 1
        Assert-OnDesktop 'the new desktop'
        Restore-Apps
        Assert-UnderWindows 'the apps on the new desktop'
        Send-Keys $WinD
        Assert-OnDesktop 'Win+D on the new desktop'
        Send-Keys $WinD
        Assert-UnderWindows 'the second Win+D on the new desktop'
    }
    # KD-528: the widgets' window was always on top from here on.
    Record 'An app opened over the new desktop while it is shown is over the widgets' {
        Restore-Apps
        Send-Keys $WinD
        Assert-OnDesktop 'Win+D, before the app opens'
        $script:new = $null
        try {
            $film = Invoke-Filmed 'an app opens' { $script:new = Open-App }
            Assert-UnderWindows 'the app that opened'
            Assert-NoFlash 'the app that opened' $film
        } finally { if ($script:new) { $script:new | Stop-Process -Force -ErrorAction SilentlyContinue }; Start-Sleep -Seconds 1 }
    }
    Record 'Win+comma, a look at the desktop: the widgets are part of it' {
        Restore-Apps
        $before = Get-Picture
        [KaleoCi.OnDesktop]::keybd_event(0x5B, 0, 1, [UIntPtr]::Zero)
        [KaleoCi.OnDesktop]::keybd_event(0xBC, 0, 0, [UIntPtr]::Zero)
        Start-Sleep -Milliseconds 1200
        $now = Get-Picture
        Save-Picture 'win-comma'
        [KaleoCi.OnDesktop]::keybd_event(0xBC, 0, 2, [UIntPtr]::Zero)
        [KaleoCi.OnDesktop]::keybd_event(0x5B, 0, 3, [UIntPtr]::Zero)
        try {
            # Beside the widgets first: is this a look at the desktop at all?
            $beside = [Drawing.Rectangle]::new(740, 470, 60, 60)
            if ([KaleoCi.OnDesktop]::Differs($before, $now, $beside) -lt 0.5) { Skip-Case 'Windows shows no desktop for Win+comma here' }
            else {
                foreach ($one in $Judged) {
                    $part = [Drawing.Rectangle]::new($one.x + 12, $one.y + 12, $Sizes[$one.size][0] - 24, $Sizes[$one.size][1] - 24)
                    $off = [KaleoCi.OnDesktop]::Differs($script:bare, $now, $part)
                    Assert ($off -le 0.3) "$($one.kind) should be seen, $([int]($off * 100)) % of it is another colour"
                }
            }
        } finally { $before.Dispose(); $now.Dispose() }
    }
    # One window, so its button brings it and shows no previews.
    $apps[0] | Stop-Process -Force
    $apps = @($apps[1])
    Record 'Win+D, then the app''s button in the dock, twice: the app is over the widgets' {
        Restore-Apps
        foreach ($n in 1, 2) {
            Send-Keys $WinD
            Assert-OnDesktop "Win+D, $n of 2"
            $film = Invoke-Filmed "the app's button, $n of 2" { Invoke-DockButton 'Notepad' }
            Assert-UnderWindows "the app's button, $n of 2"
            Assert-NoFlash "the app's button, $n of 2" $film
        }
    }
    # Two others stay minimised, right on the desktop, while one comes back
    # through them (KD-482).
    Record 'One of three minimised windows comes back by its button in the dock, three times' {
        $others = @(foreach ($program in 'charmap', 'mspaint') { try { Start-Process $program -PassThru } catch { Write-Host "  $program doesn't open here: $_" } })
        try {
            Start-Sleep -Seconds 3
            $others = @($others | Where-Object { $_.Refresh(); -not $_.HasExited -and $_.MainWindowHandle -ne [IntPtr]::Zero })
            if (-not $others.Count) { Skip-Case 'no other program opened a window here' }
            else {
                Write-Host "  $($others.Count) others stay minimised"
                Restore-Apps
                foreach ($n in 1..3) {
                    foreach ($app in @($others) + $apps) { [void][KaleoCi.Native]::ShowWindow($app.MainWindowHandle, 6) }
                    Assert-OnDesktop "all minimised, $n of 3"
                    $film = Invoke-Filmed "one comes back, $n of 3" { Invoke-DockButton 'Notepad' }
                    Assert-UnderWindows "one comes back, $n of 3"
                    Assert-NoFlash "one comes back, $n of 3" $film
                    foreach ($app in $others) { Assert ([KaleoCi.Native]::IsIconic($app.MainWindowHandle)) 'the others should stay minimised' }
                }
            }
        } finally { foreach ($app in $others) { if (-not $app.HasExited) { $app | Stop-Process -Force -ErrorAction SilentlyContinue } } }
    }
} finally {
    foreach ($app in $apps) { if (-not $app.HasExited) { $app | Stop-Process -Force -ErrorAction SilentlyContinue } }
    if ($run) { Stop-Dock $dock $run.Process }
    Set-Content -Path $settingsFile -Value $settingsWere -Encoding utf8NoBOM -NoNewline
    if ($script:bare) { $script:bare.Dispose() }
}

$results | Format-Table -AutoSize -Wrap | Out-String | Write-Host
if ($env:GITHUB_STEP_SUMMARY) {
    "### The widgets stay on the desktop (KD-447)`n`n| Case | Result |`n|---|---|`n$(($results | ForEach-Object { "| $($_.Case) | $($_.Result) $($_.Detail) |" }) -join "`n")" | Out-File -Append $env:GITHUB_STEP_SUMMARY
}
$failed = @($results | Where-Object Result -eq 'FAIL')
$notJudged = @($results | Where-Object Result -eq 'NOT JUDGED')
if ($notJudged.Count) { Write-Host "::warning::NOT JUDGED, $($notJudged.Count) of $($results.Count) cases: $(($notJudged | ForEach-Object Case) -join '; ')" }
if ($failed.Count) { throw "$($failed.Count) of $($results.Count) cases failed: $(($failed | ForEach-Object Case) -join '; ')" }
Write-Host "$($results.Count - $notJudged.Count) of $($results.Count) cases passed$(if ($notJudged.Count) { ", $($notJudged.Count) NOT JUDGED: $(($notJudged | ForEach-Object Case) -join '; ')" })"
