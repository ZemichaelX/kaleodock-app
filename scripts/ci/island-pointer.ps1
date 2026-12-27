# The Island's pointer (kaleo_core::island, src-tauri/src/island.rs,
# crates/core/src/win/sensor.rs). The Island's window is larger than the
# Island and shows nothing around it, so it never takes the pointer: it is
# click-through for good. A sensor takes the pointer instead: a window that
# draws nothing, cut to the visible surface and never to more, on a thread
# of its own. Whatever a mouse, a finger or a pen does beside the surface
# must reach the window behind as the user did it, with nothing lost,
# nothing doubled and nothing made up, whatever the page or the app's own
# thread is doing. There is no mouse hook: a line of the log that speaks of
# one fails the check it is in.
#
# A window behind the Island logs everything the mouse does on it, in
# order (backdrop.ps1, -EventLog), and holds a text box that has the
# keyboard. Do Not Disturb, switched on by the bench build's `quiet-auto`
# cue, is the live state: it lasts, and the exit puts it back. The core
# logs where the surface rests on screen (`island: surface spans=[(l, r)]
# top=t bottom=b`), and the points are 3 px outside it: off each end,
# above, below, and off each of the four curves.
#
# One check, at one point, of one thing the mouse does:
#   1. the pointer comes onto the surface with real input and rests there.
#      The log must say `island: the pointer is on the surface` (so the
#      check is not passed by a hover that never started);
#   2. the pointer moves to the point (real input), and does one of:
#        left    a click:        down L 1, up L
#        double  a double-click: down L 1, up L, down L 2, double L, up L
#        right   a right click:  down R 1, up R
#        middle  a middle click: down M 1, up M
#        drag    press, five moves away, let go:
#                                down L 1, drag L (three or more), up L
#   3. the backdrop's log must hold exactly those lines, in that order, the
#      first press at the point, and for `left` within 250 ms. The app's
#      log must say `island: the pointer left the surface`. The text box
#      behind must not have lost the keyboard.
# No count is ever loosened: an extra press, a missing release or a second
# double-click fails.
#
# The cases, at each display scale (100%, 125%, 150% and 175%):
#   - at rest: no hover at all, a click beside the surface lands;
#   - page alive: every point, all five;
#   - mid-way: what can be seen can be clicked, and nothing that can't.
#     While the hover level opens, and while it closes, a click just
#     inside the larger shape lands behind: only what is drawn and stays
#     takes the pointer. Each must fall between the log's `island: surface
#     on its way` and `island: surface at rest`. And the pointer moved
#     down into the opening level, onto a part still to come, keeps it
#     open, with no close and reopen;
#   - a finger and a pen: a tap on the Island opens it, and the next tap,
#     beside it, reaches the window behind; so does a finger's tap beside
#     it while a mouse rests on it;
#   - app frozen: the bench's cue Local\KaleoBenchIslandFreeze makes the
#     app's own thread sleep for five seconds. One point, all five, each
#     inside a freeze of its own;
#   - page hung: the cue Local\KaleoBenchIslandHang makes the Island's page
#     run a loop for half a minute. Two points (an end and a curve), all
#     five;
#   - page gone: during a recycle (bench `recycle-now`), a click where the
#     surface was lands on the backdrop;
#   - after the recycle: one point, all five, on the reloaded page;
#   - Narrator's way in: UI Automation's element at the middle of the
#     hover level's button is that button, not the sensor's window. Then a
#     real click where the button will be, made while the hover level is
#     still opening and has just grown to the pointer, reaches the button
#     (Do Not Disturb goes off) and nothing lands on the window behind.
#
# -Gap: the same in the gap of a split. A calendar with an event every half
# hour (scripts/ci/half-hourly.ics) gives a second live state, so the
# Island shows two capsules, 6 DIP apart. The gap is not the Island's. The
# pointer comes onto the left capsule and moves into the middle of the gap
# (resting on a capsule would open the panel over the gap). All five, page
# alive and page hung. Each case starts from the two capsules at rest, and
# the pointer is on the capsule for less than the 150 ms the app waits
# before it opens: how long is measured, and a pass that took longer says
# nothing of the app and is made again, three times in all (KD-491).
#
# -Lowered: the dock as a program not run as administrator. It is started
# with a token Windows itself calls not elevated (the run fails if it does
# not), and the pointer cases are judged whenever the Island's window is
# made. Both integrity levels are logged. Windows lets a lower process
# neither see nor take what the pointer does on a higher window, so where
# the dock's level is below the window's, that is an admin's window
# behind; where it is not (a runner with account control off keeps such a
# token at high integrity), the run says a window above the dock was not
# judged. At rest and page alive, every point, all five.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$BenchDir,
    [Parameter(Mandatory)] [string]$OutDir,
    [int[]]$Scales = @(100, 125, 150, 175),
    [switch]$Gap,
    [switch]$Lowered,
    # The file of stalls this job's own test asks for, for the UI stalls
    # step (scripts/ci/ui-stalls.ps1 -Asked): one job, one file.
    [string]$AskedStalls = ''
)
$ErrorActionPreference = 'Stop'
. $PSScriptRoot/Kaleo.ps1
. $PSScriptRoot/Win32.ps1
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, WindowsBase

# A finger's and a pen's taps as Windows makes them from a touch screen, a
# process's integrity level, and a process started at medium integrity.
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
namespace KaleoCi {
public static class Inject {
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential)]
    public struct POINTER_INFO {
        public uint pointerType; public uint pointerId; public uint frameId; public uint pointerFlags;
        public IntPtr sourceDevice; public IntPtr hwndTarget;
        public POINT ptPixelLocation; public POINT ptHimetricLocation;
        public POINT ptPixelLocationRaw; public POINT ptHimetricLocationRaw;
        public uint dwTime; public uint historyCount; public int InputData; public uint dwKeyStates;
        public ulong PerformanceCount; public int ButtonChangeType;
    }
    [StructLayout(LayoutKind.Sequential)]
    public struct POINTER_TOUCH_INFO {
        public POINTER_INFO pointerInfo; public uint touchFlags; public uint touchMask;
        public RECT rcContact; public RECT rcContactRaw; public uint orientation; public uint pressure;
    }
    [StructLayout(LayoutKind.Sequential)]
    public struct POINTER_PEN_INFO {
        public POINTER_INFO pointerInfo; public uint penFlags; public uint penMask;
        public uint pressure; public uint rotation; public int tiltX; public int tiltY;
    }
    [StructLayout(LayoutKind.Explicit)]
    public struct POINTER_TYPE_INFO {
        [FieldOffset(0)] public uint type;
        [FieldOffset(8)] public POINTER_TOUCH_INFO touchInfo;
        [FieldOffset(8)] public POINTER_PEN_INFO penInfo;
    }
    [DllImport("user32.dll", SetLastError = true)] static extern bool InitializeTouchInjection(uint maxCount, uint mode);
    [DllImport("user32.dll", SetLastError = true)] static extern bool InjectTouchInput(uint count, [In] POINTER_TOUCH_INFO[] contacts);
    [DllImport("user32.dll", SetLastError = true)] static extern IntPtr CreateSyntheticPointerDevice(uint pointerType, uint maxCount, uint mode);
    [DllImport("user32.dll", SetLastError = true)] static extern bool InjectSyntheticPointerInput(IntPtr device, [In] POINTER_TYPE_INFO[] info, uint count);

    [DllImport("user32.dll")] static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
    /// A key, down and up, to whichever window has the keyboard.
    public static void Key(byte key) {
        keybd_event(key, 0, 0, UIntPtr.Zero);
        System.Threading.Thread.Sleep(30);
        keybd_event(key, 0, 2, UIntPtr.Zero); // KEYEVENTF_KEYUP
    }

    const uint INRANGE = 0x2, INCONTACT = 0x4, FIRSTBUTTON = 0x10, DOWN = 0x10000, UPDATE = 0x20000, UP = 0x40000;
    static bool touchReady;
    static IntPtr pen = IntPtr.Zero;

    static POINTER_TOUCH_INFO Contact(int x, int y, uint flags) {
        var c = new POINTER_TOUCH_INFO();
        c.pointerInfo.pointerType = 2; // PT_TOUCH
        c.pointerInfo.pointerFlags = flags;
        c.pointerInfo.ptPixelLocation.X = x; c.pointerInfo.ptPixelLocation.Y = y;
        c.touchMask = 0x7; // contact area, orientation, pressure
        c.rcContact.Left = x - 2; c.rcContact.Right = x + 2; c.rcContact.Top = y - 2; c.rcContact.Bottom = y + 2;
        c.orientation = 90; c.pressure = 32000;
        return c;
    }
    /// A finger's tap at (x, y), screen pixels. "" or why it could not be sent.
    public static string TouchTap(int x, int y) {
        if (!touchReady) {
            if (!InitializeTouchInjection(1, 3)) return "InitializeTouchInjection failed, error " + Marshal.GetLastWin32Error();
            touchReady = true;
        }
        if (!InjectTouchInput(1, new[] { Contact(x, y, DOWN | INRANGE | INCONTACT) })) return "the touch was not sent, error " + Marshal.GetLastWin32Error();
        System.Threading.Thread.Sleep(60);
        if (!InjectTouchInput(1, new[] { Contact(x, y, UP) })) return "the touch was not lifted, error " + Marshal.GetLastWin32Error();
        return "";
    }
    static POINTER_TYPE_INFO Pen(int x, int y, uint flags, uint pressure) {
        var p = new POINTER_TYPE_INFO();
        p.type = 3; // PT_PEN
        p.penInfo.pointerInfo.pointerType = 3;
        p.penInfo.pointerInfo.pointerFlags = flags;
        p.penInfo.pointerInfo.ptPixelLocation.X = x; p.penInfo.pointerInfo.ptPixelLocation.Y = y;
        p.penInfo.penMask = 0x1; // pressure
        p.penInfo.pressure = pressure;
        return p;
    }
    /// A pen's tap at (x, y): into range, down, up, out of range.
    public static string PenTap(int x, int y) {
        if (pen == IntPtr.Zero) {
            pen = CreateSyntheticPointerDevice(3, 1, 1);
            if (pen == IntPtr.Zero) return "CreateSyntheticPointerDevice failed, error " + Marshal.GetLastWin32Error();
        }
        var steps = new[] {
            Pen(x, y, UPDATE | INRANGE, 0),
            Pen(x, y, DOWN | INRANGE | INCONTACT | FIRSTBUTTON, 512),
            Pen(x, y, UP | INRANGE, 0),
            Pen(x, y, UPDATE, 0),
        };
        foreach (var step in steps) {
            if (!InjectSyntheticPointerInput(pen, new[] { step }, 1)) return "the pen was not sent, error " + Marshal.GetLastWin32Error();
            System.Threading.Thread.Sleep(40);
        }
        return "";
    }

    [DllImport("kernel32.dll", SetLastError = true)] static extern IntPtr OpenProcess(uint access, bool inherit, int pid);
    [DllImport("kernel32.dll")] static extern IntPtr GetCurrentProcess();
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
    [DllImport("advapi32.dll", SetLastError = true)] static extern bool OpenProcessToken(IntPtr process, uint access, out IntPtr token);
    [DllImport("advapi32.dll", SetLastError = true)] static extern bool GetTokenInformation(IntPtr token, int cls, IntPtr info, int length, out int needed);
    [DllImport("advapi32.dll")] static extern IntPtr GetSidSubAuthority(IntPtr sid, uint index);
    [DllImport("advapi32.dll")] static extern IntPtr GetSidSubAuthorityCount(IntPtr sid);
    [DllImport("advapi32.dll")] static extern int GetLengthSid(IntPtr sid);
    [DllImport("advapi32.dll", SetLastError = true, CharSet = CharSet.Unicode)] static extern bool ConvertStringSidToSidW(string text, out IntPtr sid);
    [StructLayout(LayoutKind.Sequential)] struct SID_AND_ATTRIBUTES { public IntPtr Sid; public uint Attributes; }
    [StructLayout(LayoutKind.Sequential)] struct TOKEN_MANDATORY_LABEL { public SID_AND_ATTRIBUTES Label; }
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct STARTUPINFO {
        public int cb; public string lpReserved; public string lpDesktop; public string lpTitle;
        public int dwX, dwY, dwXSize, dwYSize, dwXCountChars, dwYCountChars, dwFillAttribute, dwFlags;
        public short wShowWindow, cbReserved2; public IntPtr lpReserved2, hStdInput, hStdOutput, hStdError;
    }
    [StructLayout(LayoutKind.Sequential)] struct PROCESS_INFORMATION { public IntPtr hProcess, hThread; public int dwProcessId, dwThreadId; }
    [DllImport("advapi32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    static extern bool CreateProcessAsUserW(IntPtr token, string app, StringBuilder command, IntPtr processAttributes, IntPtr threadAttributes, bool inherit, uint flags, IntPtr environment, string directory, ref STARTUPINFO startup, out PROCESS_INFORMATION made);

    /// A process's integrity level: 0x2000 medium, 0x3000 high; -1 unknown.
    public static int Integrity(int pid) {
        IntPtr process = OpenProcess(0x1000, false, pid); // QUERY_LIMITED_INFORMATION
        if (process == IntPtr.Zero) return -1;
        try {
            IntPtr token;
            if (!OpenProcessToken(process, 0x8, out token)) return -1; // TOKEN_QUERY
            try {
                int needed;
                GetTokenInformation(token, 25, IntPtr.Zero, 0, out needed); // TokenIntegrityLevel
                if (needed <= 0) return -1;
                IntPtr buffer = Marshal.AllocHGlobal(needed);
                try {
                    if (!GetTokenInformation(token, 25, buffer, needed, out needed)) return -1;
                    IntPtr sid = Marshal.ReadIntPtr(buffer);
                    int count = Marshal.ReadByte(GetSidSubAuthorityCount(sid));
                    return Marshal.ReadInt32(GetSidSubAuthority(sid, (uint)(count - 1)));
                } finally { Marshal.FreeHGlobal(buffer); }
            } finally { CloseHandle(token); }
        } finally { CloseHandle(process); }
    }

    /// Whether a process's token is an elevated one; -1 unknown.
    public static int Elevated(int pid) {
        IntPtr process = OpenProcess(0x1000, false, pid);
        if (process == IntPtr.Zero) return -1;
        try {
            IntPtr token;
            if (!OpenProcessToken(process, 0x8, out token)) return -1;
            try {
                IntPtr buffer = Marshal.AllocHGlobal(4);
                try {
                    int needed;
                    if (!GetTokenInformation(token, 20, buffer, 4, out needed)) return -1; // TokenElevation
                    return Marshal.ReadInt32(buffer) != 0 ? 1 : 0;
                } finally { Marshal.FreeHGlobal(buffer); }
            } finally { CloseHandle(token); }
        } finally { CloseHandle(process); }
    }

    [DllImport("advapi32.dll", SetLastError = true)] static extern bool GetTokenInformation(IntPtr token, int cls, out int info, int length, out int needed);
    [DllImport("advapi32.dll", SetLastError = true)] static extern bool CreateRestrictedToken(IntPtr token, uint flags, int disable, IntPtr sidsToDisable, int delete, IntPtr privilegesToDelete, int restrict, IntPtr sidsToRestrict, out IntPtr restricted);
    [DllImport("advapi32.dll", SetLastError = true)] static extern bool SetTokenInformation(IntPtr token, int cls, ref IntPtr info, int length);
    [DllImport("advapi32.dll", SetLastError = true, CharSet = CharSet.Unicode)] static extern bool ConvertStringSecurityDescriptorToSecurityDescriptorW(string text, uint revision, out IntPtr descriptor, IntPtr size);
    [DllImport("advapi32.dll", SetLastError = true)] static extern bool GetSecurityDescriptorDacl(IntPtr descriptor, out bool present, out IntPtr dacl, out bool defaulted);

    /// Starts `exe` as this user without administrator rights, with this
    /// process's environment: with the token Windows' account control
    /// gives an administrator's ordinary programs (LUA_TOKEN), the way
    /// scripts/ci/installer-pages.ps1 does it (StartWithoutAdmin). The
    /// token of `runas /trustlevel` still reads "elevated" on a runner.
    /// What the program makes belongs to the user and is open to the user,
    /// as on a PC: this process's own defaults name only the
    /// administrators, which would shut the app out of its own helper
    /// processes. Its process id; throws if Windows refuses, or still
    /// calls the token elevated.
    public static int StartWithoutAdmin(string exe) {
        IntPtr own, limited;
        if (!OpenProcessToken(GetCurrentProcess(), 0xF01FF, out own)) throw new System.ComponentModel.Win32Exception(); // TOKEN_ALL_ACCESS
        try {
            if (!CreateRestrictedToken(own, 0x4, 0, IntPtr.Zero, 0, IntPtr.Zero, 0, IntPtr.Zero, out limited)) throw new System.ComponentModel.Win32Exception(); // LUA_TOKEN
            try {
                int elevated, needed;
                if (!GetTokenInformation(limited, 20, out elevated, 4, out needed)) throw new System.ComponentModel.Win32Exception(); // TokenElevation
                if (elevated != 0) throw new InvalidOperationException("Windows still calls the limited token elevated");
                IntPtr user, descriptor, dacl;
                bool present, defaulted;
                string sid = System.Security.Principal.WindowsIdentity.GetCurrent().User.Value;
                if (!ConvertStringSidToSidW(sid, out user)) throw new System.ComponentModel.Win32Exception();
                if (!SetTokenInformation(limited, 4, ref user, IntPtr.Size)) throw new System.ComponentModel.Win32Exception(); // TokenOwner
                if (!ConvertStringSecurityDescriptorToSecurityDescriptorW("D:(A;;GA;;;SY)(A;;GA;;;" + sid + ")", 1, out descriptor, IntPtr.Zero)) throw new System.ComponentModel.Win32Exception();
                if (!GetSecurityDescriptorDacl(descriptor, out present, out dacl, out defaulted)) throw new System.ComponentModel.Win32Exception();
                if (!SetTokenInformation(limited, 6, ref dacl, IntPtr.Size)) throw new System.ComponentModel.Win32Exception(); // TokenDefaultDacl
                var startup = new STARTUPINFO();
                startup.cb = Marshal.SizeOf(startup);
                PROCESS_INFORMATION made;
                if (!CreateProcessAsUserW(limited, null, new StringBuilder("\"" + exe + "\""), IntPtr.Zero, IntPtr.Zero, false, 0, IntPtr.Zero, null, ref startup, out made)) throw new System.ComponentModel.Win32Exception();
                CloseHandle(made.hThread);
                CloseHandle(made.hProcess);
                return made.dwProcessId;
            } finally { CloseHandle(limited); }
        } finally { CloseHandle(own); }
    }
}
}
'@

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
if (-not $AskedStalls) { $AskedStalls = Join-Path $OutDir 'asked-stalls.txt' }
$summary = [Collections.Generic.List[string]]::new()
function Note([string]$Line) { Write-Host $Line; $summary.Add($Line) }

# A left click must be at the window behind within this long.
$withinMs = 250
# How far outside the surface the points are, in physical pixels.
$outside = 3
$actions = @('left', 'double', 'right', 'middle', 'drag')
$eventLog = Join-Path $OutDir 'events.txt'

function Send-Bench([string]$Name) {
    $script:cue = $null
    Wait-Until -TimeoutMs 5000 -What "the bench cue $Name" -Condition {
        try { $script:cue = [Threading.EventWaitHandle]::OpenExisting("Local\$Name"); $true } catch { $false }
    } | Out-Null
    try { [void]$script:cue.Set() } finally { $script:cue.Dispose() }
}

function Get-Island { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock Island') }
function Test-IslandShown {
    $hwnd = Get-Island
    return $hwnd -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($hwnd)
}

# The Island after a cue that has Kaleo switch Do Not Disturb on.
#
# The Island shows once Windows has made the switch. Windows' answer to a
# switch has taken 121 s on a runner, each time and not only the first,
# with the dock waiting for it all that time ("tray: Do Not Disturb
# changed on=false ... pending=true"), and the Island came after it. At
# 100 to 150% it still came inside the 30 s; at 175% it did not, and the
# gap was never judged (KD-375, run 51821602055).
#
# So on a CI runner the wait for Windows' word may take up to 2 min 15 s
# from the cue, the allowance the Do Not Disturb checks have (quiet.ps1,
# owner, 2026-12-24). The Island itself gets nothing more: from the moment
# the dock has Windows' word it has the 30 s it always had. A timeout says
# which of the two it was, and is a failure either way.
#
# Windows' word is the line with on=true and pending=false. While a
# switch waits, `on` is the state before it or what was asked for
# (pending=true): a wish, not Windows' word, and taking it for the word
# would blame the Island for Windows' time.
$islandQuietWord = 'tray: Do Not Disturb changed on=true [^\r\n]*pending=false'
$islandQuietMs = 30000
$islandQuietRunnerMs = if ($env:GITHUB_ACTIONS -eq 'true') { 135000 } else { $islandQuietMs }
function Wait-IslandQuiet([string]$Label, [long]$From) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $wordAt = -1
    while (-not (Test-IslandShown)) {
        $ms = [int]$clock.ElapsedMilliseconds
        if ($wordAt -lt 0 -and (Read-LogSince $From) -match $islandQuietWord) { $wordAt = $ms }
        $late = if ($wordAt -ge 0) { $ms -gt $wordAt + $islandQuietMs } else { $ms -gt $islandQuietRunnerMs }
        if ($late) {
            $last = @((Read-LogSince $From) -split "`n" | Where-Object { $_ -match 'tray: Do Not Disturb changed' } | Select-Object -Last 1)
            $said = if ($last) { ("$($last[0])" -replace '^\S+\s+', '').Trim() } else { 'no line "tray: Do Not Disturb changed" since the cue' }
            $which = if ($wordAt -ge 0) { "the dock had Windows' word $wordAt ms after the cue, and the Island did not come within $islandQuietMs ms of it" }
            else { "the dock was still waiting for Windows' word, $ms ms after the cue (at most $islandQuietRunnerMs ms)" }
            throw "Timed out after $ms ms waiting for: the Island showing Do Not Disturb; $which. The dock's last word: $said"
        }
        Start-Sleep -Milliseconds 100
    }
    $ms = [int]$clock.ElapsedMilliseconds
    $word = if ($wordAt -ge 0) { "Windows' word after $wordAt ms" }
    elseif ((Read-LogSince $From) -match $islandQuietWord) { "Windows' word in the dock's log by then" }
    else { "no word of Windows in the dock's log by then" }
    if ($ms -gt $islandQuietMs) { Note "$Label`: runner-only allowance used: the Island showed Do Not Disturb $ms ms after the cue ($word; limit $islandQuietMs ms, on a CI runner up to $islandQuietRunnerMs ms for Windows' word)" }
    else { Write-Host "$Label`: the Island showed Do Not Disturb $ms ms after the cue ($word)" }
}

# The log since `$Offset` matching `$Pattern`, looked for every few ms.
function Wait-Log([long]$Offset, [string]$Pattern, [int]$TimeoutMs) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ($clock.ElapsedMilliseconds -lt $TimeoutMs) {
        if ((Read-LogSince $Offset) -match $Pattern) { return $true }
        Start-Sleep -Milliseconds 5
    }
    return $false
}

# What the backdrop has logged, oldest first. It is written by another
# process: a read that meets a write is tried again.
function Get-Events {
    for ($try = 0; $try -lt 50; $try++) {
        if (-not (Test-Path $eventLog)) { return @() }
        try { return @(Get-Content $eventLog -ErrorAction Stop) } catch { Start-Sleep -Milliseconds 5 }
    }
    throw 'the backdrop log could not be read'
}

# What the backdrop has logged since it had `$Before` lines: the mouse's
# lines, and apart from them the text box's (it lost or got the keyboard).
function Get-EventsSince([int]$Before) {
    $all = Get-Events
    $new = if ($all.Count -gt $Before) { @($all[$Before..($all.Count - 1)]) } else { @() }
    return [pscustomobject]@{
        Keyboard = @($new | Where-Object { $_ -match '^(focus|blur|inactive) ' })
        Mouse    = @($new | Where-Object { $_ -notmatch '^(focus|blur|inactive) ' })
    }
}

# The surface on screen, from the core's last `island: surface` line since
# `$Offset`: its spans across (one per capsule), its top and its bottom.
function Get-Surface([long]$Offset) {
    $lines = @((Read-LogSince $Offset) -split "`n" | Where-Object { $_ -match 'island: surface spans=' })
    if (-not $lines.Count) { return $null }
    $line = $lines[-1]
    if ($line -notmatch 'top=(-?\d+) bottom=(-?\d+)') { return $null }
    $top = [int]$Matches[1]; $bottom = [int]$Matches[2]
    $spans = @([regex]::Matches($line, '\((-?\d+), (-?\d+)\)') | ForEach-Object {
            [pscustomobject]@{ Left = [int]$_.Groups[1].Value; Right = [int]$_.Groups[2].Value }
        })
    if (-not $spans.Count -or $bottom -le $top) { return $null }
    return [pscustomobject]@{ Spans = $spans; Top = $top; Bottom = $bottom }
}

# The points 3 px outside a one-capsule surface whose ends are half
# circles (every hover level and the compact level are): where to hover,
# and each point with the way a drag from it leads (away from the surface).
function Get-Points($Surface) {
    if ($null -eq $Surface) { throw 'the Island has no surface (nothing is live, or its page has not said where it is)' }
    $left = $Surface.Spans[0].Left; $right = $Surface.Spans[-1].Right
    $top = $Surface.Top; $bottom = $Surface.Bottom
    $cx = ($left + $right) / 2.0; $cy = ($top + $bottom) / 2.0
    # The curve's radius: half the height, or less on a taller surface
    # (Music's is 28 DIP); half the height is never too small to be outside.
    $radius = ($bottom - $top) / 2.0
    $reach = ($radius + $outside) / [math]::Sqrt(2)
    $point = {
        param([string]$Name, [double]$X, [double]$Y, [double]$Dx, [double]$Dy)
        [pscustomobject]@{ Name = $Name; X = [int][math]::Round($X); Y = [int][math]::Round($Y); Dx = $Dx; Dy = $Dy }
    }
    return [pscustomobject]@{
        HoverX = [int][math]::Round($cx)
        HoverY = [int][math]::Round($cy)
        AwayX = [int][math]::Round($cx)
        AwayY = $bottom + [int][math]::Round(260 * (Get-DisplayScale))
        Points = @(
            (& $point 'left end' ($left - $outside) $cy -1 0)
            (& $point 'right end' ($right + $outside) $cy 1 0)
            # Along the top edge, not up: the surface is 16 DIP under the
            # screen's top, and a drag must not leave the screen.
            (& $point 'above' $cx ($top - $outside) 1 0)
            (& $point 'below' $cx ($bottom + $outside) 0 1)
            (& $point 'top left curve' ($left + $radius - $reach) ($cy - $reach) -1 0)
            (& $point 'top right curve' ($right - $radius + $reach) ($cy - $reach) 1 0)
            (& $point 'bottom left curve' ($left + $radius - $reach) ($cy + $reach) -0.7 0.7)
            (& $point 'bottom right curve' ($right - $radius + $reach) ($cy + $reach) 0.7 0.7)
        )
    }
}

# The middle of the gap between two capsules, and the middle of the left
# capsule to come in by.
function Get-GapPoints($Surface) {
    if ($Surface.Spans.Count -ne 2) { return $null }
    $cy = ($Surface.Top + $Surface.Bottom) / 2.0
    $gapX = ($Surface.Spans[0].Right + $Surface.Spans[1].Left) / 2.0
    return [pscustomobject]@{
        HoverX = [int][math]::Round(($Surface.Spans[0].Left + $Surface.Spans[0].Right) / 2.0)
        HoverY = [int][math]::Round($cy)
        AwayX = [int][math]::Round($gapX)
        AwayY = $Surface.Bottom + [int][math]::Round(260 * (Get-DisplayScale))
        GapPx = $Surface.Spans[1].Left - $Surface.Spans[0].Right
        Bottom = $Surface.Bottom
        Points = @([pscustomobject]@{ Name = 'gap'; X = [int][math]::Round($gapX); Y = [int][math]::Round($cy); Dx = 0.0; Dy = 1.0 })
    }
}

$buttons = @{
    L = @{ Down = 0x0002; Up = 0x0004 }
    R = @{ Down = 0x0008; Up = 0x0010 }
    M = @{ Down = 0x0020; Up = 0x0040 }
}
function Send-Button([string]$Button, [string]$Way) {
    [KaleoCi.Native]::mouse_event($buttons[$Button][$Way], 0, 0, 0, [UIntPtr]::Zero)
}

# Does `$Action` where the pointer is. Returns when the first press was
# sent, for the timing of `left`.
function Invoke-Action([string]$Action, $Point) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    switch ($Action) {
        'left' { Send-Button L Down; Send-Button L Up }
        'double' {
            Send-Button L Down; Send-Button L Up
            Start-Sleep -Milliseconds 60
            Send-Button L Down; Send-Button L Up
        }
        'right' { Send-Button R Down; Send-Button R Up }
        'middle' { Send-Button M Down; Send-Button M Up }
        'drag' {
            Send-Button L Down
            $step = 8 * (Get-DisplayScale)
            foreach ($n in 1..5) {
                Start-Sleep -Milliseconds 40
                Send-PointerTo ([math]::Max(0, [int][math]::Round($Point.X + $Point.Dx * $step * $n))) ([math]::Max(0, [int][math]::Round($Point.Y + $Point.Dy * $step * $n)))
            }
            Start-Sleep -Milliseconds 40
            Send-Button L Up
        }
    }
    return $clock
}

# What the backdrop must have logged for `$Action`, without the places.
# `drag` allows any number of moves, three or more.
function Get-Problems([string]$Action, [string[]]$Lines, $Point) {
    $problems = @()
    # A move with the button held at the very place of the press, 0 px
    # from it, is Windows' own: it sends one to the window that has the
    # mouse when another window comes or goes under a still pointer (run
    # 158953747689 at 150%, and 158512545640 at 175%). No program starts a
    # drag on it. It is left out of a click, and only it: a move to any
    # other place, a press or a release too many, still fails.
    if ($Action -ne 'drag') {
        $press = ''
        $kept = foreach ($line in $Lines) {
            if ($line -match '^down \S+ \d+ (-?\d+,-?\d+)$') { $press = $Matches[1] }
            if ($press -and $line -match '^drag \S+ (-?\d+,-?\d+)$' -and $Matches[1] -eq $press) {
                Write-Host "    left out: a move of 0 px at the press ($line)"
                continue
            }
            $line
        }
        $Lines = @($kept)
    }
    $what = @($Lines | ForEach-Object { ($_ -replace ' -?\d+,-?\d+$', '') })
    $wanted = switch ($Action) {
        'left' { , @('down L 1', 'up L') }
        'double' { , @('down L 1', 'up L', 'down L 2', 'double L', 'up L') }
        'right' { , @('down R 1', 'up R') }
        'middle' { , @('down M 1', 'up M') }
        'drag' { , @('down L 1', 'up L') }
    }
    $got = $what
    if ($Action -eq 'drag') {
        $moves = @($what | Where-Object { $_ -eq 'drag L' }).Count
        if ($moves -lt 3) { $problems += "only $moves moves with the button held" }
        if ($what.Count -ge 2) {
            $inside = @($what[1..($what.Count - 2)] | Where-Object { $_ -ne 'drag L' })
            if ($what.Count -gt 2 -and $inside.Count) { $problems += "between the press and the release: $($inside -join ', ')" }
        }
        $got = @($what | Where-Object { $_ -ne 'drag L' })
    }
    if (($got -join ' | ') -ne ($wanted -join ' | ')) {
        $problems += "the window behind got [$($what -join ', ')], not [$($wanted -join ', ')]"
    }
    if ($Lines.Count -and $Lines[0] -notmatch " $($Point.X),$($Point.Y)$") {
        $problems += "the first press landed at $(($Lines[0] -split ' ')[-1]), not $($Point.X),$($Point.Y)"
    }
    return $problems
}

$checks = [Collections.Generic.List[object]]::new()
$failures = [Collections.Generic.List[string]]::new()

function Add-Check([string]$Case, [string]$Point, [string]$Action, [string[]]$Problems, [string[]]$Lines, [int]$Ms) {
    $Problems = @($Problems | Where-Object { $_ })
    $result = if ($Problems.Count) { $Problems -join '; ' } else { 'ok' }
    $checks.Add([pscustomobject]@{
            Scale = $script:percent; Case = $Case; Point = $Point; Action = $Action
            Got = (@($Lines | ForEach-Object { ($_ -replace ' -?\d+,-?\d+$', '') }) -join ', ')
            Ms = $Ms; Result = $result
        })
    if ($Problems.Count) {
        $failures.Add("$($script:percent)% ${Case}, $Point, ${Action}: $result")
        Write-Host "  FAIL $($script:percent)% ${Case}, $Point, ${Action}: $result"
        if ($script:steps) { $script:steps | ForEach-Object { Write-Host "      $_" }; Write-Host "      the app's log, in the same clock:" }
        if ($script:checkOffset) { Get-IslandLog $script:checkOffset | ForEach-Object { Write-Host "      $_" } }
    }
}

# One check: hover (unless `$Hover` is off), move to the point, do the
# thing, judge what the window behind got. `$RestMs`: how long the pointer
# rests on the surface first, long enough for the hover level to open; 0:
# it only passes over, and the hover level must not open.
function Test-Point([string]$Case, $Set, $Point, [string]$Action, [bool]$Hover = $true, [int]$RestMs = 500) {
    $script:steps = $null
    if ($Hover -and $RestMs -eq 0) { Test-Pass $Case $Set $Point $Action; return }
    Move-Pointer $Set.AwayX $Set.AwayY
    Start-Sleep -Milliseconds 350
    $offset = Get-LogLength
    $script:checkOffset = $offset
    $took = $true
    if ($Hover) {
        # Onto the surface as a mouse comes: a few real moves, then at rest.
        Send-PointerTo ($Set.HoverX - 8) $Set.HoverY
        Start-Sleep -Milliseconds 50
        Send-PointerTo ($Set.HoverX - 3) $Set.HoverY
        Start-Sleep -Milliseconds 50
        Send-PointerTo $Set.HoverX $Set.HoverY
        $took = Wait-Log $offset 'island: the pointer is on the surface' 3000
        if ($RestMs -gt 0) { Start-Sleep -Milliseconds $RestMs }
    }
    $before = (Get-Events).Count
    Send-PointerTo $Point.X $Point.Y
    Start-Sleep -Milliseconds 30
    $clock = Invoke-Action $Action $Point
    # The first line, timed; then everything, once it has stopped coming.
    $ms = -1
    while ($clock.ElapsedMilliseconds -lt 1000) {
        if ((Get-Events).Count -gt $before) { $ms = [int]$clock.ElapsedMilliseconds; break }
        Start-Sleep -Milliseconds 5
    }
    Start-Sleep -Milliseconds 400
    $new = Get-EventsSince $before
    $keyboard = $new.Keyboard
    $lines = $new.Mouse
    $log = Read-LogSince $offset

    $problems = @()
    if ($Hover -and -not $took) { $problems += 'the sensor never had the pointer on the surface (the hover did not start)' }
    $problems += @(Get-Problems $Action $lines $Point)
    if ($Action -eq 'left' -and $ms -gt $withinMs) { $problems += "the press reached the window behind after $ms ms (limit $withinMs)" }
    if ($Hover -and $took -and $log -notmatch 'island: the pointer left the surface') { $problems += 'the log has no "the pointer left the surface"' }
    if ($log -match 'island: hook') { $problems += 'the log speaks of a mouse hook: there must be none' }
    if ($keyboard.Count) { $problems += "the text box behind lost the keyboard ($(@($keyboard | ForEach-Object { ($_ -split ' ')[0] }) -join ', '))" }
    Add-Check $Case $Point.Name $Action $problems $lines $ms
}

# How long the pointer may be on the surface before the app opens it
# (src/island/island-motion.json, "openAfter").
$openAfterMs = 150

# The two capsules at rest with the pointer away, read anew: the event's
# minutes change their width as they pass. Nothing if they did not come.
function Wait-Capsules($Set) {
    Move-Pointer $Set.AwayX $Set.AwayY
    $atRest = {
        $now = Get-Surface $script:logStart
        $null -ne $now -and $now.Spans.Count -eq 2 -and [math]::Abs($now.Bottom - $Set.Bottom) -le 1
    }
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ($clock.ElapsedMilliseconds -lt 3000 -and -not (& $atRest)) { Start-Sleep -Milliseconds 50 }
    # A panel a click has opened stays until Esc.
    if (-not (& $atRest)) { [KaleoCi.Inject]::Key(0x1B); Start-Sleep -Milliseconds 1500 }
    # Longer than the 250 ms after which a hover closes, so nothing is left
    # of the case before.
    Start-Sleep -Milliseconds 400
    if (& $atRest) { return Get-GapPoints (Get-Surface $script:logStart) }
}

# One check of a pointer that only passes over a capsule on its way to the
# point. Every step's time is kept, for a check that failed.
function Test-Pass([string]$Case, $Set, $Point, [string]$Action) {
    foreach ($try in 1..3) {
        $now = Wait-Capsules $Set
        if ($null -eq $now) {
            Add-Check $Case $Point.Name $Action @('the check itself: the two capsules were not at rest before it') @() -1
            return
        }
        $Set = $now; $Point = $now.Points[0]
        $offset = $script:checkOffset = Get-LogLength
        $before = (Get-Events).Count
        $steps = [Collections.Generic.List[string]]::new()
        $step = { param([string]$What) $steps.Add("$([DateTime]::UtcNow.ToString('HH:mm:ss.fff')) $What") }
        $on = [Diagnostics.Stopwatch]::StartNew()
        & $step 'the pointer goes onto the left capsule'
        Send-PointerTo ($Set.HoverX - 8) $Set.HoverY
        Start-Sleep -Milliseconds 15
        Send-PointerTo $Set.HoverX $Set.HoverY
        $took = Wait-Log $offset 'island: the pointer is on the surface' $openAfterMs
        Send-PointerTo $Point.X $Point.Y
        $onMs = [int]$on.ElapsedMilliseconds
        & $step "it is in the gap, after $onMs ms at most on the capsule"
        if ($onMs -lt $openAfterMs) { break }
        Write-Host "  $($script:percent)% ${Case}, $($Point.Name), ${Action}: try $try had the pointer on the capsule for $onMs ms, and the app opens after ${openAfterMs}: not a pass over it"
    }
    if ($onMs -ge $openAfterMs) {
        Add-Check $Case $Point.Name $Action @("the check itself: three times the pointer was on the capsule for $openAfterMs ms or more ($onMs ms the last time$(if (-not $took) { ', and the sensor never had it' }))") @() -1
        return
    }
    Start-Sleep -Milliseconds 30
    & $step "the mouse: $Action"
    $clock = Invoke-Action $Action $Point
    $ms = -1
    while ($clock.ElapsedMilliseconds -lt 1000) {
        if ((Get-Events).Count -gt $before) { $ms = [int]$clock.ElapsedMilliseconds; break }
        Start-Sleep -Milliseconds 5
    }
    Start-Sleep -Milliseconds 400
    $new = Get-EventsSince $before
    $log = Read-LogSince $offset
    $script:steps = $steps

    $problems = @()
    if (-not $took) { $problems += 'the sensor never had the pointer on the surface (the hover did not start)' }
    $problems += @(Get-Problems $Action $new.Mouse $Point)
    if ($Action -eq 'left' -and $ms -gt $withinMs) { $problems += "the press reached the window behind after $ms ms (limit $withinMs)" }
    if ($took -and $log -notmatch 'island: the pointer left the surface') { $problems += 'the log has no "the pointer left the surface"' }
    if ($log -match 'island: hook') { $problems += 'the log speaks of a mouse hook: there must be none' }
    if ($new.Keyboard.Count) { $problems += "the text box behind lost the keyboard ($(@($new.Keyboard | ForEach-Object { ($_ -split ' ')[0] }) -join ', '))" }
    $script:passMs = [math]::Max($script:passMs, $onMs)
    Add-Check $Case $Point.Name $Action $problems $new.Mouse $ms
}

function Test-Points([string]$Case, $Set, $Points, [bool]$Hover = $true, [int]$RestMs = 500) {
    foreach ($point in $Points) {
        foreach ($action in $actions) { Test-Point $Case $Set $point $action $Hover $RestMs }
    }
}

# The points of the surface as it is while hovered: the hover level's, if
# the page opens it, read after a hover of its own.
function Get-HoveredPoints([long]$LogStart) {
    $compact = Get-Points (Get-Surface $LogStart)
    Move-Pointer $compact.AwayX $compact.AwayY
    Start-Sleep -Milliseconds 350
    # In as a hand comes, over more than the 4 DIP the app asks of a pointer
    # that lay where the Island came (KD-419): after the recycle it lay at
    # this very point, and a shorter way than that opened nothing at 125,
    # 150 and 175% (job 160662463750).
    foreach ($back in 16, 8) {
        Send-PointerTo ($compact.HoverX - [int][math]::Round($back * (Get-DisplayScale))) $compact.HoverY
        Start-Sleep -Milliseconds 50
    }
    Send-PointerTo $compact.HoverX $compact.HoverY
    # Read once the hover level is there, however long the page takes: read
    # too early these are the pill's points, and the one beside the pill's
    # right end lies on the card's "Turn off". A page with no hover level
    # keeps the pill's.
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $openAfter = $null
    while ($clock.ElapsedMilliseconds -lt 5000) {
        $now = Get-Surface $LogStart
        if ($null -ne $now -and $now.Bottom -gt ($compact.Points[3].Y - $outside) + 8) { $openAfter = $clock.ElapsedMilliseconds; break }
        Start-Sleep -Milliseconds 20
    }
    Note "$($script:percent)%: the hover level is open $(if ($null -eq $openAfter) { 'never (5 s waited)' } else { "$openAfter ms after the pointer came to rest" })"
    if ($clock.ElapsedMilliseconds -lt 1200) { Start-Sleep -Milliseconds (1200 - $clock.ElapsedMilliseconds) }
    $set = Get-Points (Get-Surface $LogStart)
    Move-Pointer $set.AwayX $set.AwayY
    Start-Sleep -Milliseconds 800
    return $set
}

# What the app's log says of the Island since `$Offset`, for a check that
# failed: the last lines, with their times and without their dates.
function Get-IslandLog([long]$Offset) {
    $lines = @((Read-LogSince $Offset) -split "`n" | Where-Object { $_ -match 'island:|toast:|bench' } | ForEach-Object { ($_ -replace '^\S*T(\d\d:\d\d:\d\d\.\d{3})\S*\s+', '$1 ').Trim() })
    if ($lines.Count -gt 30) { $lines = @('...') + @($lines[-30..-1]) }
    return $lines
}

# The Island as each case expects to find it: Do Not Disturb live, the
# compact pill, the pointer away, and the text box behind with the
# keyboard. A click that lands on the Island's surface opens its panel,
# which takes the keyboard on purpose; Esc closes it and gives the
# keyboard back.
function Reset-Island($Compact) {
    Move-Pointer $Compact.AwayX $Compact.AwayY
    if (-not (Test-IslandShown)) {
        $cueFrom = Get-LogLength
        Send-Bench 'KaleoBench.QuietAuto.On'
        Wait-IslandQuiet 'Do Not Disturb again' $cueFrom
        Start-Sleep -Seconds 2
    }
    $compactAgain = {
        $now = Get-Surface $script:logStart
        $null -ne $now -and $now.Spans.Count -eq 1 -and
        [math]::Abs($now.Spans[0].Left - ($Compact.Points[0].X + $outside)) -le 1 -and
        [math]::Abs($now.Bottom - ($Compact.Points[3].Y - $outside)) -le 1
    }
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ($clock.ElapsedMilliseconds -lt 2500 -and -not (& $compactAgain)) { Start-Sleep -Milliseconds 50 }
    if (-not (& $compactAgain)) {
        [KaleoCi.Inject]::Key(0x1B) # Esc
        try { Wait-Until -TimeoutMs 5000 -What 'the compact Island again' -Condition $compactAgain | Out-Null } catch { Write-Host '  the Island did not go back to its compact pill' }
    }
    # The text box behind has the keyboard again.
    $focus = @(Get-Events | Where-Object { $_ -match '^(focus|blur|inactive) ' })
    if ($focus.Count -and $focus[-1] -notmatch '^focus ') {
        Send-Click ([int]([KaleoCi.Native]::GetSystemMetrics(0) * 0.75)) ([int]([KaleoCi.Native]::GetSystemMetrics(1) * 0.6))
        Start-Sleep -Milliseconds 400
    }
    Start-Sleep -Milliseconds 300
}

# Waits for the backdrop's next line (up to a second), then for the rest.
function Wait-Events([int]$Before) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ($clock.ElapsedMilliseconds -lt 1000 -and (Get-Events).Count -le $Before) { Start-Sleep -Milliseconds 5 }
    Start-Sleep -Milliseconds 400
    return Get-EventsSince $Before
}

# The pointer onto the surface as a mouse comes: a few real moves.
function Enter-Surface($Set) {
    Send-PointerTo ($Set.HoverX - 8) $Set.HoverY
    Start-Sleep -Milliseconds 50
    Send-PointerTo ($Set.HoverX - 3) $Set.HoverY
    Start-Sleep -Milliseconds 50
    Send-PointerTo $Set.HoverX $Set.HoverY
}

# A point just inside the hovered surface's left end and outside the
# compact one: on the larger shape only.
function Get-InsidePoint($Compact, $Hovered) {
    $x = $Hovered.Points[0].X + $outside + 4
    if ($x -ge $Compact.Points[0].X) { return $null }
    return [pscustomobject]@{ Name = 'inside the larger shape'; X = $x; Y = $Hovered.Points[0].Y; Dx = -1.0; Dy = 0.0 }
}

# Mid-way: while the surface is on its way between the compact and the
# hover level, a click just inside the larger shape lands behind. Growing,
# that part is not drawn yet; shrinking, it is on its way out. `$Way` is
# 'opening' or 'closing'. A press that falls after the surface came to
# rest, or (opening) on a part the surface had already reached, is not a
# mid-way press: it is tried again, three times in all.
function Test-MidWay([string]$Way, $Compact, $Hovered) {
    $point = Get-InsidePoint $Compact $Hovered
    if ($null -eq $point) {
        Add-Check "mid-way, $Way" 'inside the larger shape' 'left' @('the hover level is no wider than the compact one, so there is no such point') @() -1
        return
    }
    $problems = @('never tried'); $lines = @(); $ms = -1
    foreach ($try in 1..3) {
        Reset-Island $Compact
        $offset = Get-LogLength
        $script:checkOffset = $offset
        Enter-Surface $Compact
        if ($Way -eq 'closing') {
            # The hover level open and at rest, then the pointer away: it
            # starts to close a moment later.
            Start-Sleep -Milliseconds 1500
            $offset = Get-LogLength
            Move-Pointer $Compact.AwayX $Compact.AwayY
        }
        $moving = Wait-Log $offset 'island: surface on its way' 3000
        $before = (Get-Events).Count
        Send-PointerTo $point.X $point.Y
        Start-Sleep -Milliseconds 15
        if ($Way -eq 'opening' -and (Test-OnSurface $offset)) {
            # The surface is drawn here already, so the press would be the
            # Island's own (and open its panel): not sent.
            $problems = @('the surface had already grown to the point: no part of it was still to come')
            Write-Host "  mid-way, ${Way}: try $try was $($problems -join '; ')"
            continue
        }
        $clock = Invoke-Action 'left' $point
        $got = $null
        while ($clock.ElapsedMilliseconds -lt 600) {
            if ((Get-Events).Count -gt $before) { $ms = [int]$clock.ElapsedMilliseconds; break }
            Start-Sleep -Milliseconds 5
        }
        # What the app had said by the time the press was dealt with.
        $said = Read-LogSince $offset
        $new = Wait-Events $before
        $lines = $new.Mouse
        $problems = @()
        if (-not $moving) { $problems += "the hover level never started $Way" }
        $rested = $said -match "island: surface on its way[\s\S]*island: surface at rest"
        $reached = $said -match 'island: the pointer left the surface[\s\S]*island: the pointer is on the surface'
        $behind = @(Get-Problems 'left' $lines $point)
        if ($moving -and $rested) {
            $problems += 'the surface had come to rest before the press: not a press mid-way'
        } elseif ($moving -and $Way -eq 'opening' -and $behind.Count -and $reached) {
            $problems += 'the surface had already grown to the point: not a press on a part still to come'
        } else {
            $problems += $behind
        }
        if ($new.Keyboard.Count) { $problems += 'the text box behind lost the keyboard' }
        if ((Read-LogSince $offset) -match 'island: hook') { $problems += 'the log speaks of a mouse hook: there must be none' }
        if (-not $problems.Count) { break }
        Write-Host "  mid-way, ${Way}: try $try was $($problems -join '; ')"
    }
    Add-Check "mid-way, $Way" $point.Name 'left' $problems $lines $ms
    Reset-Island $Compact
}

# Whether the sensor has the pointer now, by its last word since `$Offset`.
function Test-OnSurface([long]$Offset) {
    $lines = @((Read-LogSince $Offset) -split "`n" | Where-Object { $_ -match 'island: the pointer (is on|left) the surface' })
    return $lines.Count -gt 0 -and $lines[-1] -match 'is on the surface'
}

# The pointer moves down into the hover level while it opens, onto a part
# still to come: the level stays open, with no close and reopen.
function Test-MoveIn($Compact, $Hovered) {
    Reset-Island $Compact
    $offset = Get-LogLength
    $script:checkOffset = $offset
    Enter-Surface $Compact
    $moving = Wait-Log $offset 'island: surface on its way' 3000
    # Under the compact pill, just inside the hover level's lower edge.
    $bottom = $Hovered.Points[3].Y - $outside
    Send-PointerTo $Hovered.HoverX ($bottom - 5)
    Start-Sleep -Milliseconds 2500
    $log = Read-LogSince $offset
    $starts = ([regex]::Matches($log, 'island: surface on its way')).Count
    $surface = Get-Surface $offset
    $problems = @()
    if (-not $moving) {
        $problems += 'the hover level never started to open'
    } elseif ($starts -ne 1) {
        $problems += "the surface set off $starts times, not once: it closed and opened again"
    } elseif ($log -notmatch 'island: surface on its way[\s\S]*island: surface at rest') {
        $problems += 'the surface never came to rest'
    } elseif ($null -eq $surface -or [math]::Abs($surface.Bottom - $bottom) -gt 1) {
        $problems += 'the hover level is not open with the pointer resting in it'
    } elseif (-not (Test-OnSurface $offset)) {
        $problems += 'the sensor does not have the pointer that rests on the open hover level'
    }
    if ($log -match 'island: hook') { $problems += 'the log speaks of a mouse hook: there must be none' }
    Add-Check 'into the opening level' 'inside, under the pill' 'move' $problems @() -1
    Reset-Island $Compact
}

# A finger's or a pen's tap, which Windows turns into the mouse's messages
# for a window that asks for nothing else. `$With` is 'finger' or 'pen'.
function Send-Tap([string]$With, [int]$X, [int]$Y) {
    if ($With -eq 'pen') { return [KaleoCi.Inject]::PenTap($X, $Y) }
    return [KaleoCi.Inject]::TouchTap($X, $Y)
}

# A tap on the Island opens its hover level (it has no hover of its own),
# and the next tap, beside the Island, reaches the window behind. With
# `$MouseRests`, only the tap beside, while a mouse rests on the Island.
function Test-Taps([string]$With, $Compact, $Hovered, [bool]$MouseRests = $false) {
    $beside = $Hovered.Points[0]
    Reset-Island $Compact
    $offset = Get-LogLength
    $script:checkOffset = $offset
    if ($MouseRests) {
        Enter-Surface $Compact
        Start-Sleep -Milliseconds 1500
    } else {
        $sent = Send-Tap $With $Compact.HoverX $Compact.HoverY
        $problems = @()
        if ($sent) { $problems += $sent }
        else {
            # The hover level is taller than the compact pill.
            $opened = $false
            $clock = [Diagnostics.Stopwatch]::StartNew()
            while ($clock.ElapsedMilliseconds -lt 3000 -and -not $opened) {
                $now = Get-Surface $offset
                $opened = $null -ne $now -and ($now.Bottom - $now.Top) -gt (($Compact.Points[3].Y - $Compact.Points[2].Y) - 2 * $outside + 4)
                Start-Sleep -Milliseconds 20
            }
            if (-not $opened) { $problems += "the $With's tap on the Island did not open its hover level" }
        }
        Add-Check "a $With" 'on the Island' 'tap' $problems @() -1
        Start-Sleep -Milliseconds 600
    }
    $before = (Get-Events).Count
    $sent = Send-Tap $With $beside.X $beside.Y
    $new = Wait-Events $before
    # A tap may come with a move or two while it is down.
    $lines = @($new.Mouse | Where-Object { $_ -notmatch '^drag ' })
    $problems = @()
    if ($sent) { $problems += $sent } else { $problems += @(Get-Problems 'left' $lines $beside) }
    if ($new.Keyboard.Count) { $problems += 'the text box behind lost the keyboard' }
    if ((Read-LogSince $offset) -match 'island: hook') { $problems += 'the log speaks of a mouse hook: there must be none' }
    $case = if ($MouseRests) { "a $With, a mouse resting on the Island" } else { "a $With" }
    Add-Check $case "$($beside.Name), beside" 'tap' $problems $lines -1
    Move-Pointer $Compact.AwayX $Compact.AwayY
    # A tap's hover level closes four seconds after the last one.
    Start-Sleep -Milliseconds 5000
}

# The app's own thread asleep for five seconds (the bench's cue): each
# thing the mouse does beside the Island, inside a freeze of its own.
function Test-Frozen($Set, $Point) {
    Reset-Island $Set
    foreach ($action in $actions) {
        $cue = Get-LogLength
        $from = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds() - 1
        Send-Bench 'KaleoBenchIslandFreeze'
        $asleep = Wait-Log $cue "island: bench, the app's own thread sleeps" 3000
        Test-Point 'app frozen' $Set $Point $action $true 300
        if (-not $asleep) {
            $failures.Add("$($script:percent)% app frozen, ${action}: the app's own thread never slept")
        } elseif ((Read-LogSince $cue) -match "the app's own thread is back") {
            $failures.Add("$($script:percent)% app frozen, ${action}: the check ran past the freeze")
        }
        [void](Wait-Log $cue "the app's own thread is back" 8000)
        Start-Sleep -Milliseconds 800
        # The stall this case asked for, by the clock (unix seconds, from
        # and to), for the job's UI stalls step: scripts/ci/ui-stalls.ps1
        # -Asked. Any other stall still fails the job.
        "$from $([DateTimeOffset]::UtcNow.ToUnixTimeSeconds() + 1) the app's own thread put to sleep by the frozen-app case ($($script:percent)%, $action)" | Add-Content $AskedStalls
    }
}

# What Windows itself reported of windows on the desktop, which the
# backdrop keeps beside its mouse log (backdrop.ps1): one line an event,
# with Windows' own time for it in ms ("tick"), the kind, the window's
# class and its process. The mouse's lines are in it too, on the same
# clock. Read-only here: nothing is judged by it.
function Get-WindowLog {
    $file = "$eventLog.windows"
    for ($try = 0; $try -lt 50; $try++) {
        if (-not (Test-Path $file)) { return @() }
        try { return @(Get-Content $file -ErrorAction Stop) } catch { Start-Sleep -Milliseconds 5 }
    }
    return @()
}

# Prints what Windows reported from 200 ms before this try's press to
# 200 ms after its release. `$Before` is how many lines the window log had
# before the try. Times are in ms from the press, by Windows' clock for
# both; ">" marks what falls from the press to the release.
function Show-WindowEvents([int]$Before, [string]$Title) {
    $all = Get-WindowLog
    $new = if ($all.Count -gt $Before) { @($all[$Before..($all.Count - 1)]) } else { @() }
    $down = @($new | Where-Object { $_ -match ' mouse down L ' }) | Select-Object -First 1
    $up = @($new | Where-Object { $_ -match ' mouse up L ' }) | Select-Object -First 1
    if (-not $down -or -not $up) {
        Write-Host "  ${Title}: the window log has no press and release for this try ($($new.Count) new lines)"
        return
    }
    $from = [int64]("$down" -replace '^tick=(\d+) .*$', '$1')
    $to = [int64]("$up" -replace '^tick=(\d+) .*$', '$1')
    $shown = @()
    # The try's own stretch of the log, and a little before it.
    $start = [math]::Max(0, $Before - 4000)
    foreach ($line in $all[$start..($all.Count - 1)]) {
        if ("$line" -match '^tick=(\d+) noted=(\S+) (.*)$') {
            $at = [int64]$Matches[1]
            if ($at -ge $from - 200 -and $at -le $to + 200) {
                $shown += ('      {0} {1,5} ms  {2}  (noted {3})' -f $(if ($at -ge $from -and $at -le $to) { '>' } else { ' ' }), ($at - $from), $Matches[3], $Matches[2])
            }
        }
    }
    Write-Host "  ${Title}. What Windows reported of windows, 200 ms either side; the press is at 0 and the release at $($to - $from) ms by Windows' clock, and `">`" marks what falls between them:"
    if ($shown.Count -gt 400) {
        Write-Host "      ... ($($shown.Count - 400) lines left out from the middle)"
        $shown = @($shown[0..199]) + @($shown[-200..-1])
    }
    $shown | ForEach-Object { Write-Host $_ }
}

# A recycle: every page leaves and loads again, in well under a second.
# While the Island's page is gone the Island draws nothing and is hidden,
# so a press where its surface was lands behind. The press is judged only
# if the app had not shown the Island again by then: a press on an Island
# that is back is the Island's own (what can be seen can be clicked). If
# the page was back first, another recycle is tried, three in all.
#
# The press is sent when the app's log says "memory: every page heard its
# old process end": every page has left and every page's old process is
# gone. That is the moment the page is gone, and nothing of the dock's
# changes from then until the pages load again.
#
# It used to be sent on "island: hidden", which says only that the
# Island's page has left. The pages leave in no set order, so the press
# then raced the others: when the dock's own page left after the Island's,
# the dock's window changed under a held button, and Windows sent the
# window behind a move at the place of the press. Run 158512545640 shows
# it at 175%: the window behind got [down L 1, drag L, up L], with the
# dock's page_started and page_loaded 4 and 6 ms after the press; in the
# tries where the dock's page had left 13 to 31 ms before the press there
# was no move. "memory: every page has left its process" comes too early
# to be the cue as well: in that run the dock's old page process ended 9
# to 11 ms after it, every time, and the script takes 7 to 16 ms from a
# log line to a press. From "every page heard its old process end" to the
# dock's page starting to load again was 105 to 127 ms, with nothing
# logged in between.
#
# What is judged has not changed: any move, any other button event, fails.
function Test-Gone($Compact) {
    $where = [pscustomobject]@{ Name = 'where the surface was'; X = $Compact.HoverX; Y = $Compact.HoverY; Dx = 0.0; Dy = 1.0 }
    $problems = @('never tried'); $lines = @(); $ms = -1
    foreach ($try in 1..3) {
        Reset-Island $Compact
        Start-Sleep -Milliseconds 350
        $offset = Get-LogLength
        $script:checkOffset = $offset
        $before = (Get-Events).Count
        $hidden = $false; $gone = $false; $said = ''; $new = $null; $ms = -1
        $windowsBefore = (Get-WindowLog).Count
        # When the press was sent and when its release was seen at the
        # window behind, by this PC's clock, which is the app's log's too.
        $pressedAt = $null; $releasedBy = $null
        Send-Bench 'KaleoBenchRecycle'
        try {
            $hidden = Wait-Log $offset 'island: hidden' 30000
            # The pointer goes there while the pages are still leaving, so
            # only the press itself follows the cue.
            Send-PointerTo $where.X $where.Y
            $gone = Wait-Log $offset 'memory: every page heard its old process end' 30000
            $pressedAt = [DateTime]::UtcNow
            $clock = Invoke-Action 'left' $where
            # What the app had said by the time the press was sent.
            $said = Read-LogSince $offset
            while ($clock.ElapsedMilliseconds -lt 600) {
                $seen = @(Get-Events)
                if ($seen.Count -gt $before) {
                    if ($ms -lt 0) { $ms = [int]$clock.ElapsedMilliseconds }
                    if (@($seen[$before..($seen.Count - 1)] | Where-Object { $_ -match '^up L ' }).Count) { $releasedBy = [DateTime]::UtcNow; break }
                }
                Start-Sleep -Milliseconds 5
            }
            $new = Wait-Events $before
            try {
                Wait-Until -TimeoutMs 30000 -What "the recycle's log line" -Condition {
                    (Read-LogSince $offset) -match 'memory: (recycled page process|recycle skipped)'
                } | Out-Null
            } catch { $failures.Add("$($script:percent)% page gone: the log never said how the recycle ended") }
        } finally {
            Send-Bench 'KaleoBenchUnlock'
        }
        $recycle = @((Read-LogSince $offset) -split "`n" | Where-Object { $_ -match 'memory: (recycled page process|recycle skipped)' })
        $skipped = $recycle.Count -and "$($recycle[-1])" -notmatch 'memory: recycled page process'
        if ($skipped) {
            $why = if ("$($recycle[-1])" -match 'recycle skipped \((.*)\)') { $Matches[1] } else { 'no reason in the log' }
            Note "$($script:percent)%: the recycle was skipped: $why"
        }
        # The page is back, the Island with it.
        try {
            Wait-Until -TimeoutMs 30000 -What 'the Island back after the recycle' -Condition {
                (Test-IslandShown) -and ((Read-LogSince $offset) -match 'island: hidden[\s\S]*island: shown')
            } | Out-Null
            Wait-Until -TimeoutMs 30000 -What 'the surface in the log again' -Condition { $null -ne (Get-Surface $offset) } | Out-Null
        } catch {
            $problems = @("the Island did not come back after the recycle ($($_.Exception.Message))")
            break
        }
        Start-Sleep -Seconds 2
        $lines = if ($new) { $new.Mouse } else { @() }
        # When the Island came back after the recycle hid it, by the app's
        # own log, read now that the log has been written out (the line
        # can reach the file a moment after the fact).
        $shownAt = $null
        if ((Read-LogSince $offset) -match 'island: hidden[\s\S]*?(\d{4}-\d\d-\d\dT[\d:.]+Z)\s+INFO island: shown') {
            try { $shownAt = [DateTime]::Parse($Matches[1], [Globalization.CultureInfo]::InvariantCulture, [Globalization.DateTimeStyles]::RoundtripKind).ToUniversalTime() } catch { $shownAt = $null }
        }
        $backAfter = if ($null -ne $shownAt -and $null -ne $pressedAt) { [int]($shownAt - $pressedAt).TotalMilliseconds } else { $null }
        $releasedAfter = if ($null -ne $releasedBy -and $null -ne $pressedAt) { [int]($releasedBy - $pressedAt).TotalMilliseconds } else { $null }
        $times = "the log's `"island: shown`" is $(if ($null -eq $backAfter) { 'not there' } else { "$backAfter ms after the press was sent" }), the release was seen at the window behind $(if ($null -eq $releasedAfter) { 'never' } else { "$releasedAfter ms after it" })"
        # For reading the order of things: every line the app logged from
        # the recycle's ask to 0.7 s after the press, each with its time
        # from the press (debug lines too: the bench build writes them).
        # Printed for every try, the ones that pass as well, so a press
        # that got a move can be read against one that did not.
        if ($null -ne $pressedAt) {
            $timed = @()
            foreach ($line in ((Read-LogSince $offset) -split "`n")) {
                if ("$line" -match '^(\d{4}-\d\d-\d\dT[\d:.]+Z)\s+(.*\S)\s*$') {
                    $words = $Matches[2]
                    try { $at = [DateTime]::Parse($Matches[1], [Globalization.CultureInfo]::InvariantCulture, [Globalization.DateTimeStyles]::RoundtripKind).ToUniversalTime() } catch { continue }
                    $from = [int]($at - $pressedAt).TotalMilliseconds
                    if ($from -le 700) { $timed += ('      {0,6} ms  {1}' -f $from, $(if ($words.Length -gt 240) { $words.Substring(0, 240) + ' ...' } else { $words })) }
                }
            }
            if ($timed.Count -gt 120) { $timed = @("      ... ($($timed.Count - 120) earlier lines left out)") + @($timed[-120..-1]) }
            Write-Host "  page gone: try $try at $($script:percent)%: the window behind got [$($lines -join ', ')]; $times. The app's lines, by their time from the press:"
            $timed | ForEach-Object { Write-Host $_ }
            # What Windows reported of windows around the press: for every
            # try that got a move, and for the first one of the run that
            # did not, to read against it.
            $withMove = @($lines | Where-Object { $_ -match '^drag ' }).Count -gt 0
            if ($withMove -or -not $script:cleanGoneShown) {
                if (-not $withMove) { $script:cleanGoneShown = $true }
                Show-WindowEvents $windowsBefore "page gone: try $try at $($script:percent)%, $(if ($withMove) { 'which got a move' } else { 'which got no move (shown once, for comparison)' })"
            }
        }
        if (-not $hidden) {
            $problems = @('the recycle never hid the Island')
        } elseif ($skipped) {
            $problems = @("the recycle was skipped: $why")
        } elseif (-not $gone) {
            $problems = @('the log never said "memory: every page heard its old process end" (the app warns when a page did not), so the pages were not known to be gone when the press was sent')
        } elseif (($said -match 'island: hidden[\s\S]*island: shown') -or ($null -ne $backAfter -and $backAfter -le 0)) {
            $problems = @('the page was back and the Island shown again before the press was sent: not a press while the page was gone')
            Write-Host "  page gone: try $try was not a press while the page was gone (the Island was back first; $times)"
            continue
        } else {
            # A move with the button held, at the very place of the press,
            # when the script sent none: Windows' own, which it sends the
            # window that has the mouse when another window comes to lie
            # under a still pointer. Where the app's log also says the
            # Island came back between the press and the release, the
            # page was not gone for the whole press: not a press while the
            # page was gone, and it is tried again. Both must hold. A move
            # at the press with no Island back in between is judged, and
            # so is a move to any other place.
            $press = if ($lines.Count) { ($lines[0] -split ' ')[-1] } else { '' }
            $moves = @($lines | Where-Object { $_ -match '^drag L ' })
            $moved = @($moves | Where-Object { ($_ -split ' ')[-1] -ne $press })
            $atPress = $moves.Count -and -not $moved.Count
            $during = $null -ne $backAfter -and $null -ne $releasedAfter -and $backAfter -gt 0 -and $backAfter -le $releasedAfter
            if ($moves.Count) {
                Write-Host "  page gone: try $try, the window behind got [$($lines -join ', ')]: the move is $(if ($atPress) { "at the place of the press ($press)" } else { 'not at the place of the press' }); $times"
            }
            if ($atPress -and $during) {
                $problems = @("the page came back, and the Island with it, between the press and the release (the window behind got [$($lines -join ', ')], the move at the place of the press; $times): not a press while the page was gone")
                Write-Host "  page gone: try $try was not a press while the page was gone (the Island came back during the press)"
                continue
            }
            $problems = @(Get-Problems 'left' $lines $where)
            if ($ms -gt $withinMs) { $problems += "the press reached the window behind after $ms ms (limit $withinMs)" }
            if ($new.Keyboard.Count) { $problems += "the text box behind lost the keyboard ($(@($new.Keyboard | ForEach-Object { ($_ -split ' ')[0] }) -join ', '))" }
        }
        break
    }
    Add-Check 'page gone' $where.Name 'left' $problems $lines $ms
}

# Narrator's way in. Narrator asks UI Automation what is under the
# pointer; the sensor's window lies there, over the Island's own. The
# answer must be the Island's button, not an empty window. Then a real
# click on it, made while the hover level is still opening.
function Test-Button($Compact) {
    Reset-Island $Compact
    $script:checkOffset = Get-LogLength
    Enter-Surface $Compact
    Start-Sleep -Milliseconds 1500
    $name = 'Turn off'
    $script:button = $null
    $problems = @()
    try {
        Wait-Until -TimeoutMs 15000 -What "the Island's $name button in the accessibility tree" -Condition {
            # The page's tree is made the first time someone asks for it.
            try {
                $root = [Windows.Automation.AutomationElement]::FromHandle((Get-Island))
                $named = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty, $name)
                $script:button = $root.FindFirst([Windows.Automation.TreeScope]::Descendants, $named)
                $null -ne $script:button -and -not $script:button.Current.BoundingRectangle.IsEmpty
            } catch { $false }
        } | Out-Null
    } catch { $problems += "the Island's $name button is not in the accessibility tree" }
    $x = 0; $y = 0
    if ($null -ne $script:button) {
        $box = $script:button.Current.BoundingRectangle
        $x = [int]($box.X + $box.Width / 2); $y = [int]($box.Y + $box.Height / 2)
        # A screen reader asks again as the pointer moves, and the web
        # view answers a first question with what it knows and looks the
        # point up for the next: asked for up to five seconds.
        $first = $null; $what = ''; $kind = ''; $class = ''; $asked = 0
        $clock = [Diagnostics.Stopwatch]::StartNew()
        try {
            while ($clock.ElapsedMilliseconds -lt 5000) {
                $found = [Windows.Automation.AutomationElement]::FromPoint([Windows.Point]::new($x, $y))
                $asked++
                $what = "$($found.Current.Name)"; $kind = $found.Current.ControlType.ProgrammaticName; $class = "$($found.Current.ClassName)"
                if ($null -eq $first) { $first = "'$what' ($kind, class '$class')" }
                if ($what -eq $name) { break }
                Start-Sleep -Milliseconds 250
            }
            Note "$($script:percent)%: UI Automation finds '$what' ($kind, class '$class') at $x,$y, the middle of the Island's $name button (asked $asked time(s) in $($clock.ElapsedMilliseconds) ms; the first answer was $first)."
            if ($what -ne $name) { $problems += "UI Automation finds '$what' (class '$class') at the button, not '$name'" }
        } catch { $problems += "UI Automation could not say what is at the button: $($_.Exception.Message)" }
    }
    Add-Check "Narrator's way in" "the $name button" 'element at the point' $problems @() -1

    # A click on the button while the hover level is still opening: what
    # can be seen can be clicked. The pointer goes to where the button
    # will be, the surface grows to it, and the click there must reach the
    # button (Do Not Disturb goes off, and the Island, with nothing live,
    # hides) with nothing landing on the window behind. A press that falls
    # after the surface came to rest is not one mid-way: Do Not Disturb
    # goes back on and it is tried again, three times in all.
    $problems = @('the button was not found, so it could not be clicked')
    $lines = @()
    if ($null -ne $script:button) {
        foreach ($try in 1..3) {
            Reset-Island $Compact
            Start-Sleep -Milliseconds 500
            $offset = Get-LogLength
            $script:checkOffset = $offset
            $before = (Get-Events).Count
            Enter-Surface $Compact
            $moving = Wait-Log $offset 'island: surface on its way' 3000
            Send-PointerTo $x $y
            Start-Sleep -Milliseconds 120
            $reached = $false
            $clock = [Diagnostics.Stopwatch]::StartNew()
            while ($clock.ElapsedMilliseconds -lt 3000 -and -not $reached) {
                $reached = Test-OnSurface $offset
                if (-not $reached) { Start-Sleep -Milliseconds 5 }
            }
            Send-Button L Down; Send-Button L Up
            $said = Read-LogSince $offset
            $off = Wait-Log $offset 'island: hidden' 15000
            $new = Wait-Events $before
            $lines = $new.Mouse
            $problems = @()
            if (-not $moving) {
                $problems += 'the hover level never started to open'
            } elseif (-not $reached) {
                $problems += 'the hover level did not grow to the pointer resting where the button will be'
            } elseif ($said -match 'island: surface on its way[\s\S]*island: surface at rest') {
                $problems += 'the surface had come to rest before the press: not a press mid-way'
            }
            if (-not $off) { $problems += "a click on $name while the hover level opened did not reach it (the Island still shows)" }
            if ($lines.Count) { $problems += "the window behind got [$(@($lines | ForEach-Object { ($_ -replace ' -?\d+,-?\d+$', '') }) -join ', ')]" }
            if ($new.Keyboard.Count) { $problems += 'the text box behind lost the keyboard' }
            if (-not $problems.Count) { break }
            Write-Host "  a click on the button, mid-way: try $try was $($problems -join '; ')"
            if ($off -and $try -lt 3) {
                $cueFrom = Get-LogLength
                Send-Bench 'KaleoBench.QuietAuto.On'
                Wait-IslandQuiet 'Do Not Disturb again' $cueFrom
                Start-Sleep -Seconds 3
            }
        }
    }
    Add-Check 'a click on the Island, mid-way' "the $name button" 'left' $problems $lines -1
    Move-Pointer $Compact.AwayX $Compact.AwayY
}

# The web view browser processes that are running now: for each, which exe
# it serves (the shipped dock or the measurement one), its data folder,
# its options, and its integrity level. Two docks may not share one
# browser process with different options, nor one with other rights.
function Get-WebViewOwners {
    $found = @(Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe'" -ErrorAction SilentlyContinue |
        Where-Object { $_.CommandLine -and $_.CommandLine -notmatch '--type=' })
    return @($found | ForEach-Object {
            $line = $_.CommandLine
            $exe = if ($line -match '--webview-exe-name=("[^"]+"|\S+)') { $Matches[1].Trim('"') } else { 'unknown exe' }
            $data = if ($line -match '--user-data-dir=("[^"]+"|\S+)') { $Matches[1].Trim('"') } else { 'unknown folder' }
            $options = @([regex]::Matches($line, '--(disable-features|enable-features|renderer-process-limit|js-flags|lang|disable-gpu\S*|process-per-\S+|single-process)(=("[^"]+"|\S+))?') | ForEach-Object { $_.Value }) -join ' '
            "pid $($_.ProcessId), for $exe, at $((Get-Level $_.ProcessId).Name) integrity, data $data, options: $options"
        })
}

# The dock as a program that is not run as administrator, started as
# Start-Dock starts it otherwise.
function Start-LoweredDock([string]$Exe, [string]$Bench) {
    $offset = Get-LogLength
    $env:KALEO_BENCH = $Bench
    try { $id = [KaleoCi.Inject]::StartWithoutAdmin($Exe) } finally { Remove-Item Env:\KALEO_BENCH -ErrorAction SilentlyContinue }
    Wait-Until -TimeoutMs 30000 -What 'dock visible log line' -Condition { (Read-LogSince $offset) -match 'dock_visible_ms=(\d+)' } | Out-Null
    return [pscustomobject]@{ Process = (Get-Process -Id $id) }
}

$levels = @{ 0x1000 = 'low'; 0x2000 = 'medium'; 0x3000 = 'high'; 0x4000 = 'system' }
function Get-Level([int]$Id) {
    $level = [KaleoCi.Inject]::Integrity($Id)
    $name = if ($levels.ContainsKey($level)) { $levels[$level] } else { 'unknown' }
    $elevated = switch ([KaleoCi.Inject]::Elevated($Id)) { 1 { 'an elevated token' } 0 { 'a token that is not elevated' } default { 'a token of unknown kind' } }
    return [pscustomobject]@{ Level = $level; Name = $name; Token = $elevated }
}

$dock = Join-Path $BenchDir 'kaleo-dock-bench.exe'
$calendar = Join-Path $script:DataDir 'calendar.json'
$unapplied = 0
$script:loweredNotJudged = $false
# The lowered step: the dock is not below the window behind, so the
# pointer cases are judged as a program not run as administrator, and a
# window above the dock is not.
$script:loweredSameLevel = $false
# Page gone: whether a try that got no move has had Windows' own report of
# windows printed yet (once a run, to read a try with a move against).
$script:cleanGoneShown = $false
try {
    $null = Install-Dock $Installer
    $installed = Find-InstalledDock
    if (-not $Lowered) {
        # A first start on a cold profile stalls for about a second while
        # WebView2 loads, and this job is not about first starts: should
        # the installer not have warmed the profile, it is done by hand.
        Note "The WebView2 profile is warmed by $(Invoke-WarmUpIfSkipped $installed)."
    }
    Get-Process kaleo-dock, kaleo-dock-bench -ErrorAction SilentlyContinue | ForEach-Object { Start-Process -FilePath $installed -ArgumentList '--quit' -Wait }
    if ($Lowered) {
        # The installer's own launch. Its last page's "Launch Kaleo Dock"
        # and the silent installer's /R both start the dock the same way
        # (nsis_tauri_utils::RunAsUser, in src-tauri/nsis/installer.nsi):
        # as the user's shell, not as the installer, so a dock started by
        # an installer that was run as administrator is not elevated. The
        # installer itself never asks for more rights (it installs for the
        # current user). Here it is run by this elevated job with /R, and
        # the dock it starts is looked at: its token must have no more
        # rights than the shell's (Explorer's).
        #
        # And the installer's warm-up. The web view profile is made
        # before the first start by an installer that runs elevated too,
        # but as the user: the program that makes it has no more rights
        # than the shell, so than the dock will have. It leaves no line in
        # install.log then.
        $webViewDir = Join-Path $script:DataDir 'WebView2'
        $installLog = Join-Path (Split-Path $installed) 'install.log'
        $clock = [Diagnostics.Stopwatch]::StartNew()
        while ($clock.ElapsedMilliseconds -lt 20000 -and (Get-Process msedgewebview2 -ErrorAction SilentlyContinue)) { Start-Sleep -Milliseconds 500 }
        Get-Process msedgewebview2 -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
        Start-Sleep -Seconds 1
        Remove-Item $webViewDir -Recurse -Force -ErrorAction SilentlyContinue
        if (Test-Path $webViewDir) {
            $failures.Add('the WebView2 folder could not be removed before the install, so who makes it first was not judged')
        } else {
            $began = Get-Date
            $setup = Start-Process -FilePath $Installer -ArgumentList '/S' -PassThru
            $null = $setup.Handle
            $warmer = $null
            $clock = [Diagnostics.Stopwatch]::StartNew()
            while (-not $setup.HasExited -and $clock.Elapsed.TotalMinutes -lt 3) {
                # The dock's program also answers --quit during an install.
                if ($null -eq $warmer) {
                    $running = Get-CimInstance Win32_Process -Filter "Name = 'kaleo-dock.exe'" | Where-Object CommandLine -match '--warm-up' | Select-Object -First 1
                    if ($running) { $warmer = Get-Level $running.ProcessId }
                }
                Start-Sleep -Milliseconds 50
            }
            if (-not $setup.HasExited) { $failures.Add('the installer (/S) had not ended after 3 minutes') }
            else { $null = Confirm-Install $setup $Installer $began $clock.ElapsedMilliseconds }
            $line = if (Test-Path $installLog) { "$(Get-Content $installLog -Raw)".Trim() } else { '' }
            $made = Test-Path $webViewDir
            Note "The installer, run by this job with $((Get-Level $PID).Token): install.log says '$line'; the WebView2 folder is $(if ($made) { 'there' } else { 'not there' }) after it."
            if ($line) { $failures.Add("the installer left a line in install.log: '$line'") }
            if (-not $made) { $failures.Add('the installer did not warm the web view profile') }
            $shell = Get-Process explorer -ErrorAction SilentlyContinue | Select-Object -First 1
            if ($null -eq $warmer) {
                $failures.Add('the warm-up was not seen while the installer ran, so its rights were not judged')
            } elseif ($null -eq $shell) {
                Note "The warm-up ran at $($warmer.Name) integrity with $($warmer.Token). Explorer was not found to judge it by."
            } else {
                $shells = Get-Level $shell.Id
                Note "The warm-up ran at $($warmer.Name) integrity with $($warmer.Token), Explorer at $($shells.Name) with $($shells.Token)."
                if ($warmer.Level -gt $shells.Level -or ($warmer.Token -eq 'an elevated token' -and $shells.Token -ne 'an elevated token')) {
                    $failures.Add("the installer's warm-up had more rights than the shell ($($warmer.Name) integrity with $($warmer.Token))")
                }
            }
        }
        $offset = Get-LogLength
        # The installer alone is waited for: -Wait would also wait for the
        # dock it launches, which stays.
        $began = Get-Date
        $clock = [Diagnostics.Stopwatch]::StartNew()
        $setup = Start-Process -FilePath $Installer -ArgumentList '/S', '/R' -PassThru
        $null = $setup.Handle
        if (-not $setup.WaitForExit(180000)) { $failures.Add('the installer (/S /R) had not ended after 3 minutes') }
        else { $null = Confirm-Install $setup $Installer $began $clock.ElapsedMilliseconds }
        $launched = $null
        try {
            Wait-Until -TimeoutMs 40000 -What 'the dock the installer launched' -Condition {
                (Get-Process kaleo-dock -ErrorAction SilentlyContinue) -and ((Read-LogSince $offset) -match 'dock_visible_ms=')
            } | Out-Null
            $launched = Get-Process kaleo-dock -ErrorAction SilentlyContinue | Select-Object -First 1
        } catch { $failures.Add("the installer's launch (/R) did not start the dock: $($_.Exception.Message)") }
        if ($null -ne $launched) {
            $theirs = Get-Level $launched.Id
            $shell = Get-Process explorer -ErrorAction SilentlyContinue | Select-Object -First 1
            $shells = if ($shell) { Get-Level $shell.Id } else { $null }
            $mine = Get-Level $PID
            Note "The installer's launch: the dock it started runs at $($theirs.Name) integrity (0x$('{0:x}' -f $theirs.Level)) with $($theirs.Token). Explorer runs at $(if ($shells) { "$($shells.Name) integrity with $($shells.Token)" } else { 'an unknown level (not found)' }). This job, which ran the installer, runs at $($mine.Name) integrity with $($mine.Token)."
            $dockElevated = $theirs.Token -eq 'an elevated token'
            $shellElevated = $null -ne $shells -and $shells.Token -eq 'an elevated token'
            if ($dockElevated -and -not $shellElevated) {
                $failures.Add("the installer's launch started the dock elevated ($($theirs.Name) integrity) though the shell is not")
            } elseif ($null -ne $shells -and $theirs.Level -gt $shells.Level) {
                $failures.Add("the installer's launch started the dock at $($theirs.Name) integrity, above the shell's $($shells.Name)")
            } elseif ($dockElevated) {
                Note "Not judged here: on this runner the shell itself is elevated (Windows' account control is off), so a launch as the shell is elevated too. What a PC with account control on does is in the PR's how-to-test."
            } else {
                Note "The installer's launch started the dock without elevation."
            }
            if (Test-Path $webViewDir) {
                Note 'The WebView2 folder is there once the dock the installer launched is up.'
            } else {
                $failures.Add('the dock the installer launched is up, but there is no WebView2 folder')
            }
            Start-Process -FilePath $installed -ArgumentList '--quit' -Wait
            Start-Sleep -Seconds 3
        }
    }
    if ($Gap) {
        # The calendar the dock reads at start: this branch's own file.
        $ref = if ($env:GITHUB_HEAD_REF) { $env:GITHUB_HEAD_REF } else { $env:GITHUB_REF_NAME }
        New-Item -ItemType Directory -Force -Path $script:DataDir | Out-Null
        @{ link = "https://raw.githubusercontent.com/$($env:GITHUB_REPOSITORY)/$ref/scripts/ci/half-hourly.ics" } | ConvertTo-Json -Compress | Set-Content $calendar
    }

    # 150% and 175% need a screen large enough for Windows to offer them.
    $screen = Get-DisplayResolution
    if ($screen.Width -lt 1920 -or $screen.Height -lt 1080) {
        $changed = Set-DisplayResolution 1920 1080
        Start-Sleep -Seconds 3
        $now = Get-DisplayResolution
        Note "The screen was $($screen.Width) x $($screen.Height); asked for 1920 x 1080 (Windows answered $changed); it is $($now.Width) x $($now.Height)."
    }
    # The Island's motion is what the mid-way cases are about. Where
    # Windows has animations off (as a server does), the page draws each
    # shape at once; they are turned on for this run and put back after.
    $animations = 0
    [void][KaleoCi.Native]::SpiInt(0x1042, 0, [ref]$animations, 0) # SPI_GETCLIENTAREAANIMATION
    $script:animationsWere = $animations
    if (-not $animations) {
        [void][KaleoCi.Native]::SpiSet(0x1043, 0, [IntPtr]1, 3) # SPI_SETCLIENTAREAANIMATION, saved and told
        Note 'Windows had animations off; they are on for this run.'
    }
    if ($Lowered) {
        # A web view process left by a copy that ran with more rights
        # would be asked to serve one with fewer, and refuse (WebView2's
        # 0x80080005). What is there is said, so the log shows whether
        # that was the cause; then they are waited out, and stopped.
        # The other suspect: the data folder and its WebView2 folder were
        # made by copies with more rights (the installer's warm-up and the
        # steps before this one), and a copy with fewer may not be let
        # write there. Who owns them, who may do what, and any integrity
        # label, as icacls says it.
        $acl = [Collections.Generic.List[string]]::new()
        $webViewDir = Join-Path $script:DataDir 'WebView2'
        $look = @($script:DataDir, $webViewDir)
        if (Test-Path $webViewDir) { $look += @(Get-ChildItem $webViewDir -Force -ErrorAction SilentlyContinue | Select-Object -First 12 | ForEach-Object { $_.FullName }) }
        foreach ($path in $look) {
            if (-not (Test-Path $path)) { $acl.Add("$path is not there."); continue }
            $owner = try { (Get-Acl -LiteralPath $path).Owner } catch { "unknown ($($_.Exception.Message))" }
            $acl.Add("$path, owner $owner")
            @(icacls $path 2>&1) | Where-Object { "$_".Trim() -and "$_" -notmatch 'Successfully processed' } | ForEach-Object { $acl.Add("    $("$_".Trim())") }
        }
        $labelled = @($acl | Where-Object { $_ -match 'Mandatory Label' }).Count
        Note "Before the lowered start: the data folder and its WebView2 folder, $($look.Count) paths looked at, $labelled with an integrity label (the list is in the log and in acl.txt)."
        $acl | ForEach-Object { Write-Host "  $_" }
        $acl | Set-Content (Join-Path $OutDir 'acl.txt')
        $webViews = { @(Get-Process msedgewebview2 -ErrorAction SilentlyContinue) }
        $levelsOf = { param($Processes) (@($Processes | ForEach-Object { (Get-Level $_.Id).Name } | Sort-Object -Unique) -join ', ') }
        $owners = @(Get-WebViewOwners)
        $owners | Set-Content (Join-Path $OutDir 'webviews.txt')
        Note "Before the lowered start: $($owners.Count) web view browser process(es) running$(if ($owners.Count) { ': ' + ($owners -join ' | ') })."
        $left = & $webViews
        Note "Before the lowered start: $($left.Count) web view process(es) left by earlier copies$(if ($left.Count) { ", at $(& $levelsOf $left) integrity" })."
        $clock = [Diagnostics.Stopwatch]::StartNew()
        while ($clock.ElapsedMilliseconds -lt 20000 -and (& $webViews).Count) { Start-Sleep -Milliseconds 500 }
        $still = & $webViews
        if ($left.Count) { Note "After $([int]($clock.ElapsedMilliseconds / 1000)) s: $($still.Count) still there$(if ($still.Count) { ", at $(& $levelsOf $still) integrity; stopped" })." }
        $still | Stop-Process -Force -ErrorAction SilentlyContinue
        Start-Sleep -Seconds 2
    }

    foreach ($percent in $Scales) {
        $script:percent = $percent
        Set-DisplayScale $percent
        Start-Sleep -Seconds 2
        Remove-Item $eventLog -ErrorAction SilentlyContinue
        $process = $null
        $backdrop = $null
        try {
            $backdrop = Start-Backdrop '#303A50' -EventLog $eventLog
            $logStart = Get-LogLength
            $script:logStart = $logStart
            $script:checkOffset = 0
            $bench = 'renderer-limit,quiet-auto,recycle-now,island-hang'
            # The copy that ran at the last scale has quit, but its web view
            # browser process can take some seconds more to go, and a dock
            # started meanwhile makes its own web view slowly (1.3 s on the
            # app's own thread, once). This job is not about starting
            # again at once: the last copy's are waited out, half a minute
            # at most, and how long it took is said.
            $waited = [Diagnostics.Stopwatch]::StartNew()
            while ($waited.ElapsedMilliseconds -lt 30000 -and @(Get-WebViewOwners).Count) { Start-Sleep -Milliseconds 250 }
            if ($waited.ElapsedMilliseconds -gt 1000) {
                Note "$percent%: waited $([int]($waited.ElapsedMilliseconds / 1000)) s for the last copy's web view browser process to go before starting the dock."
            }
            $owners = @(Get-WebViewOwners)
            Write-Host "$percent%: before the dock starts, $($owners.Count) web view browser process(es) are running."
            $owners | ForEach-Object { Write-Host "    $_" }
            $started = if (-not $Lowered) {
                Start-Dock $dock $bench
            } else {
                # A program that is not run as administrator: the token
                # Windows' account control gives an administrator's
                # ordinary programs. Windows must call it "not elevated".
                Start-LoweredDock $dock $bench
            }
            $process = $started.Process
            # Who may take what: Windows keeps a lower process out of what
            # the pointer does on a higher one's window.
            $ours = Get-Level $process.Id
            $behind = Get-Level $backdrop.Id
            Note "$percent%: the dock runs at $($ours.Name) integrity (0x$('{0:x}' -f $ours.Level)) with $($ours.Token), the window behind at $($behind.Name) (0x$('{0:x}' -f $behind.Level)) with $($behind.Token)."
            if ($Lowered -and ($ours.Level -lt 0 -or $behind.Level -lt 0)) {
                $failures.Add("$percent%: the integrity level of the dock or of the window behind could not be read, so what was tested is not known")
            } elseif ($Lowered -and $ours.Level -ge $behind.Level) {
                # Windows keeps a process out of a window's input by level,
                # not by whether its token is elevated. Where account
                # control is off (this runner), a token that is not
                # elevated still runs at high integrity, the same as the
                # window behind: nothing separates them, and lowering the
                # level as well makes Explorer, which is high there too,
                # refuse the dock its place. So the cases below are judged
                # as a program without administrator rights, and the
                # window above the dock is said to be not judged.
                $script:loweredSameLevel = $true
            }
            if ($Lowered) {
                # The start itself: as a program not run as administrator,
                # the dock comes up and its web view is made.
                $problems = @()
                try {
                    Wait-Until -TimeoutMs 30000 -What "the dock's web view" -Condition { (Read-LogSince $logStart) -match 'surfaces: web view built label="?dock' } | Out-Null
                } catch { $problems += "the dock's web view was not made within 30 s" }
                if ((Read-LogSince $logStart) -match 'surfaces: the web view was not made') { $problems += 'the log says a web view was not made' }
                $script:checkOffset = 0
                Add-Check 'lowered start' 'the dock' 'start' $problems @() -1
                # Before anything is judged: Windows itself must call the
                # dock's token "not elevated". A token that only has its
                # level lowered is not what a user's program has.
                if ($ours.Token -ne 'a token that is not elevated') {
                    $failures.Add("$percent%: the dock runs with $($ours.Token), so it is not a program run without administrator rights and nothing over an admin's window is judged")
                    Note "$percent%: the dock runs with $($ours.Token): nothing over an admin's window is judged."
                    continue
                }
                # The pointer over an admin's window needs the dock in its
                # place, which Explorer gives it, and then the Island's
                # window. If Explorer refuses a dock below it (seen on this
                # runner, whose Explorer is elevated, with a token that
                # only had its level lowered), the Island's window is never
                # made and the pointer cases can't be tried: said, and not
                # judged.
                $made = Wait-Log $logStart 'island: window made' 20000
                if (-not $made) {
                    $refused = (Read-LogSince $logStart) -match 'AppBar registration failed'
                    $shell = Get-Process explorer -ErrorAction SilentlyContinue | Select-Object -First 1
                    $shells = if ($shell) { Get-Level $shell.Id } else { $null }
                    Note "$percent%: not judged here: the Island's window was not made$(if ($refused) { ', because Explorer refused the dock its place ("AppBar registration failed")' }). Explorer runs at $(if ($shells) { "$($shells.Name) integrity with $($shells.Token)" } else { 'an unknown level' }), the dock at $($ours.Name) with $($ours.Token). The pointer over an admin's window needs a PC with account control on; the steps are in the PR's how-to-test."
                    $script:loweredNotJudged = $true
                    continue
                }
                Note "$percent%: the dock has its place and the Island its window, as a program not run as administrator ($($ours.Name) integrity, $($ours.Token)), under a window at $($behind.Name) integrity: the pointer cases are judged.$(if ($script:loweredSameLevel) { " NOT JUDGED: a window at a higher integrity level than the dock. The dock's level is $($ours.Name), the window's $($behind.Name), so nothing separates them." })"
            }
            Start-Sleep -Seconds 6
            # The dock drops a switch of Do Not Disturb made before Windows
            # has said how it stands ("quiet: still waiting for Windows; the
            # switch is dropped"), and on a runner that answer has taken 40 s.
            # The cue is sent once it is in.
            Wait-Until -TimeoutMs 120000 -What 'Windows saying how Do Not Disturb stands (quiet: ready)' -Condition {
                (Read-LogSince $logStart) -match 'quiet: ready'
            } | Out-Null
            if ((Read-LogSince $logStart) -match 'quiet: ready[^\n]*? ms=(\d+)' -and [int]$Matches[1] -gt 5000) {
                Note "$percent%: Windows took $($Matches[1]) ms to say how Do Not Disturb stands; the cue waited for it."
            }
            $cueFrom = Get-LogLength
            Send-Bench 'KaleoBench.QuietAuto.On'
            Wait-IslandQuiet "$percent%" $cueFrom
            # The scale the Island really has, which Windows may have
            # refused to change.
            $dpi = [KaleoCi.Native]::GetDpiForWindow((Get-Island))
            if ([math]::Round($dpi * 100 / 96) -ne $percent) {
                Note "$percent% not applied: the Island is at $([math]::Round($dpi * 100 / 96))%, so nothing at this scale is judged"
                $failures.Add("$percent%: this display scale could not be set, so it was not tested")
                $unapplied++
                continue
            }
            # The backdrop in front, its text box with the keyboard: one
            # click on it, well away from the Island and the box.
            Send-Click ([int]([KaleoCi.Native]::GetSystemMetrics(0) * 0.75)) ([int]([KaleoCi.Native]::GetSystemMetrics(1) * 0.6))
            $typing = $true
            try {
                Wait-Until -TimeoutMs 5000 -What 'the text box with the keyboard' -Condition {
                    $focus = @(Get-Events | Where-Object { $_ -match '^(focus|blur|inactive) ' })
                    $focus.Count -gt 0 -and $focus[-1] -match '^focus '
                } | Out-Null
            } catch { $typing = $false }
            if (-not $typing) { $failures.Add("$percent%: the backdrop's text box never had the keyboard, so keeping it could not be judged") }
            Start-Sleep -Milliseconds 300
            if ($Gap) {
                # Three minutes: after Windows' first answer its next ones
                # have been slow on a runner too.
                Wait-Until -TimeoutMs 180000 -What 'two capsules (Do Not Disturb and the next event)' -Condition {
                    $surface = Get-Surface $logStart
                    $null -ne $surface -and $surface.Spans.Count -eq 2
                } | Out-Null
            } else {
                Wait-Until -TimeoutMs 30000 -What 'the surface in the log' -Condition { $null -ne (Get-Surface $logStart) } | Out-Null
            }
            Start-Sleep -Seconds 2

            if ($Gap) {
                $set = Get-GapPoints (Get-Surface $logStart)
                Note "$percent%: the gap is $($set.GapPx) px wide, its middle at $($set.Points[0].X),$($set.Points[0].Y)."
                $script:passMs = 0
                Test-Point 'gap at rest' $set $set.Points[0] 'left' $false
                Test-Points 'gap, page alive' $set $set.Points $true 0
                # At rest before the page hangs: hung, it can close nothing.
                [void](Wait-Capsules $set)
                $hang = [Diagnostics.Stopwatch]::StartNew()
                Send-Bench 'KaleoBenchIslandHang'
                Start-Sleep -Seconds 1
                Test-Points 'gap, page hung' $set $set.Points $true 0
                Note "$percent%: the pointer was on the capsule for $($script:passMs) ms at the longest; the app opens after $openAfterMs."
                if ($hang.ElapsedMilliseconds -gt 28000) { $failures.Add("$percent% gap, page hung: the checks ran past the hang") }
                while ($hang.ElapsedMilliseconds -lt 32000) { Start-Sleep -Milliseconds 200 }
                if ($process.HasExited) { $failures.Add("$percent%: the dock exited") }
                continue
            }

            $compact = Get-Points (Get-Surface $logStart)
            Test-Point 'at rest' $compact $compact.Points[0] 'left' $false

            # Page alive: the hover level opens, and the points are its.
            $hovered = Get-HoveredPoints $logStart
            Note "$percent%: the hovered surface is $($hovered.Points[0].X + $outside) to $($hovered.Points[1].X - $outside) across; the points are $outside px outside it."
            Test-Points 'page alive' $hovered $hovered.Points
            if ($Lowered) {
                if ($process.HasExited) { $failures.Add("$percent%: the dock exited") }
                continue
            }

            # Mid-way: only what is drawn and stays takes the pointer.
            Test-MidWay 'opening' $compact $hovered
            Test-MidWay 'closing' $compact $hovered
            Test-MoveIn $compact $hovered

            # A finger and a pen.
            Test-Taps 'finger' $compact $hovered
            Test-Taps 'finger' $compact $hovered $true
            Test-Taps 'pen' $compact $hovered

            # The app's own thread asleep, five seconds at a time.
            Test-Frozen $compact $compact.Points[0]
            Start-Sleep -Seconds 2

            # Page hung: its script runs a loop for half a minute. The
            # surface stays as it was drawn last, the compact one.
            Reset-Island $compact
            $compact = Get-Points (Get-Surface $logStart)
            $hang = [Diagnostics.Stopwatch]::StartNew()
            Send-Bench 'KaleoBenchIslandHang'
            Start-Sleep -Seconds 1
            Test-Points 'page hung' $compact @($compact.Points[0], $compact.Points[7])
            if ($hang.ElapsedMilliseconds -gt 28000) { $failures.Add("$percent% page hung: the checks ran past the hang") }
            while ($hang.ElapsedMilliseconds -lt 32000) { Start-Sleep -Milliseconds 200 }
            Start-Sleep -Seconds 2

            # A recycle, then the same points on the page that loaded again.
            Reset-Island $compact
            $compact = Get-Points (Get-Surface $logStart)
            Test-Gone $compact
            Reset-Island $compact
            $again = Get-HoveredPoints $logStart
            Test-Points 'after the recycle' $again @($again.Points[1])

            # Last, because it ends the live state: what a screen reader
            # finds under the pointer, and a real click on it.
            Test-Button $compact

            if ($process.HasExited) { $failures.Add("$percent%: the dock exited") }
        } catch {
            $failures.Add("$percent%: stopped: $($_.Exception.Message)")
            Note "$percent%: stopped: $($_.Exception.Message)"
            # Why: the app's own log of this run (the job's Logs step has
            # only the last run's). Without the lines that repeat: the tray
            # icons' watch and each state of the tray.
            $said = @((Read-LogSince $logStart) -split "`n" | Where-Object { "$_".Trim() -and $_ -notmatch 'DEBUG tray|tray icons: (woke|watching)' } | ForEach-Object { "$_".TrimEnd() })
            if ($said.Count -gt 250) { $said = @("... ($($said.Count - 250) earlier lines left out; the whole log is in the job's artifacts, kaleo-$percent.log)") + @($said[-250..-1]) }
            Write-Host "$percent%: the app's log of this run:"
            $said | ForEach-Object { Write-Host "      $(if ($_.Length -gt 400) { $_.Substring(0, 400) + ' ...' } else { $_ })" }
        } finally {
            Move-Pointer 5 ([int]([KaleoCi.Native]::GetSystemMetrics(1) / 2))
            Start-Sleep -Seconds 1
            # What the app's log says of this scale that a reader of the
            # job needs: warnings, errors, the recycle, the calendar.
            $told = @((Read-LogSince $logStart) -split "`n" | Where-Object { $_ -match 'WARN|ERROR|memory: rec|calendar:|agenda' } | ForEach-Object { ($_ -replace '^\S+\s+', '').Trim() })
            if ($told.Count -gt 40) { $told = @("... ($($told.Count - 40) earlier lines left out)") + @($told[-40..-1]) }
            if ($told.Count) { Write-Host "$percent%: from the app's log:"; $told | ForEach-Object { Write-Host "      $_" } }
            if ((Read-LogSince $logStart) -match 'island: hook') { $failures.Add("$percent%: the log speaks of a mouse hook: there must be none") }
            # The app's whole log of this scale, with the job's artifacts.
            try { [IO.File]::WriteAllText((Join-Path $OutDir "kaleo-$percent.log"), (Read-LogSince $logStart)) } catch { Write-Host "the app's log was not saved: $($_.Exception.Message)" }
            try { Send-Bench 'KaleoBench.QuietAuto.Off' } catch { Write-Host 'Do Not Disturb was not switched back by cue; the exit puts it back.' }
            Start-Sleep -Seconds 2
            if ($null -ne $process -and -not $process.HasExited) { Stop-Dock $dock $process }
            if ($null -ne $backdrop) { Stop-Process -Id $backdrop.Id -Force -ErrorAction SilentlyContinue }
        }
    }
    if (-not $Gap -and -not $Lowered) {
        # Quit and start again at once. The scales above wait for the last
        # copy's web view browser process to go, so that this job does not
        # make this case by accident; a user can still do it, and then the
        # dock makes its web view while the last copy's is on its way out.
        # Here it is done on purpose, once, and what it costs is said as
        # numbers: the start, beside a start with nothing left over, and
        # any stall of the app's own thread during it. Reported, not judged
        # yet (the stall is written down as asked for, with this reason).
        try {
            Set-DisplayScale 100
            Start-Sleep -Seconds 2
            $waited = [Diagnostics.Stopwatch]::StartNew()
            while ($waited.ElapsedMilliseconds -lt 30000 -and @(Get-WebViewOwners).Count) { Start-Sleep -Milliseconds 250 }
            $clean = Start-Dock $dock 'renderer-limit'
            Start-Sleep -Seconds 5
            Stop-Dock $dock $clean.Process
            $left = @(Get-WebViewOwners).Count
            $offset = Get-LogLength
            $again = Start-Dock $dock 'renderer-limit'
            Start-Sleep -Seconds 4
            $stalls = @((Read-LogSince $offset) -split "`n" | ForEach-Object { if ($_ -match "ui stall: the UI thread didn't answer for (\d+) ms") { [int]$Matches[1] } })
            $began = [DateTimeOffset]::new($again.Process.StartTime.ToUniversalTime()).ToUnixTimeSeconds()
            $ended = [math]::Min([DateTimeOffset]::UtcNow.ToUnixTimeSeconds() + 1, $began + 30)
            "$began $ended the dock started again at once after quitting (process $($again.Process.Id)), the restart case: reported as a number, not judged yet" | Add-Content $AskedStalls
            $worst = if ($stalls.Count) { ($stalls | Measure-Object -Maximum).Maximum } else { 0 }
            Note "Restart at once (reported, not judged yet): a start with nothing left over took $($clean.AppMs) ms by the app's clock ($($clean.WallMs) ms by the wall). Quit, and started again at once with $left web view browser process(es) of the last copy still there: $($again.AppMs) ms by the app's clock ($($again.WallMs) ms by the wall). Stalls of the app's own thread during that start: $(if ($stalls.Count) { "$($stalls -join ', ') ms (the longest $worst ms)" } else { 'none over 250 ms' })."
            Stop-Dock $dock $again.Process
        } catch {
            Note "Restart at once: not measured ($($_.Exception.Message))."
        }
        # The first toast. The toast's window is not made at start any
        # more (a web view kept hidden cost about 7 MB that most sessions
        # never use): it is made for the first toast, or ahead of one when
        # an alarm is about to ring. Here no alarm is set. The window
        # must not exist before the first toast is asked for; then the app
        # says how long that toast took to show with its window made for
        # it, and how long the next one took with the window there. The
        # two times are reported, not judged yet.
        $toastRun = $null
        try {
            $waited = [Diagnostics.Stopwatch]::StartNew()
            while ($waited.ElapsedMilliseconds -lt 30000 -and @(Get-WebViewOwners).Count) { Start-Sleep -Milliseconds 250 }
            $offset = Get-LogLength
            $toastRun = Start-Dock $dock 'renderer-limit,toast-cue'
            Start-Sleep -Seconds 6
            $before = Read-LogSince $offset
            if ($before -match 'toast: window made|a web view is asked for label="?toast') {
                $failures.Add("the toast's window was made at start, before any toast was asked for")
            }
            # The app's own lines, each as its time and whether its window
            # had to be made. Always read as a list: one line alone would
            # come back as a string, and its first letter is not a line.
            $shown = {
                @((Read-LogSince $offset) -split "`n" | ForEach-Object {
                    if ($_ -match 'toast: shown ms=(\d+) window_made_for_it=(true|false)') {
                        [pscustomobject]@{ Ms = [int]$Matches[1]; Made = ($Matches[2] -eq 'true'); Line = "$_".Trim() }
                    }
                })
            }
            Send-Bench 'KaleoBench.Toast'
            Wait-Until -TimeoutMs 30000 -What 'the first toast shown' -Condition { @(& $shown).Count -ge 1 } | Out-Null
            $first = @(& $shown)[0]
            Write-Host "      $($first.Line)"
            if (-not $first.Made) { $failures.Add("the first toast did not have its window made for it ($($first.Line))") }
            # The next one, once the first has gone: the window is there.
            Wait-Until -TimeoutMs 30000 -What 'the first toast gone' -Condition { (Read-LogSince $offset) -match 'toast: hidden' } | Out-Null
            Start-Sleep -Seconds 1
            Send-Bench 'KaleoBench.Toast'
            Wait-Until -TimeoutMs 30000 -What 'the second toast shown' -Condition { @(& $shown).Count -ge 2 } | Out-Null
            $second = @(& $shown)[1]
            Write-Host "      $($second.Line)"
            if ($second.Made) { $failures.Add("the second toast had its window made again ($($second.Line))") }
            Note "First toast (reported, not judged yet): with no alarm about to ring, the toast's window was not made at start. The first toast showed $($first.Ms) ms after it was asked for, its window made for it. The next showed $($second.Ms) ms after it was asked for, the window already there."
        } catch {
            Note "First toast: not measured ($($_.Exception.Message))."
            if ($null -ne $toastRun) { @((Read-LogSince $offset) -split "`n" | Where-Object { $_ -match 'toast|bench|notifications' } | Select-Object -Last 30) | ForEach-Object { Write-Host "      $("$_".Trim())" } }
        } finally {
            if ($null -ne $toastRun -and -not $toastRun.Process.HasExited) { try { Stop-Dock $dock $toastRun.Process } catch { Write-Host "  the dock was not stopped: $($_.Exception.Message)" } }
        }
    }
} catch {
    $failures.Add("stopped: $($_.Exception.Message)")
    Note "Stopped: $($_.Exception.Message)"
} finally {
    Stop-LeftDocks
    Set-DisplayScale 100
    if ($script:animationsWere -eq 0) { [void][KaleoCi.Native]::SpiSet(0x1043, 0, [IntPtr]::Zero, 3) }
    if ($Gap) { Remove-Item $calendar -ErrorAction SilentlyContinue }
}

# How many checks each case and thing passed, per scale.
$rows = @($checks | Group-Object Scale, Case, Action | ForEach-Object {
        $ok = @($_.Group | Where-Object { $_.Result -eq 'ok' }).Count
        [pscustomobject]@{
            Scale = "$($_.Group[0].Scale)%"; Case = $_.Group[0].Case; Action = $_.Group[0].Action
            Passed = "$ok of $($_.Count)"; Got = $_.Group[0].Got
        }
    })
$rows | Format-Table -AutoSize -Wrap | Out-String | Write-Host

$judged = $Scales.Count - $unapplied
# Per scale: at rest 1, page alive 8 x 5, mid-way 3, a finger and a pen 5,
# app frozen 5, page hung 2 x 5, page gone 1, after the recycle 1 x 5, the
# button 2. In the gap: at rest 1, alive 5, hung 5. Lowered: at rest 1,
# alive 8 x 5,
# and the start 1; where Explorer is above the dock, the start alone.
$each = if ($Gap) { 11 } elseif ($Lowered) { if ($script:loweredNotJudged) { 1 } else { 42 } } else { 72 }
$verdict = if ($failures.Count) {
    "FAIL: $($failures.Count) of $($checks.Count) checks: $(@($failures | Select-Object -First 12) -join ' | ')"
} elseif ($judged -eq 0) {
    'FAIL: no display scale could be set, so nothing was judged'
} elseif ($checks.Count -ne $each * $judged) {
    "FAIL: $($checks.Count) checks ran, not $($each * $judged)"
} else {
    if ($Lowered -and $script:loweredNotJudged) {
        "PASS: $($checks.Count) check(s): as a program not run as administrator (Windows calls its token not elevated), the dock starts and its web view is made. Not judged here: the pointer over an admin's window, because the Island's window was not made on this runner."
    } else {
    "PASS: $($checks.Count) checks at $judged display scale(s): whatever the mouse did $outside px beside the Island's surface reached the window behind as it was done$(if ($Lowered -and $script:loweredSameLevel) { ', the dock as a program not run as administrator (Windows calls its token not elevated), under a window at the same integrity level' } elseif ($Lowered) { ', the dock as a program not run as administrator, at a lower integrity level than that window' } elseif (-not $Gap) { ', with the page alive, hung, gone and reloaded and the app frozen; so did a finger and a pen, and a click mid-way; a screen reader finds the button' })"
    }
}
Note $verdict
if ($Lowered -and $script:loweredSameLevel -and -not $script:loweredNotJudged) {
    # A line of its own, so the pass above is not read as covering it.
    Note "NOT JUDGED: the pointer over a window at a higher integrity level than the dock (an administrator's window). This run did not test it and says nothing about it: on this runner a token that is not elevated still runs at the same level as the window behind, so nothing separates them. It is tested by hand on a PC with account control on (the PR's how-to-test)."
}

$table = @('| Scale | Case | Thing | Passed | The window behind got |', '|---|---|---|---|---|')
$table += $rows | ForEach-Object { "| $($_.Scale) | $($_.Case) | $($_.Action) | $($_.Passed) | $($_.Got) |" }
if ($env:GITHUB_STEP_SUMMARY) {
    @("### The Island's pointer$(if ($Gap) { ', the gap of a split' } elseif ($Lowered) { ', as a program not run as administrator' })", '', ($table -join "`n"), '', ($summary -join "`n`n"), '') | Out-File -Append $env:GITHUB_STEP_SUMMARY
}
$name = if ($Gap) { 'island-gap' } elseif ($Lowered) { 'island-lowered' } else { 'island-pointer' }
$checks | ConvertTo-Json | Set-Content (Join-Path $OutDir "$name.json")
$summary | Set-Content (Join-Path $OutDir "$name.txt")
if ($verdict.StartsWith('FAIL')) { exit 1 }
