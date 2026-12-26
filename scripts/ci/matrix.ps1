# The dock behaviour matrix (docs/dock-behaviour.md, "The matrix"): each
# scenario runs 20 times in a row on the runner's real desktop, with real
# mouse and keyboard input, and any failure fails the job. Every check reads
# Windows itself (the foreground window, IsIconic, IsHungAppWindow), never
# the dock's idea of it. A flaky pass is a failure: waits here only wait for
# an outcome, and an outcome must then hold, so a late second action shows.
#
# Small test apps are built here with the .NET Framework compiler, one exe
# per app so the dock groups each on its own: ProbeA and ProbeB (one
# window), ProbeTwo (two windows), ProbeFlash (flashes on request),
# ProbeHang (stops answering for 7 s on request), ProbeChurn (a second
# window opens and closes every 400 ms without taking the front) and
# ProbeJump (an AppUserModelID of its own on its window, and a jump list
# task, "Open ProbeB", set with ICustomDestinationList as any app sets one;
# "ProbeJump.exe --unlist" deletes the list again).
param(
    [Parameter(Mandatory)] [string]$Installer,
    [int]$Runs = 20,
    [string[]]$Only = @(),
    # A control for the Windows-key scenarios: 'no-dock' runs them with
    # Kaleo not installed at all, 'taskbar-hidden' the same with Windows'
    # taskbar hidden by this script alone, to see how often Windows opens
    # Start by itself on these injected bursts.
    [ValidateSet('dock', 'no-dock', 'taskbar-hidden')] [string]$Control = 'dock'
)
. $PSScriptRoot/Kaleo.ps1
. $PSScriptRoot/Win32.ps1
Add-Type -Namespace KaleoCi -Name Matrix -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool IsIconic(System.IntPtr hwnd);
[DllImport("user32.dll")] public static extern bool SetWindowPos(System.IntPtr hwnd, System.IntPtr after, int x, int y, int cx, int cy, uint flags);
[DllImport("user32.dll")] public static extern bool PostMessageW(System.IntPtr hwnd, uint msg, System.IntPtr wparam, System.IntPtr lparam);
[DllImport("user32.dll")] public static extern bool IsWindow(System.IntPtr hwnd);
[DllImport("user32.dll")] public static extern bool IsHungAppWindow(System.IntPtr hwnd);
[DllImport("user32.dll")] public static extern System.IntPtr GetForegroundWindow();
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(System.IntPtr hwnd);
[DllImport("user32.dll")] public static extern bool ShowWindow(System.IntPtr hwnd, int cmd);
[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, System.UIntPtr extra);
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(System.IntPtr hwnd, out uint pid);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassNameW(System.IntPtr hwnd, System.Text.StringBuilder name, int max);
[DllImport("user32.dll")] public static extern System.IntPtr SendMessageTimeoutW(System.IntPtr hwnd, uint msg, System.IntPtr w, System.IntPtr l, uint flags, uint timeout, out System.IntPtr result);
'@

# Start is open when its window (a core window of StartMenuExperienceHost)
# is shown and not cloaked: Windows cloaks it while closed. What has the
# keyboard says nothing here: on Windows 11 the search box at the top of
# Start (SearchHost) takes it.
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
namespace KaleoCi {
// Which of the dock's windows answer: its own, and each web view window
// inside it (WebView2's, in the browser process), 300 ms each, and what
// the thread behind each one is doing.
public static class Answers {
    delegate bool EnumProc(IntPtr hwnd, IntPtr data);
    [StructLayout(LayoutKind.Sequential)] struct POINT { public int X, Y; }
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr parent, EnumProc proc, IntPtr data);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr hwnd, StringBuilder name, int max);
    [DllImport("user32.dll")] static extern IntPtr SendMessageTimeoutW(IntPtr hwnd, uint msg, IntPtr w, IntPtr l, uint flags, uint timeout, out IntPtr result);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll")] static extern bool GetCursorPos(out POINT point);
    static string Thread(IntPtr hwnd) {
        uint pid;
        uint tid = GetWindowThreadProcessId(hwnd, out pid);
        try {
            foreach (ProcessThread thread in Process.GetProcessById((int)pid).Threads) {
                if (thread.Id != tid) continue;
                string state = thread.ThreadState == ThreadState.Wait ? "waiting on " + thread.WaitReason : thread.ThreadState.ToString();
                return " (process " + pid + " thread " + tid + ": " + state + ", " + (long)thread.TotalProcessorTime.TotalMilliseconds + " ms CPU)";
            }
        } catch (Exception) {}
        return " (process " + pid + " thread " + tid + ")";
    }
    static string One(IntPtr hwnd) {
        var name = new StringBuilder(64);
        GetClassNameW(hwnd, name, 64);
        IntPtr result;
        bool answered = SendMessageTimeoutW(hwnd, 0, IntPtr.Zero, IntPtr.Zero, 2, 300, out result) != IntPtr.Zero;
        return name + "=" + (answered ? "answers" : "SILENT") + Thread(hwnd);
    }
    public static string Describe(IntPtr top) {
        var lines = new StringBuilder(One(top));
        EnumChildWindows(top, (hwnd, data) => { lines.Append("; ").Append(One(hwnd)); return true; }, IntPtr.Zero);
        return lines.ToString();
    }
    // The threads behind the dock's windows, once each: { process, thread }.
    public static List<uint[]> Threads(IntPtr top) {
        var seen = new List<uint[]>();
        Action<IntPtr> add = hwnd => {
            uint pid;
            uint tid = GetWindowThreadProcessId(hwnd, out pid);
            if (!seen.Exists(known => known[1] == tid)) seen.Add(new[] { pid, tid });
        };
        add(top);
        EnumChildWindows(top, (hwnd, data) => { add(hwnd); return true; }, IntPtr.Zero);
        return seen;
    }
    // Where the pointer really is, on the screen.
    public static int[] Pointer() {
        POINT point;
        GetCursorPos(out point);
        return new[] { point.X, point.Y };
    }
}
public static class StartMenu {
    // EnumWindows leaves out Store apps' core windows (Start's among them)
    // since Windows 8; FindWindowEx by class finds them.
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr parent, IntPtr after, string cls, string title);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr hwnd, int attribute, out int value, int size);
    static string ProcessName(IntPtr hwnd) {
        uint pid;
        GetWindowThreadProcessId(hwnd, out pid);
        try { return Process.GetProcessById((int)pid).ProcessName; } catch (ArgumentException) { return ""; }
    }
    static List<IntPtr> CoreWindows() {
        var found = new List<IntPtr>();
        IntPtr hwnd = IntPtr.Zero;
        while ((hwnd = FindWindowExW(IntPtr.Zero, hwnd, "Windows.UI.Core.CoreWindow", null)) != IntPtr.Zero) found.Add(hwnd);
        return found;
    }
    static int Cloaked(IntPtr hwnd) {
        int cloaked;
        return DwmGetWindowAttribute(hwnd, 14, out cloaked, 4) == 0 ? cloaked : -1;
    }
    // Every shell core window, for a failure's log: process, shown, cloaked.
    public static string Describe() {
        var lines = new StringBuilder();
        foreach (var hwnd in CoreWindows())
            lines.AppendFormat("{0} {1} shown={2} cloaked={3}; ", hwnd, ProcessName(hwnd), IsWindowVisible(hwnd), Cloaked(hwnd));
        return lines.ToString();
    }
    public static bool IsOpen() {
        foreach (var hwnd in CoreWindows())
            if (IsWindowVisible(hwnd) && Cloaked(hwnd) == 0 && ProcessName(hwnd) == "StartMenuExperienceHost") return true;
        return false;
    }
}
}
'@

Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
namespace KaleoCi {
public static class Pixels {
    // In 32-bit BGRA rows, the first and last columns where at least
    // minRows pixels are within tol of the colour on each channel;
    // {-1, -1} if none.
    public static int[] Extent(byte[] bgra, int width, int height, int stride, int r, int g, int b, int tol, int minRows) {
        int first = -1, last = -1;
        for (int x = 0; x < width; x++) {
            int hits = 0;
            for (int y = 0; y < height; y++) {
                int i = y * stride + x * 4;
                if (System.Math.Abs(bgra[i + 2] - r) <= tol && System.Math.Abs(bgra[i + 1] - g) <= tol && System.Math.Abs(bgra[i] - b) <= tol) hits++;
            }
            if (hits >= minRows) { if (first < 0) first = x; last = x; }
        }
        return new[] { first, last };
    }
}
}
'@

$Uia = [Windows.Automation.AutomationElement]
$Tree = [Windows.Automation.TreeScope]
$work = Join-Path ([IO.Path]::GetTempPath()) 'kaleo-matrix'
New-Item -ItemType Directory -Force -Path $work | Out-Null

# --- Test apps -------------------------------------------------------------

$probeSource = @'
using System;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows.Forms;
[assembly: AssemblyTitle("%NAME%")]
[assembly: AssemblyProduct("%NAME%")]
class Quiet : Form {
    protected override bool ShowWithoutActivation { get { return true; } }
}
// What ProbeJump needs to set its jump list the way apps do (shobjidl.h).
[StructLayout(LayoutKind.Sequential, Pack = 4)]
struct PropertyKey {
    public Guid Fmtid; public uint Pid;
    public PropertyKey(Guid fmtid, uint pid) { Fmtid = fmtid; Pid = pid; }
}
[StructLayout(LayoutKind.Sequential)]
struct PropVariant { public ushort Vt; public ushort R1; public ushort R2; public ushort R3; public IntPtr P; public IntPtr P2; }
[ComImport, Guid("886D8EEB-8CF2-4446-8D02-CDBA1DBDCF99"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IPropertyStore {
    void GetCount(out uint count);
    void GetAt(uint index, out PropertyKey key);
    void GetValue(ref PropertyKey key, out PropVariant value);
    void SetValue(ref PropertyKey key, ref PropVariant value);
    void Commit();
}
[ComImport, Guid("000214F9-0000-0000-C000-000000000046"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IShellLinkW {
    void GetPath(IntPtr file, int max, IntPtr data, uint flags);
    void GetIDList(out IntPtr list);
    void SetIDList(IntPtr list);
    void GetDescription(IntPtr name, int max);
    void SetDescription([MarshalAs(UnmanagedType.LPWStr)] string name);
    void GetWorkingDirectory(IntPtr dir, int max);
    void SetWorkingDirectory([MarshalAs(UnmanagedType.LPWStr)] string dir);
    void GetArguments(IntPtr args, int max);
    void SetArguments([MarshalAs(UnmanagedType.LPWStr)] string args);
    void GetHotkey(out ushort key);
    void SetHotkey(ushort key);
    void GetShowCmd(out int cmd);
    void SetShowCmd(int cmd);
    void GetIconLocation(IntPtr path, int max, out int icon);
    void SetIconLocation([MarshalAs(UnmanagedType.LPWStr)] string path, int icon);
    void SetRelativePath([MarshalAs(UnmanagedType.LPWStr)] string path, uint reserved);
    void Resolve(IntPtr hwnd, uint flags);
    void SetPath([MarshalAs(UnmanagedType.LPWStr)] string file);
}
[ComImport, Guid("5632B1A4-E38A-400A-928A-D4CD63230295"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IObjectCollection {
    void GetCount(out uint count);
    void GetAt(uint index, ref Guid riid, [MarshalAs(UnmanagedType.Interface)] out object item);
    void AddObject([MarshalAs(UnmanagedType.Interface)] object item);
    void AddFromArray([MarshalAs(UnmanagedType.Interface)] object items);
    void RemoveObjectAt(uint index);
    void Clear();
}
[ComImport, Guid("6332DEBF-87B5-4670-90C0-5E57B408A49E"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface ICustomDestinationList {
    void SetAppID([MarshalAs(UnmanagedType.LPWStr)] string id);
    void BeginList(out uint slots, ref Guid riid, [MarshalAs(UnmanagedType.Interface)] out object removed);
    void AppendCategory([MarshalAs(UnmanagedType.LPWStr)] string name, [MarshalAs(UnmanagedType.Interface)] object items);
    void AppendKnownCategory(int category);
    void AddUserTasks([MarshalAs(UnmanagedType.Interface)] object items);
    void CommitList();
    void GetRemovedDestinations(ref Guid riid, [MarshalAs(UnmanagedType.Interface)] out object items);
    void DeleteList([MarshalAs(UnmanagedType.LPWStr)] string id);
    void AbortList();
}
[ComImport, Guid("77F10CF0-3DB5-4966-B520-B7C54FD35ED6")] class DestinationList {}
[ComImport, Guid("2D3468C1-36A7-43B6-AC24-D3F02FD9607A")] class ObjectCollection {}
[ComImport, Guid("00021401-0000-0000-C000-000000000046")] class ShellLinkObject {}
static class Jump {
    public const string AppId = "KaleoCi.ProbeJump";
    [DllImport("shell32.dll")]
    static extern int SHGetPropertyStoreForWindow(IntPtr hwnd, ref Guid riid, [MarshalAs(UnmanagedType.Interface)] out IPropertyStore store);
    static void Set(IPropertyStore store, PropertyKey key, string text) {
        PropVariant value = new PropVariant();
        value.Vt = 31; // VT_LPWSTR
        value.P = Marshal.StringToCoTaskMemUni(text);
        try { store.SetValue(ref key, ref value); } finally { Marshal.FreeCoTaskMem(value.P); }
    }
    // The window's AppUserModelID, which is how the dock (and the taskbar)
    // groups it and finds its jump list.
    public static void SetWindowAppId(IntPtr hwnd) {
        Guid riid = new Guid("886D8EEB-8CF2-4446-8D02-CDBA1DBDCF99");
        IPropertyStore store;
        Marshal.ThrowExceptionForHR(SHGetPropertyStoreForWindow(hwnd, ref riid, out store));
        Set(store, new PropertyKey(new Guid("9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3"), 5), AppId);
    }
    // One task, "Open ProbeB", which starts ProbeB.
    public static void List(string target, string argument) {
        ICustomDestinationList list = (ICustomDestinationList)new DestinationList();
        list.SetAppID(AppId);
        uint slots;
        object removed;
        Guid riid = new Guid("92CA9DCD-5622-4BBA-A805-5E9F541BD8C9"); // IObjectArray
        list.BeginList(out slots, ref riid, out removed);
        IShellLinkW link = (IShellLinkW)new ShellLinkObject();
        link.SetPath(target);
        link.SetArguments(argument);
        IPropertyStore store = (IPropertyStore)link;
        Set(store, new PropertyKey(new Guid("F29F85E0-4FF9-1068-AB91-08002B27B3D9"), 2), "Open ProbeB"); // System.Title
        store.Commit();
        IObjectCollection tasks = (IObjectCollection)new ObjectCollection();
        tasks.AddObject(link);
        list.AddUserTasks(tasks);
        list.CommitList();
    }
    public static void Unlist() {
        ICustomDestinationList list = (ICustomDestinationList)new DestinationList();
        list.DeleteList(AppId);
    }
}
static class Probe {
    const string Name = "%NAME%";
    const string Mode = "%MODE%";
    [StructLayout(LayoutKind.Sequential)]
    struct FLASHWINFO { public uint cbSize; public IntPtr hwnd; public uint dwFlags; public uint uCount; public uint dwTimeout; }
    [DllImport("user32.dll")] static extern bool FlashWindowEx(ref FLASHWINFO info);
    static Form Window(string title, int left, int top, bool quiet) {
        Form form = quiet ? new Quiet() : new Form();
        form.Text = title;
        form.Width = 360;
        form.Height = 260;
        form.StartPosition = FormStartPosition.Manual;
        form.Left = left;
        form.Top = top;
        return form;
    }
    [STAThread]
    static void Main(string[] args) {
        if (Mode == "jump" && args.Length > 0 && args[0] == "--unlist") {
            Jump.Unlist();
            return;
        }
        string dir = args.Length > 0 ? args[0] : Path.GetTempPath();
        int left = %LEFT%;
        Form main = Window(Name + " 1", left, 40, false);
        if (Mode == "jump") {
            Jump.SetWindowAppId(main.Handle);
            string probeB = Path.Combine(Path.GetDirectoryName(Application.ExecutablePath), "ProbeB.exe");
            Jump.List(probeB, "\"" + dir + "\"");
        }
        if (Mode == "two") {
            main.Shown += (s, e) => Window(Name + " 2", left + 40, 120, false).Show();
        }
        Form extra = null;
        int tick = 0;
        var timer = new System.Windows.Forms.Timer { Interval = 100 };
        timer.Tick += (s, e) => {
            string trigger = Path.Combine(dir, Name);
            if (Mode == "flash" && File.Exists(trigger + ".flash")) {
                File.Delete(trigger + ".flash");
                var info = new FLASHWINFO();
                info.cbSize = (uint)Marshal.SizeOf(info);
                info.hwnd = main.Handle;
                info.dwFlags = 0x0E; // FLASHW_TRAY | FLASHW_TIMERNOFG
                FlashWindowEx(ref info);
            }
            if (Mode == "hang" && File.Exists(trigger + ".hang")) {
                File.Delete(trigger + ".hang");
                // Hung (no messages pumped) until the test takes the hold
                // away, so its checks never race a fixed hang; 30 s at most.
                var hung = System.Diagnostics.Stopwatch.StartNew();
                while (File.Exists(trigger + ".hold") && hung.ElapsedMilliseconds < 30000) Thread.Sleep(50);
            }
            if (Mode == "churn" && ++tick % 4 == 0) {
                if (extra == null) { extra = Window(Name + " extra", left + 40, 120, true); extra.Show(); }
                else { extra.Close(); extra = null; }
            }
        };
        timer.Start();
        Application.Run(main);
    }
}
'@

$csc = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
# Each test app has a plain icon of its own colour, so a check can find on
# screen where the dock draws it: UI Automation gives a slot's place at
# rest, not where a transform (magnify, a drag) draws it.
$probes = [ordered]@{
    ProbeA = @{ Mode = 'one'; Left = 20; Colour = @(230, 50, 50) }
    ProbeB = @{ Mode = 'one'; Left = 220; Colour = @(40, 170, 70) }
    ProbeTwo = @{ Mode = 'two'; Left = 420; Colour = @(200, 50, 200) }
    ProbeFlash = @{ Mode = 'flash'; Left = 620; Colour = @(240, 180, 20) }
    ProbeHang = @{ Mode = 'hang'; Left = 300; Colour = @(50, 100, 230) }
    ProbeChurn = @{ Mode = 'churn'; Left = 500; Colour = @(30, 190, 200) }
    ProbeJump = @{ Mode = 'jump'; Left = 120; Colour = @(150, 90, 40) }
}

# A 48 px icon of one colour: one 32-bit image, opaque.
function New-ProbeIcon([string]$Path, [int[]]$Rgb) {
    $size = 48
    $pixels = $size * $size * 4
    $mask = 8 * $size # 48 bits a row, padded to 4 bytes
    $stream = New-Object IO.MemoryStream
    $out = New-Object IO.BinaryWriter $stream
    $out.Write([uint16]0); $out.Write([uint16]1); $out.Write([uint16]1)
    $out.Write([byte]$size); $out.Write([byte]$size); $out.Write([byte]0); $out.Write([byte]0)
    $out.Write([uint16]1); $out.Write([uint16]32); $out.Write([uint32](40 + $pixels + $mask)); $out.Write([uint32]22)
    $out.Write([uint32]40); $out.Write([int32]$size); $out.Write([int32]($size * 2)); $out.Write([uint16]1); $out.Write([uint16]32)
    $out.Write([uint32]0); $out.Write([uint32]($pixels + $mask)); $out.Write([int32]0); $out.Write([int32]0); $out.Write([uint32]0); $out.Write([uint32]0)
    $pixel = [byte[]]@($Rgb[2], $Rgb[1], $Rgb[0], 255)
    for ($i = 0; $i -lt $size * $size; $i++) { $out.Write($pixel) }
    $out.Write((New-Object byte[] $mask))
    $out.Flush()
    [IO.File]::WriteAllBytes($Path, $stream.ToArray())
}
foreach ($name in $probes.Keys) {
    $source = Join-Path $work "$name.cs"
    $exe = Join-Path $work "$name.exe"
    $text = $probeSource.Replace('%NAME%', $name).Replace('%MODE%', $probes[$name].Mode).Replace('%LEFT%', [string]$probes[$name].Left)
    Set-Content -Path $source -Value $text
    $icon = Join-Path $work "$name.ico"
    New-ProbeIcon $icon $probes[$name].Colour
    & $csc /nologo /target:winexe "/out:$exe" "/win32icon:$icon" /r:System.Windows.Forms.dll $source | Out-Host
    if (-not (Test-Path $exe)) { throw "could not build $name" }
    $probes[$name].Exe = $exe
}

# --- Reading Windows -------------------------------------------------------

function Get-Front { [KaleoCi.Matrix]::GetForegroundWindow() }
function Get-DockHwnd { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock') }
function Get-PreviewHwnd { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock previews') }
function Get-Window([string]$Title) { [KaleoCi.Native]::FindWindowW([NullString]::Value, $Title) }
function Test-Iconic([IntPtr]$Hwnd) { [KaleoCi.Matrix]::IsIconic($Hwnd) }
function Test-InFront([IntPtr]$Hwnd) { (Get-Front) -eq $Hwnd -and -not (Test-Iconic $Hwnd) }
function Test-PreviewsShown {
    $p = Get-PreviewHwnd
    return $p -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($p)
}

function Get-WindowClass([IntPtr]$Hwnd) {
    $name = New-Object System.Text.StringBuilder 256
    [void][KaleoCi.Matrix]::GetClassNameW($Hwnd, $name, 256)
    return $name.ToString()
}

function Get-ProcessName([IntPtr]$Hwnd) {
    $id = [uint32]0
    [void][KaleoCi.Matrix]::GetWindowThreadProcessId($Hwnd, [ref]$id)
    $p = Get-Process -Id $id -ErrorAction SilentlyContinue
    return $(if ($p) { $p.ProcessName } else { '' })
}

function Describe([IntPtr]$Hwnd) {
    if ($Hwnd -eq [IntPtr]::Zero) { return 'nothing' }
    return "$Hwnd ($(Get-ProcessName $Hwnd), $(Get-WindowClass $Hwnd))"
}

# Whether the dock's window answers a message within 300 ms.
function Test-DockAnswers {
    $result = [IntPtr]::Zero
    return [KaleoCi.Matrix]::SendMessageTimeoutW((Get-DockHwnd), 0, [IntPtr]::Zero, [IntPtr]::Zero, 2, 300, [ref]$result) -ne [IntPtr]::Zero # WM_NULL, SMTO_ABORTIFHUNG
}

# Waits until $Condition is true, then requires it to stay true for
# $HoldMs, so a late extra action (a second minimise, a stray restore)
# fails the check instead of passing it.
function Wait-Stable([scriptblock]$Condition, [string]$What, [int]$TimeoutMs = 4000, [int]$HoldMs = 400) {
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $since = $null
    while ($sw.ElapsedMilliseconds -lt $TimeoutMs + $HoldMs) {
        if (& $Condition) {
            if ($null -eq $since) { $since = $sw.ElapsedMilliseconds }
            if ($sw.ElapsedMilliseconds - $since -ge $HoldMs) { return }
        } else {
            $since = $null
        }
        Start-Sleep -Milliseconds 25
    }
    throw "not true and steady: $What (in front: $(Describe (Get-Front)))"
}

function Expect([bool]$Condition, [string]$What) { if (-not $Condition) { throw $What } }

# A case this machine can't say anything about. It is no pass: the last line
# names it, with who judges it and where.
$script:notJudged = [System.Collections.Generic.List[string]]::new()
function Write-NotJudged([string]$What) {
    Write-Host "  NOT JUDGED $What"
    $script:notJudged.Add($What)
}

# --- Acting like a person --------------------------------------------------

# Brings a window to the front the way Alt+Tab does, to set a scenario up.
# The script sends an input of its own first (a mouse move of nothing), so
# Windows lets it choose the foreground.
function Set-Front([IntPtr]$Hwnd) {
    if (Test-Iconic $Hwnd) { [void][KaleoCi.Matrix]::ShowWindow($Hwnd, 9) } # SW_RESTORE
    [KaleoCi.Native]::mouse_event(0x0001, 0, 0, 0, [UIntPtr]::Zero)
    [void][KaleoCi.Matrix]::SetForegroundWindow($Hwnd)
    Wait-Stable { Test-InFront $Hwnd } "set up: $Hwnd in front" 3000 100
}

function Send-Keys([byte[]]$Keys) {
    $extended = { param($key) if ($key -eq 0x5B -or ($key -ge 0x25 -and $key -le 0x28)) { 1 } else { 0 } }
    foreach ($key in $Keys) { [KaleoCi.Matrix]::keybd_event($key, 0, (& $extended $key), [UIntPtr]::Zero) }
    # A copy: Reverse turns the caller's own array round, and its next press with it.
    $up = [byte[]]$Keys.Clone()
    [array]::Reverse($up)
    foreach ($key in $up) { [KaleoCi.Matrix]::keybd_event($key, 0, ((& $extended $key) -bor 2), [UIntPtr]::Zero) }
}

function Get-DockButtons {
    $hwnd = Get-DockHwnd
    if ($hwnd -eq [IntPtr]::Zero) { return @() }
    $button = New-Object Windows.Automation.PropertyCondition($Uia::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
    return @($Uia::FromHandle($hwnd).FindAll($Tree::Descendants, $button) | Where-Object { $_.Current.Name -ne '' })
}

function Find-Button([string]$Pattern) {
    Get-DockButtons | Where-Object { $_.Current.Name -match $Pattern } | Select-Object -First 1
}

function Wait-Button([string]$Pattern, [int]$TimeoutMs = 10000) {
    $script:found = $null
    try {
        Wait-Until -TimeoutMs $TimeoutMs -What "dock button $Pattern" -Condition {
            $script:found = Find-Button $Pattern
            $null -ne $script:found
        } | Out-Null
    } catch {
        throw "no dock button like '$Pattern' (dock: $((Get-DockButtons | ForEach-Object { $_.Current.Name }) -join ' | '))"
    }
    return $script:found
}

# Where a button is with the pointer away from the dock and the icons at
# rest (magnify moves them while the pointer is on the dock).
function Get-RestCentre([string]$Pattern) {
    Move-Pointer 0 0
    $last = $null
    $seen = New-Object Collections.Generic.List[string]
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt 3000) {
        $button = Wait-Button $Pattern
        $r = $button.Current.BoundingRectangle
        $now = "$([int]$r.X),$([int]$r.Y),$([int]$r.Width)"
        if ($now -eq $last) { return [pscustomobject]@{ X = [int]($r.X + $r.Width / 2); Y = [int]($r.Y + $r.Height / 2) } }
        $seen.Add("$now '$($button.Current.Name)'")
        $last = $now
        Start-Sleep -Milliseconds 60
    }
    throw "the dock button '$Pattern' never came to rest (last seen: $(($seen | Select-Object -Last 6) -join '; '))"
}

# Points at a spot and presses there: $Count clicks, $GapMs apart, with
# Ctrl or Shift held if asked. The pointer arrives as a mouse's does.
function Click-At($At, [int]$Count = 1, [int]$GapMs = 0, [byte[]]$Hold = @(), [switch]$Right) {
    Move-Pointer $At.X $At.Y
    foreach ($key in $Hold) { [KaleoCi.Matrix]::keybd_event($key, 0, 0, [UIntPtr]::Zero) }
    try {
        $down, $up = if ($Right) { 0x0008, 0x0010 } else { 0x0002, 0x0004 }
        for ($i = 0; $i -lt $Count; $i++) {
            if ($i -gt 0) { Start-Sleep -Milliseconds $GapMs }
            [KaleoCi.Native]::mouse_event($down, 0, 0, 0, [UIntPtr]::Zero)
            [KaleoCi.Native]::mouse_event($up, 0, 0, 0, [UIntPtr]::Zero)
        }
    } finally {
        foreach ($key in $Hold) { [KaleoCi.Matrix]::keybd_event($key, 0, 2, [UIntPtr]::Zero) }
    }
}

function Click-App([string]$Name, [int]$Count = 1, [int]$GapMs = 0, [byte[]]$Hold = @()) {
    Click-At (Get-RestCentre "^$Name, ") -Count $Count -GapMs $GapMs -Hold $Hold
}

# --- Test apps on and off --------------------------------------------------

function Start-Probe([string]$Name) {
    $p = Start-Process -FilePath $probes[$Name].Exe -ArgumentList "`"$work`"" -PassThru
    Wait-Until -TimeoutMs 10000 -What "$Name window" -Condition { (Get-Window "$Name 1") -ne [IntPtr]::Zero } | Out-Null
    if ($probes[$Name].Mode -eq 'two') {
        Wait-Until -TimeoutMs 10000 -What "$Name second window" -Condition { (Get-Window "$Name 2") -ne [IntPtr]::Zero } | Out-Null
    }
    if ($Control -eq 'dock') { [void](Wait-Button "^$Name, ") }
    return $p
}

function Stop-Probes {
    foreach ($name in $probes.Keys) { Get-Process $name -ErrorAction SilentlyContinue | Stop-Process -Force }
    Get-ChildItem $work -Include '*.flash', '*.hang', '*.hold' -Recurse -ErrorAction SilentlyContinue | Remove-Item -Force
    Wait-Until -TimeoutMs 8000 -What 'test apps gone from the dock' -Condition {
        $null -eq (Get-DockButtons | Where-Object { $_.Current.Name -match '^Probe' } | Select-Object -First 1)
    } | Out-Null
}

# --- Scenarios -------------------------------------------------------------

# Each gets the run number and throws on the first thing that is wrong.
$scenarios = [ordered]@{}

$scenarios['click-toggle'] = @{
    Apps = @('ProbeB', 'ProbeA')
    Run = {
        param($n)
        $a = Get-Window 'ProbeA 1'
        Set-Front $a
        Click-App 'ProbeA'
        Wait-Stable { Test-Iconic $a } 'ProbeA minimised by the click'
        Expect ((Get-Front) -ne (Get-DockHwnd)) "the dock took the front after minimising (in front: $(Describe (Get-Front)))"
        Click-App 'ProbeA'
        Wait-Stable { Test-InFront $a } 'ProbeA back in front after the second click'
    }
}

$scenarios['fast-clicks'] = @{
    Apps = @('ProbeA')
    Run = {
        param($n)
        $a = Get-Window 'ProbeA 1'
        Set-Front $a
        $count = 2 + ($n % 4)
        $gap = 120 + 40 * ($n % 4) # 120 to 240 ms, all under 300
        Click-App 'ProbeA' -Count $count -GapMs $gap
        if ($count % 2 -eq 1) { Wait-Stable { Test-Iconic $a } "$count clicks $gap ms apart leave ProbeA minimised" 4000 800 }
        else { Wait-Stable { Test-InFront $a } "$count clicks $gap ms apart leave ProbeA in front" 4000 800 }
    }
}

$scenarios['click-during-animation'] = @{
    Apps = @('ProbeA')
    Run = {
        param($n)
        $a = Get-Window 'ProbeA 1'
        Set-Front $a
        $at = Get-RestCentre '^ProbeA, '
        # Minimise, and click again while it is still animating down.
        Click-At $at
        Start-Sleep -Milliseconds (40 + 10 * ($n % 5))
        Click-At $at
        Wait-Stable { Test-InFront $a } 'a click during the minimise brings ProbeA back' 4000 600
        # Minimise, wait for it, restore, and click again while it animates up.
        Click-At $at
        Wait-Stable { Test-Iconic $a } 'ProbeA minimised' 4000 100
        Click-At $at
        Start-Sleep -Milliseconds (40 + 10 * ($n % 5))
        Click-At $at
        Wait-Stable { Test-Iconic $a } 'a click during the restore minimises ProbeA again' 4000 600
    }
}

$scenarios['next-app'] = @{
    Apps = @('ProbeA', 'ProbeB')
    Run = {
        param($n)
        $a = Get-Window 'ProbeA 1'
        $b = Get-Window 'ProbeB 1'
        Set-Front $b
        Set-Front $a
        Click-App 'ProbeA'
        Wait-Stable { Test-Iconic $a } 'ProbeA minimised'
        # Windows hands the front to the next window, never to the dock.
        Wait-Stable { Test-InFront $b } "Windows brings ProbeB forward after ProbeA (dock $(Get-DockHwnd))"
        # The first click on B minimises it: it is in front.
        Click-App 'ProbeB'
        Wait-Stable { Test-Iconic $b } 'the first click on ProbeB minimises it'
        Set-Front $a
    }
}

$scenarios['several-windows'] = @{
    Apps = @('ProbeTwo')
    Run = {
        param($n)
        $one = Get-Window 'ProbeTwo 1'
        $two = Get-Window 'ProbeTwo 2'
        Set-Front $two
        Set-Front $one
        $at = Get-RestCentre '^ProbeTwo, 2 windows'
        Click-At $at
        Wait-Stable { Test-PreviewsShown } 'a click on an app with 2 windows shows its previews' 3000 300
        Click-At $at
        Wait-Stable { -not (Test-PreviewsShown) } 'a second click closes them' 3000 300
        Expect (Test-InFront $one) 'opening and closing the previews leaves the window in front'
        Click-At $at -Hold ([byte[]](0x11))
        Wait-Stable { Test-InFront $two } 'Ctrl+click brings the next window forward'
        Click-At $at -Hold ([byte[]](0x11))
        Wait-Stable { Test-InFront $one } 'Ctrl+click again wraps round to the first'
        Move-Pointer 0 0
        Wait-Stable { -not (Test-PreviewsShown) } 'no previews left open' 3000 100
    }
}

# The previews' tiles and close buttons, to UI Automation: buttons named
# "Show <title>" and "Close <title>" in the popups' window.
function Get-PreviewButtons {
    $p = Get-PreviewHwnd
    if ($p -eq [IntPtr]::Zero) { return @() }
    $button = New-Object Windows.Automation.PropertyCondition($Uia::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
    return @($Uia::FromHandle($p).FindAll($Tree::Descendants, $button) | Where-Object { $_.Current.Name -ne '' })
}

function Wait-PreviewButton([string]$Pattern, [int]$TimeoutMs = 3000) {
    $script:found = $null
    try {
        Wait-Until -TimeoutMs $TimeoutMs -What "previews button $Pattern" -Condition {
            $script:found = Get-PreviewButtons | Where-Object { $_.Current.Name -match $Pattern } | Select-Object -First 1
            $null -ne $script:found
        } | Out-Null
    } catch {
        throw "no previews button like '$Pattern' (previews: $((Get-PreviewButtons | ForEach-Object { $_.Current.Name }) -join ' | '))"
    }
    return $script:found
}

function Get-ElementCentre($Element) {
    $r = $Element.Current.BoundingRectangle
    return [pscustomobject]@{ X = [int]($r.X + $r.Width / 2); Y = [int]($r.Y + $r.Height / 2) }
}

# Peek's surface (kaleo_core::win::peek): the wallpaper and the other
# windows faded under the peeked one, while it exists.
function Get-PeekHwnd { [KaleoCi.Native]::FindWindowW('KaleoPeek', [NullString]::Value) }
# The lens: the peeked window's own thumbnail, above the surface.
function Get-PeekLensHwnd { [KaleoCi.Native]::FindWindowW('KaleoPeekWindow', [NullString]::Value) }
function Test-PeekShown {
    $p = Get-PeekHwnd
    return $p -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($p)
}

$scenarios['preview-close'] = @{
    Apps = @('ProbeTwo')
    Run = {
        param($n)
        # Each run closes a window: the app starts again with both.
        if ((Get-Window 'ProbeTwo 2') -eq [IntPtr]::Zero) {
            Stop-Probes
            [void](Start-Probe 'ProbeTwo')
        }
        $one = Get-Window 'ProbeTwo 1'
        $two = Get-Window 'ProbeTwo 2'
        $pids = @(Get-Process ProbeTwo | ForEach-Object { $_.Id })
        Set-Front $two
        Set-Front $one
        Click-At (Get-RestCentre '^ProbeTwo, 2 windows')
        Wait-Stable { Test-PreviewsShown } 'a click on an app with 2 windows shows its previews' 3000 300
        # Onto the tile: its close button shows (hover), then a click on it.
        $tile = Get-ElementCentre (Wait-PreviewButton '^Show ProbeTwo 2$')
        Move-Pointer $tile.X $tile.Y
        Start-Sleep -Milliseconds 200
        Click-At (Get-ElementCentre (Wait-PreviewButton '^Close ProbeTwo 2$'))
        Wait-Stable { -not [KaleoCi.Matrix]::IsWindow($two) } 'the close button closes ProbeTwo 2 (WM_CLOSE)' 3000 200
        Expect ([KaleoCi.Matrix]::IsWindow($one)) 'ProbeTwo 1 is still open'
        $left = @(Get-Process ProbeTwo -ErrorAction SilentlyContinue | ForEach-Object { $_.Id })
        Expect ($left.Count -eq $pids.Count -and $left[0] -eq $pids[0]) "ProbeTwo still runs ($($pids -join ',') before, $($left -join ',') after)"
        # Held longer than the previews' 250 ms close: the card shrinking
        # from under the still pointer must not close it.
        Wait-Stable {
            $names = @(Get-PreviewButtons | ForEach-Object { $_.Current.Name } | Where-Object { $_ -match '^Show ' })
            $names.Count -eq 1 -and $names[0] -eq 'Show ProbeTwo 1'
        } "only ProbeTwo 1's tile is left (previews: $((Get-PreviewButtons | ForEach-Object { $_.Current.Name }) -join ' | '))" 3000 600
        Move-Pointer 0 0
        Wait-Stable { -not (Test-PreviewsShown) } 'the previews close once the pointer leaves' 3000 100
    }
}

$scenarios['peek'] = @{
    Apps = @('ProbeTwo')
    Run = {
        param($n)
        $one = Get-Window 'ProbeTwo 1'
        $two = Get-Window 'ProbeTwo 2'
        Set-Front $two
        Set-Front $one
        Click-At (Get-RestCentre '^ProbeTwo, 2 windows')
        Wait-Stable { Test-PreviewsShown } 'a click on an app with 2 windows shows its previews' 3000 300
        $front = Get-Front
        $since = Get-LogLength
        $tile = Get-ElementCentre (Wait-PreviewButton '^Show ProbeTwo 1$')
        Move-Pointer $tile.X $tile.Y
        Start-Sleep -Milliseconds 800
        Expect (Test-PeekShown) "resting 800 ms on a tile shows Peek (Peek window $(Get-PeekHwnd))"
        $peek = Get-PeekHwnd
        $ex = [KaleoCi.Native]::GetWindowLongW($peek, -20) # GWL_EXSTYLE
        Expect (($ex -band 0x8) -ne 0) ('Peek is topmost (ex style 0x{0:X8})' -f $ex)
        Expect (($ex -band 0x20) -ne 0 -and ($ex -band 0x80000) -ne 0) ('Peek is click-through: TRANSPARENT and LAYERED (ex style 0x{0:X8})' -f $ex)
        Expect (($ex -band 0x08000000) -ne 0) ('Peek never activates: NOACTIVATE (ex style 0x{0:X8})' -f $ex)
        Expect ((Get-Front) -eq $front) "Peek leaves the window in front as it was (was $(Describe $front), now $(Describe (Get-Front)))"
        Expect (-not (Test-Iconic $one) -and -not (Test-Iconic $two)) 'Peek changes neither window'
        Expect (Test-PreviewsShown) 'the previews stay on screen over Peek'
        Expect ((Get-PeekLensHwnd) -ne [IntPtr]::Zero) "the peeked window shows in Peek's lens (lens window $(Get-PeekLensHwnd))"
        Wait-Until -TimeoutMs 1000 -What 'the log line previews: peek on' -Condition { (Read-LogSince $since) -match 'previews: peek on' } | Out-Null
        $off = Get-LogLength
        Move-Pointer 0 0
        Wait-Until -TimeoutMs 300 -What 'Peek hidden or gone within 300 ms of the pointer leaving' -Condition { -not (Test-PeekShown) } | Out-Null
        Wait-Until -TimeoutMs 1000 -What 'the log line previews: peek off' -Condition { (Read-LogSince $off) -match 'previews: peek off' } | Out-Null
        Wait-Stable { -not (Test-PreviewsShown) -and -not (Test-PeekShown) } 'the previews close and Peek stays gone' 3000 200
        # Its windows are destroyed, not kept hidden: their thumbnails go with them.
        Wait-Stable { (Get-PeekHwnd) -eq [IntPtr]::Zero -and (Get-PeekLensHwnd) -eq [IntPtr]::Zero } "Peek's surface and lens are destroyed once it ends" 1000 200
        Expect ((Get-Front) -eq $front) "the window in front is unchanged after Peek (now $(Describe (Get-Front)))"
    }
}

$scenarios['windows-churn'] = @{
    Apps = @('ProbeChurn')
    Run = {
        param($n)
        $main = Get-Window 'ProbeChurn 1'
        Set-Front $main
        $before = @(Get-Process ProbeChurn).Count
        # Clicks land as the second window comes and goes (it lives 400 ms).
        $at = Get-RestCentre '^ProbeChurn, '
        for ($i = 0; $i -lt 4; $i++) { Click-At $at; Start-Sleep -Milliseconds (150 + 70 * $i) }
        Click-At $at
        Move-Pointer 0 0
        Start-Sleep -Milliseconds 600
        Expect (Test-DockAnswers) 'the dock answers while windows come and go'
        Expect (@(Get-Process ProbeChurn).Count -eq $before) 'clicks never start another copy'
        Expect ($null -ne (Find-Button '^ProbeChurn, ')) 'the app stays in the dock'
        Expect ((Get-Front) -ne (Get-DockHwnd)) "the dock never takes the front (in front: $(Describe (Get-Front)))"
        Close-PreviewsAndMenus
    }
}

$scenarios['shortcut-then-mouse'] = @{
    Apps = @('ProbeA')
    Run = {
        param($n)
        $a = Get-Window 'ProbeA 1'
        Set-Front $a
        Send-Keys $script:shortcut
        Wait-Stable { (Get-Front) -eq (Get-DockHwnd) } 'the shortcut brings the dock forward' 3000 100
        $script:focused = $null
        Wait-Until -TimeoutMs 2000 -What 'focus on ProbeA in the dock' -Condition {
            $script:focused = [Windows.Automation.AutomationElement]::FocusedElement
            $null -ne $script:focused -and $script:focused.Current.Name -match '^ProbeA, '
        } | Out-Null
        if ($n % 2 -eq 0) {
            # Esc gives the keyboard back; the app is in front again, so a
            # click minimises it.
            Send-Keys ([byte[]](0x1B))
            Wait-Stable { Test-InFront $a } 'Esc gives the keyboard back to ProbeA' 3000 200
            Click-App 'ProbeA'
            Wait-Stable { Test-Iconic $a } 'a click after Esc minimises ProbeA'
        } else {
            # The dock has the keyboard, so ProbeA is not in front: a click
            # brings it forward and never minimises it.
            Click-App 'ProbeA'
            Wait-Stable { Test-InFront $a } 'a click after the shortcut brings ProbeA forward'
        }
    }
}

# The taskbar's shortcuts, taken over for the dock while it stands in for
# the taskbar. They act only once the dock has taken the taskbar's place.
function Wait-ShortcutsTaken {
    Wait-Until -TimeoutMs 10000 -What 'the dock taking the taskbar shortcuts' -Condition {
        (Read-LogSince 0) -match 'shortcuts: Win\+1 to Win\+0, Win\+T and Win\+B act on the dock'
    } | Out-Null
}

# The dock's apps in slot order (Win+1 is the first), Start and Search left
# out, as the dock counts them (keysTo.ts, apps' slots): an app's own name
# always has its state after a comma, so only those two buttons are named
# exactly 'Start' or 'Search'.
function Get-AppSlots {
    $hwnd = Get-DockHwnd
    if ($hwnd -eq [IntPtr]::Zero) { return @() }
    $named = New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, 'Apps')
    $isList = New-Object Windows.Automation.PropertyCondition($Uia::ControlTypeProperty, [Windows.Automation.ControlType]::List)
    $list = $Uia::FromHandle($hwnd).FindFirst($Tree::Descendants, (New-Object Windows.Automation.AndCondition($named, $isList)))
    if ($null -eq $list) { return @() }
    $button = New-Object Windows.Automation.PropertyCondition($Uia::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
    return @($list.FindAll($Tree::Descendants, $button) | Where-Object { $_.Current.Name -ne 'Start' -and $_.Current.Name -ne 'Search' } | ForEach-Object { Get-AppName $_ })
}

function Get-Slot([string]$Name) {
    $slots = @(Get-AppSlots)
    $slot = [array]::IndexOf($slots, $Name) + 1
    Expect ($slot -ge 1 -and $slot -le 10) "$Name in the dock's first ten slots ($($slots -join ', '))"
    return $slot
}

# Win+number for a slot (Win+0 is the tenth), then: the outcome holds,
# Start stayed shut, and the dock logged the press for that slot.
function Press-WinSlot([int]$Slot, [string]$What, [scriptblock]$Outcome) {
    $digit = $Slot % 10
    $since = Get-LogLength
    Send-Keys ([byte[]](0x5B, (0x30 + $digit)))
    Wait-Stable $Outcome "Win+$digit $What"
    Expect-StartShut "Win+$digit"
    Wait-Until -TimeoutMs 3000 -What "the dock logging Win+$digit for slot $Slot" -Condition {
        (Read-LogSince $since) -match "shortcuts: Win\+N slot=$Slot\b"
    } | Out-Null
}

function Wait-Focused([string]$Name, [string]$What) {
    $script:focused = $null
    try {
        Wait-Until -TimeoutMs 2000 -What $What -Condition {
            $script:focused = [Windows.Automation.AutomationElement]::FocusedElement
            $null -ne $script:focused -and $script:focused.Current.Name -match "^$([regex]::Escape($Name)), "
        } | Out-Null
    } catch {
        $on = if ($script:focused) { $script:focused.Current.Name } else { 'nothing' }
        throw "$What (focus is on $on)"
    }
}

$scenarios['win-number'] = @{
    Apps = @('ProbeA', 'ProbeB')
    Setup = { Wait-ShortcutsTaken }
    Run = {
        param($n)
        $a = Get-Window 'ProbeA 1'
        $b = Get-Window 'ProbeB 1'
        $slotA = Get-Slot 'ProbeA'
        $slotB = Get-Slot 'ProbeB'
        Set-Front $a
        Set-Front $b
        Press-WinSlot $slotA 'brings ProbeA to the front' { Test-InFront $a }
        Press-WinSlot $slotB 'brings ProbeB to the front' { Test-InFront $b }
        Press-WinSlot $slotB 'again minimises ProbeB, in front with one window' { Test-Iconic $b }
        Expect ((Get-Front) -ne (Get-DockHwnd)) "the dock took the front after minimising (in front: $(Describe (Get-Front)))"
    }
}

$scenarios['win-t'] = @{
    Apps = @('ProbeA', 'ProbeB')
    Setup = { Wait-ShortcutsTaken }
    Run = {
        param($n)
        $a = Get-Window 'ProbeA 1'
        Set-Front $a
        $slots = @(Get-AppSlots)
        Expect ($slots.Count -ge 2) "two apps or more in the dock ($($slots -join ', '))"
        $since = Get-LogLength
        Send-Keys ([byte[]](0x5B, 0x54))
        Wait-Stable { (Get-Front) -eq (Get-DockHwnd) } 'Win+T brings the dock forward' 3000 100
        Wait-Focused $slots[0] "Win+T puts focus on the first app ($($slots[0]))"
        if (-not [KaleoCi.FrontKeys]::Start()) { Write-Host 'note: the front key watcher could not start' }
        Send-Keys ([byte[]](0x5B, 0x54))
        Wait-Focused $slots[1] "Win+T again moves focus to the second app ($($slots[1]))"
        [KaleoCi.FrontKeys]::Stop()
        Expect-StartShut 'Win+T'
        Expect ((Get-Front) -eq (Get-DockHwnd)) "the dock keeps the keyboard (in front: $(Describe (Get-Front)))"
        Wait-Until -TimeoutMs 3000 -What 'the dock logging Win+T' -Condition { (Read-LogSince $since) -match 'shortcuts: Win\+T' } | Out-Null
        Send-Keys ([byte[]](0x1B))
        Wait-Stable { Test-InFront $a } 'Esc gives the keyboard back to ProbeA' 3000 200
    }
}

# Win+T twice with nothing else hooking the keyboard: win-t starts a key
# watcher (another program's low-level hook, in front of ours) before its
# second press, which a PC with nothing else running does not have. Burst
# (0) and a person's pace (40 ms between key events). If the second press
# fails, the message says how many Win+T the dock logged: one means its
# hook never saw the second, two that it saw it and the page did not act.
function Invoke-WinTBare([int]$GapMs) {
    $a = Get-Window 'ProbeA 1'
    Set-Front $a
    $slots = @(Get-AppSlots)
    Expect ($slots.Count -ge 2) "two apps or more in the dock ($($slots -join ', '))"
    $since = Get-LogLength
    Send-KeysPaced ([byte[]](0x5B, 0x54)) $GapMs
    Wait-Stable { (Get-Front) -eq (Get-DockHwnd) } 'Win+T brings the dock forward' 3000 100
    Wait-Focused $slots[0] "Win+T puts focus on the first app ($($slots[0]))"
    Expect-StartShut 'the first Win+T'
    Send-KeysPaced ([byte[]](0x5B, 0x54)) $GapMs
    try {
        Wait-Focused $slots[1] "Win+T again moves focus to the second app ($($slots[1]))"
    } catch {
        Start-Sleep -Milliseconds 500
        $logged = ([regex]::Matches((Read-LogSince $since), 'shortcuts: Win\+T')).Count
        throw "$($_.Exception.Message); the dock logged Win+T $logged time(s) for the two presses"
    }
    Expect-StartShut 'the second Win+T'
    Expect ((Get-Front) -eq (Get-DockHwnd)) "the dock keeps the keyboard (in front: $(Describe (Get-Front)))"
    Send-Keys ([byte[]](0x1B))
    Wait-Stable { Test-InFront $a } 'Esc gives the keyboard back to ProbeA' 3000 200
}
$scenarios['win-t-bare'] = @{
    Apps = @('ProbeA', 'ProbeB')
    Setup = { Wait-ShortcutsTaken }
    Run = { param($n) Invoke-WinTBare 0 }
}
$scenarios['win-t-bare-paced'] = @{
    Apps = @('ProbeA', 'ProbeB')
    Setup = { Wait-ShortcutsTaken }
    Run = { param($n) Invoke-WinTBare 40 }
}

# Win+N (the app's number) and Win+T while one of our own windows has the
# keyboard: the dock's menu, then the Control Center. Burst and paced; Start
# never opens, Win+N brings the app forward and Win+T puts the keyboard on
# the dock's first app.
function Open-OurKeyboardWindow([string]$Which) {
    if ($Which -eq 'menu') {
        $at = Get-DockEmptyPoint
        [void](Open-ContextMenu $at.X $at.Y)
        $hwnd = Get-MenuWindow
    } else {
        $tile = Wait-Button '^(Ethernet|Wi-Fi)'
        $r = $tile.Current.BoundingRectangle
        Send-Click ([int]($r.X + $r.Width / 2)) ([int]($r.Y + $r.Height / 2))
        Wait-Until -TimeoutMs 5000 -What 'the Control Center' -Condition { Test-PanelShown } | Out-Null
        $hwnd = Get-PanelHwnd
    }
    Wait-Stable { (Get-Front) -eq $hwnd } "the $Which has the keyboard" 3000 100
}
$scenarios['win-keys-from-ours'] = @{
    Apps = @('ProbeA', 'ProbeB')
    Setup = { Wait-ShortcutsTaken }
    Run = {
        param($n)
        $a = Get-Window 'ProbeA 1'
        $b = Get-Window 'ProbeB 1'
        $digit = (Get-Slot 'ProbeA') % 10
        $first = @(Get-AppSlots)[0]
        foreach ($which in 'menu', 'panel') {
            foreach ($gap in 0, 40) {
                $pace = if ($gap) { 'paced' } else { 'burst' }
                Set-Front $b
                Open-OurKeyboardWindow $which
                Send-KeysPaced ([byte[]](0x5B, (0x30 + $digit))) $gap
                Expect-StartShut "Win+$digit from the $which ($pace)"
                Wait-Stable { Test-InFront $a } "Win+$digit from the $which brings ProbeA forward ($pace)" 3000 200
                Set-Front $b
                Open-OurKeyboardWindow $which
                Send-KeysPaced ([byte[]](0x5B, 0x54)) $gap
                Expect-StartShut "Win+T from the $which ($pace)"
                Wait-Focused $first "Win+T from the $which puts focus on the first app ($pace)"
                Send-Keys ([byte[]](0x1B))
                Start-Sleep -Milliseconds 300
            }
        }
    }
}

# Every Windows shortcut the dock takes, sent as a burst and at a person's
# pace: Start never opens after any of them (the dock masks the Windows
# key's release, in one batch with it).
$scenarios['win-keys-no-start'] = @{
    Apps = @('ProbeA')
    Setup = { Wait-ShortcutsTaken }
    Run = {
        param($n)
        $a = Get-Window 'ProbeA 1'
        $digit = (Get-Slot 'ProbeA') % 10
        $keys = [ordered]@{
            "Win+$digit" = [byte[]](0x5B, (0x30 + $digit))
            'Win+T' = [byte[]](0x5B, 0x54)
            'Win+B' = [byte[]](0x5B, 0x42)
            'Win+Alt+D' = [byte[]](0x5B, 0x12, 0x44)
        }
        foreach ($name in $keys.Keys) {
            foreach ($gap in 0, 40) {
                Set-Front $a
                Send-KeysPaced $keys[$name] $gap
                Expect-StartShut "$name ($(if ($gap) { 'paced' } else { 'burst' }))"
                Send-Keys ([byte[]](0x1B))
            }
        }
    }
}

# How often Start opens after each Windows-key burst, counted rather than
# failed on: one number per key and pace, for the dock and for the control
# runs (-Control no-dock, taskbar-hidden), which share this procedure. A
# measurement, not a check: win-keys-no-start is the check.
$script:keyRates = [ordered]@{}
$scenarios['win-keys-rate'] = @{
    Apps = @('ProbeA')
    Setup = { if ($Control -eq 'dock') { Wait-ShortcutsTaken } }
    Run = {
        param($n)
        $a = Get-Window 'ProbeA 1'
        $keys = [ordered]@{
            'Win+T' = [byte[]](0x5B, 0x54)
            'Win+B' = [byte[]](0x5B, 0x42)
        }
        foreach ($name in $keys.Keys) {
            foreach ($gap in 0, 40) {
                $label = "$name ($(if ($gap) { 'paced' } else { 'burst' }))"
                if (-not $script:keyRates.Contains($label)) { $script:keyRates[$label] = @{ Opened = 0; Sent = 0 } }
                Set-Front $a
                Send-KeysPaced $keys[$name] $gap
                $opened = $false
                $until = [DateTime]::UtcNow.AddMilliseconds(1000)
                while (-not $opened -and [DateTime]::UtcNow -lt $until) {
                    $opened = Test-StartOpen
                    Start-Sleep -Milliseconds 25
                }
                $script:keyRates[$label].Sent++
                if ($opened) {
                    $script:keyRates[$label].Opened++
                    Write-Host "  Start opened after $label, run $n"
                    Close-Start
                }
                Send-Keys ([byte[]](0x1B))
                Start-Sleep -Milliseconds 300
            }
        }
    }
}

# Kaleo's Alt+Tab (opt-in, "Use Kaleo Dock's Alt+Tab" in the dock's menu).
# Off, Alt+Tab is Windows' own and the dock logs nothing for it. On, Alt
# held and Tab shows the dock's switcher with the second window chosen,
# letting go brings it forward, a quick Alt+Tab switches straight back,
# and Esc changes nothing.
function Key-Down([byte]$Key) { [KaleoCi.Matrix]::keybd_event($Key, 0, 0, [UIntPtr]::Zero) }
function Key-Up([byte]$Key) { [KaleoCi.Matrix]::keybd_event($Key, 0, 2, [UIntPtr]::Zero) }
function Press-Key([byte]$Key) { Key-Down $Key; Key-Up $Key }

function Set-AltTab([bool]$On) {
    $since = Get-LogLength
    $at = Get-DockEmptyPoint
    [void](Open-ContextMenu $at.X $at.Y)
    Invoke-MenuItem "Use Kaleo Dock's Alt+Tab"
    $want = if ($On) { 'true' } else { 'false' }
    Wait-Until -TimeoutMs 3000 -What "Kaleo's Alt+Tab turned $want" -Condition {
        (Read-LogSince $since) -match "shortcuts: Kaleo's Alt\+Tab on=$want"
    } | Out-Null
    $script:altTabOn = $On
}

# The name of the window the switcher has chosen, once it shows.
function Get-SwitcherChoice {
    $hwnd = Get-Window 'Kaleo Dock switcher'
    if ($hwnd -eq [IntPtr]::Zero) { return $null }
    $selected = New-Object Windows.Automation.PropertyCondition([Windows.Automation.SelectionItemPattern]::IsSelectedProperty, $true)
    $option = $Uia::FromHandle($hwnd).FindFirst($Tree::Descendants, $selected)
    if ($null -eq $option) { return $null }
    return $option.Current.Name
}

function Open-Switcher([long]$Since) {
    Key-Down 0x12
    Press-Key 0x09
    Wait-Until -TimeoutMs 3000 -What 'the switcher on screen' -Condition {
        (Read-LogSince $Since) -match 'shortcuts: Alt\+Tab shown'
    } | Out-Null
}

$scenarios['alt-tab-off'] = @{
    Apps = @('ProbeA', 'ProbeB')
    Setup = { Wait-ShortcutsTaken }
    Run = {
        param($n)
        $a = Get-Window 'ProbeA 1'
        $b = Get-Window 'ProbeB 1'
        Set-Front $a
        Set-Front $b
        $since = Get-LogLength
        Key-Down 0x12
        try {
            Press-Key 0x09
            Start-Sleep -Milliseconds 400
        } finally { Key-Up 0x12 }
        Wait-Stable { Test-InFront $a } "Windows' Alt+Tab brings ProbeA back" 3000 200
        Expect (-not ((Read-LogSince $since) -match 'shortcuts: Alt\+Tab')) 'the dock took Alt+Tab with its own Alt+Tab off'
    }
}

$scenarios['alt-tab-on'] = @{
    Apps = @('ProbeA', 'ProbeB')
    Setup = { Wait-ShortcutsTaken; Set-AltTab $true }
    Run = {
        param($n)
        $a = Get-Window 'ProbeA 1'
        $b = Get-Window 'ProbeB 1'
        Set-Front $a
        Set-Front $b
        $since = Get-LogLength
        try {
            Open-Switcher $since
            Wait-Until -TimeoutMs 2000 -What 'the switcher choosing ProbeA, the second window' -Condition {
                "$(Get-SwitcherChoice)" -match '^ProbeA 1, '
            } | Out-Null
        } finally { Key-Up 0x12 }
        Wait-Stable { Test-InFront $a } 'letting go of Alt brings ProbeA forward' 3000 200
        Wait-Until -TimeoutMs 3000 -What 'the dock logging the choice' -Condition {
            (Read-LogSince $since) -match 'shortcuts: Alt\+Tab chose quick=false'
        } | Out-Null
        $since = Get-LogLength
        Send-Keys ([byte[]](0x12, 0x09))
        Wait-Stable { Test-InFront $b } 'a quick Alt+Tab switches back to ProbeB' 3000 200
        Wait-Until -TimeoutMs 3000 -What 'the dock logging a quick switch' -Condition {
            (Read-LogSince $since) -match 'shortcuts: Alt\+Tab chose quick=true'
        } | Out-Null
        Expect (-not ((Read-LogSince $since) -match 'shortcuts: Alt\+Tab shown')) 'the switcher showed for a quick Alt+Tab'
        $since = Get-LogLength
        try {
            Open-Switcher $since
            Press-Key 0x1B
            Wait-Until -TimeoutMs 3000 -What 'Esc closing the switcher' -Condition {
                (Read-LogSince $since) -match 'shortcuts: Alt\+Tab cancelled'
            } | Out-Null
        } finally { Key-Up 0x12 }
        Wait-Stable { Test-InFront $b } 'Esc leaves ProbeB in front' 2000 300
    }
    Cleanup = { Set-AltTab $false }
}

# KD-418: the mouse in the switcher, and Kaleo gone while it is open.
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
namespace KaleoCi {
public static class Menus {
    [StructLayout(LayoutKind.Sequential)]
    struct INFO { public int Size; public uint Flags; public IntPtr Active, Focus, Capture, MenuOwner, MoveSize, Caret; public int L, T, R, B; }
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, IntPtr pid);
    [DllImport("user32.dll")] static extern bool GetGUIThreadInfo(uint thread, ref INFO info);
    // Whether the window's thread is in a menu, its title bar's own among them.
    public static bool Open(IntPtr hwnd) {
        INFO info = new INFO();
        info.Size = Marshal.SizeOf(info);
        return GetGUIThreadInfo(GetWindowThreadProcessId(hwnd, IntPtr.Zero), ref info) && (info.Flags & 0x14) != 0; // GUI_INMENUMODE, GUI_POPUPMENUMODE
    }
}
public static class Frozen {
    [DllImport("ntdll.dll")] public static extern int NtSuspendProcess(IntPtr process);
    [DllImport("ntdll.dll")] public static extern int NtResumeProcess(IntPtr process);
}
}
'@

function Test-SwitcherShown {
    $hwnd = Get-Window 'Kaleo Dock switcher'
    return $hwnd -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($hwnd)
}

# A card of the switcher, by its window's title, or the button of that name
# on it: where its middle is. Nothing while there is none.
function Get-InSwitcher([string]$Name, [string]$Type = 'ListItem') {
    $hwnd = Get-Window 'Kaleo Dock switcher'
    if ($hwnd -eq [IntPtr]::Zero) { return $null }
    $kind = New-Object Windows.Automation.PropertyCondition($Uia::ControlTypeProperty, [Windows.Automation.ControlType]::$Type)
    $found = $Uia::FromHandle($hwnd).FindAll($Tree::Descendants, $kind) | Where-Object { $_.Current.Name -match "^$Name\b" } | Select-Object -First 1
    if ($null -eq $found) { return $null }
    $r = $found.Current.BoundingRectangle
    if ($r.IsEmpty -or $r.Width -lt 1) { return $null }
    # The X is drawn in the title's line, 18 px in from the card's corner.
    $in = 18 * (Get-DisplayScale)
    return [pscustomobject]@{ X = [int]($r.X + $r.Width / 2); Y = [int]($r.Y + $r.Height / 2); Close = [pscustomobject]@{ X = [int]($r.X + $r.Width - $in); Y = [int]($r.Y + $in) } }
}

function Wait-InSwitcher([string]$Name, [string]$Type = 'ListItem') {
    $script:inSwitcher = $null
    Wait-Until -TimeoutMs 2000 -What "$Name in the switcher" -Condition {
        $script:inSwitcher = Get-InSwitcher $Name $Type
        $null -ne $script:inSwitcher
    } | Out-Null
    return $script:inSwitcher
}

$scenarios['alt-tab-mouse'] = @{
    Apps = @('ProbeA', 'ProbeB')
    Setup = { Wait-ShortcutsTaken; Set-AltTab $true; Move-Pointer 0 0 }
    Run = {
        param($n)
        $a = Get-Window 'ProbeA 1'
        $b = Get-Window 'ProbeB 1'
        Set-Front $a
        Set-Front $b
        if ($n -eq 1) {
            # The control: an Alt pressed alone opens a menu here, or no run
            # could tell that a masked one doesn't.
            Press-Key 0x12
            Start-Sleep -Milliseconds 200
            $script:altOpensMenus = [KaleoCi.Menus]::Open($b)
            if ($script:altOpensMenus) { Press-Key 0x1B; Start-Sleep -Milliseconds 100 }
            else { Write-NotJudged "alt-tab-mouse: KD-418, lane 3, real PC list: that no menu opens when Alt is let go after a click. An Alt pressed alone opened none in ProbeB on this machine either" }
        }

        # Where the cards are, for a pointer that is there before them.
        $since = Get-LogLength
        try {
            Open-Switcher $since
            $onB = Wait-InSwitcher 'ProbeB 1'
        } finally { Press-Key 0x1B; Key-Up 0x12 }
        Wait-Stable { -not (Test-SwitcherShown) } 'Esc closes the switcher' 2000 100

        # At rest under the card it chooses nothing; moved, it does.
        Move-Pointer $onB.X $onB.Y
        $since = Get-LogLength
        try {
            Open-Switcher $since
            Start-Sleep -Milliseconds 300
            Expect ("$(Get-SwitcherChoice)" -match '^ProbeA 1\b') "a pointer at rest chose a card: $(Get-SwitcherChoice)"
            # By its pixels: UI Automation names no X at all, drawn or not
            # (KD-492). The X on ProbeA below shows that they can tell.
            $inkAtRest = Get-CloseInk $onB.Close
            if ($n -eq 1) { Write-Switcher 'alt-tab-mouse-at-rest' }
            Expect ($inkAtRest -le 20) "a pointer at rest has a close button: the pixels where it goes differ by $inkAtRest"
            Send-PointerTo ($onB.X + 12) ($onB.Y + 9)
            Wait-Until -TimeoutMs 2000 -What 'the moved pointer choosing ProbeB' -Condition { "$(Get-SwitcherChoice)" -match '^ProbeB 1\b' } | Out-Null

            # A click, Alt still held.
            Click-At (Wait-InSwitcher 'ProbeA 1')
            Wait-Stable { (Test-InFront $a) -and -not (Test-SwitcherShown) } 'a click on ProbeA brings it forward and closes the switcher, Alt still held' 3000 200
        } finally { Key-Up 0x12 }
        Wait-Stable { (Test-InFront $a) -and -not [KaleoCi.Menus]::Open($a) } 'ProbeA stays in front and opens no menu when Alt is let go' 1500 400
        Expect ((Read-LogSince $since) -match 'shortcuts: Alt\+Tab chose with the mouse') 'the dock logged no choice with the mouse'
        Move-Pointer 0 0

        # The close button closes that window and nothing else.
        Set-Front $a
        Set-Front $b
        $since = Get-LogLength
        try {
            Open-Switcher $since
            $onA = Wait-InSwitcher 'ProbeA 1'
            Move-Pointer $onA.X $onA.Y
            Wait-Until -TimeoutMs 2000 -What 'the pointer choosing ProbeA' -Condition { "$(Get-SwitcherChoice)" -match '^ProbeA 1\b' } | Out-Null
            Start-Sleep -Milliseconds 300
            # Clicked where it is drawn: an X that isn't there makes this a
            # click on the card, which brings ProbeA forward, and that is red.
            $x = (Get-InSwitcher 'ProbeA 1').Close
            $ink = Get-CloseInk $x
            Write-Host "    run $n`: where the X goes the pixels differ by $ink, with the pointer at rest by $inkAtRest"
            if ($n -eq 1) { Write-Switcher 'alt-tab-mouse-the-x' }
            Expect ($ink -ge 100) "no close button on the card under the pointer: the pixels where it goes differ by $ink"
            Click-At $x
            Wait-Stable { -not [KaleoCi.Matrix]::IsWindow($a) } 'the close button closes ProbeA' 3000 100
            Wait-Until -TimeoutMs 2000 -What "ProbeA's card gone" -Condition { $null -eq (Get-InSwitcher 'ProbeA 1') } | Out-Null
            Expect (Test-SwitcherShown) 'the switcher closed with the window'
            Expect ($null -ne (Get-InSwitcher 'ProbeB 1')) "ProbeB's card went too"
        } finally { Press-Key 0x1B; Key-Up 0x12 }
        Wait-Stable { (Test-InFront $b) -and -not (Test-SwitcherShown) } 'ProbeB is in front after Esc' 2000 200
        Move-Pointer 0 0
        [void](Start-Probe 'ProbeA')
    }
    Cleanup = { Move-Pointer 0 0; Set-AltTab $false }
}

# What the switcher looks like now, in the log as a picture (KALEO_SHOT) and
# as UI Automation has it, hidden parts too.
function Write-Switcher([string]$Name) {
    $hwnd = Get-Window 'Kaleo Dock switcher'
    if ($hwnd -eq [IntPtr]::Zero) { Write-Host "    $Name`: no switcher window"; return }
    $r = Get-WindowRect $hwnd
    $bitmap = Get-ScreenBitmap $r.Left $r.Top ($r.Right - $r.Left) ($r.Bottom - $r.Top)
    try {
        $stream = New-Object IO.MemoryStream
        $bitmap.Save($stream, [Drawing.Imaging.ImageFormat]::Png)
        Write-Shot $Name ([Convert]::ToBase64String($stream.ToArray()))
    } finally { $bitmap.Dispose() }
    Add-Type -AssemblyName System.Windows.Forms
    $pointer = [Windows.Forms.Cursor]::Position
    Write-Host "    $Name`: the switcher at $($r.Left),$($r.Top)-$($r.Right),$($r.Bottom), the pointer at $($pointer.X),$($pointer.Y)"
    $walk = {
        param($Element, [int]$Depth)
        $c = $Element.Current
        $b = $c.BoundingRectangle
        $place = if ($b.IsEmpty) { 'no place' } else { "$([int]$b.X),$([int]$b.Y) $([int]$b.Width)x$([int]$b.Height)" }
        Write-Host "    uia | $('  ' * $Depth)$($c.ControlType.ProgrammaticName -replace '^ControlType\.', '') '$($c.Name)' $place"
        if ($Depth -gt 14) { return }
        $child = [Windows.Automation.TreeWalker]::RawViewWalker.GetFirstChild($Element)
        while ($null -ne $child) {
            & $walk $child ($Depth + 1)
            $child = [Windows.Automation.TreeWalker]::RawViewWalker.GetNextSibling($child)
        }
    }
    try { & $walk $Uia::FromHandle($hwnd) 0 } catch { Write-Host "    uia | not read to the end: $($_.Exception.Message)" }
}

# How much the pixels differ where a card's X is drawn: about nothing on
# plain glass, a lot with an X there. Said, not judged.
function Get-CloseInk($At) {
    $bitmap = Get-ScreenBitmap ($At.X - 6) ($At.Y - 6) 13 13
    try {
        $first = $bitmap.GetPixel(0, 0)
        $most = 0
        foreach ($x in 0..12) { foreach ($y in 0..12) { $most = [math]::Max($most, (Get-ColourDistance $first $bitmap.GetPixel($x, $y))) } }
        return $most
    } finally { $bitmap.Dispose() }
}

# After Kaleo is gone, or never was there: what Windows makes of it.
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
namespace KaleoCi {
public static class Desk {
    [StructLayout(LayoutKind.Sequential)] struct RECT { public int L, T, R, B; }
    [DllImport("user32.dll")] static extern IntPtr GetTopWindow(IntPtr parent);
    [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr hwnd, uint how);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] static extern bool IsIconic(IntPtr hwnd);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);
    [DllImport("user32.dll")] static extern short GetAsyncKeyState(int vk);
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr hwnd, int what, out int value, int size);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr hwnd, StringBuilder name, int max);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr hwnd, StringBuilder text, int max);
    public static bool Down(int vk) { return GetAsyncKeyState(vk) < 0; }
    public static string[] Order(int most) {
        var lines = new List<string>();
        for (IntPtr hwnd = GetTopWindow(IntPtr.Zero); hwnd != IntPtr.Zero && lines.Count < most; hwnd = GetWindow(hwnd, 2)) {
            if (!IsWindowVisible(hwnd)) continue;
            RECT r; int cloaked;
            GetWindowRect(hwnd, out r);
            if (DwmGetWindowAttribute(hwnd, 14, out cloaked, 4) != 0) cloaked = 0;
            var name = new StringBuilder(128); var text = new StringBuilder(128);
            GetClassNameW(hwnd, name, 128); GetWindowTextW(hwnd, text, 128);
            lines.Add(string.Format("{0} '{1}' {2} {3},{4}-{5},{6}{7}{8}", hwnd, text, name, r.L, r.T, r.R, r.B,
                IsIconic(hwnd) ? " minimised" : "", cloaked != 0 ? " cloaked" : ""));
        }
        return lines.ToArray();
    }
}
}
'@
function Write-Desk([string]$When) {
    Write-Host "    $When`: in front $(Describe (Get-Front)); for Windows Alt is $(if ([KaleoCi.Desk]::Down(0x12)) { 'DOWN' } else { 'up' }), Tab $(if ([KaleoCi.Desk]::Down(0x09)) { 'DOWN' } else { 'up' }); ProbeB in a menu: $([KaleoCi.Menus]::Open((Get-Window 'ProbeB 1')))"
    foreach ($line in [KaleoCi.Desk]::Order(16)) { Write-Host "    order | $line" }
}

# Alt held, Tab, 2 s, Alt let go: Windows' own Alt+Tab. What was in front
# just before Alt went up is its switcher, if it opened.
function Invoke-WindowsAltTab {
    Key-Down 0x12
    try {
        Press-Key 0x09
        Start-Sleep -Milliseconds 2000
        $script:heldFront = Describe (Get-Front)
    } finally { Key-Up 0x12 }
}

# On a miss: how the desk stands, the keys Windows had, and a second try.
function Write-Missed {
    Write-Desk 'after the miss'
    if ($script:watchKeys) { [KaleoCi.PassedKeys]::Take() | Select-Object -Last 20 | ForEach-Object { Write-Host "    keys | $_" } }
}
# Which of Windows' own Alt+Tabs brings $To forward: 1, 2, or 0 for neither.
# After an Alt pressed alone Windows often misses the first by itself, with
# Kaleo never installed (6 of 10, KD-493), and never the second.
$script:altTabs = @{}
function Get-WindowsAltTabThatWorks([string]$Id, [int]$Run, $To) {
    if (-not $script:altTabs[$Id]) { $script:altTabs[$Id] = @(0, 0, 0) }
    $right = 0
    foreach ($try in 1, 2) {
        Invoke-WindowsAltTab
        try { Wait-Stable { Test-InFront $To } "Windows' own Alt+Tab" 6000 300; $right = $try; break }
        catch { Write-Host "    run $Run`: Alt+Tab number $try missed; in front while held: $script:heldFront, afterwards $(Describe (Get-Front))" }
    }
    $script:altTabs[$Id][$right]++
    Write-Host "    run $Run`: $(if ($right) { "right on Windows' $(if ($right -eq 1) { 'first' } else { 'second' }) Alt+Tab" } else { 'both missed' })"
    return $right
}

# After a dock that ended by itself or was killed: the watchdog puts the
# taskbar back, then the dock starts anew. -Fresh: as after a fresh install.
function Start-DockAgain([switch]$Fresh) {
    if (-not $script:run.Process.HasExited) { Stop-Process -Id $script:run.Process.Id -Force; [void]$script:run.Process.WaitForExit(5000) }
    Wait-Until -TimeoutMs 15000 -What "Windows' taskbar back with the dock gone" -Condition { (Test-TaskbarVisible) -and (Get-Watchers).Count -eq 0 } | Out-Null
    if ($Fresh) { Remove-Item (Join-Path $script:DataDir 'settings.json') -ErrorAction SilentlyContinue }
    $since = Get-LogLength
    $env:KALEO_LOG = 'debug'
    try { $script:run = Start-Dock $dock } finally { Remove-Item Env:\KALEO_LOG -ErrorAction SilentlyContinue }
    Wait-Until -TimeoutMs 10000 -What 'every window made, the dock started again' -Condition { (Read-LogSince $since) -match 'tooltips ready' } | Out-Null
}
function Start-AfterKill {
    $since = Get-LogLength
    Start-DockAgain
    Wait-Until -TimeoutMs 10000 -What "Kaleo's Alt+Tab on after a kill" -Condition { (Read-LogSince $since) -match "shortcuts: Kaleo's Alt\+Tab is on" } | Out-Null
    foreach ($name in 'ProbeA', 'ProbeB') { [void](Wait-Button "^$name, ") }
}

# Kaleo hangs (every other run) or is killed with its switcher open: Windows'
# own Alt+Tab has to work then and there. A hang that ends must not bring a
# window forward afterwards, nor leave the switcher standing.
$script:askedStalls = Join-Path $(if ($env:RUNNER_TEMP) { $env:RUNNER_TEMP } else { $work }) 'matrix-asked-stalls.txt'
$scenarios['alt-tab-dead'] = @{
    Apps = @('ProbeA', 'ProbeB')
    Setup = { Wait-ShortcutsTaken; Set-AltTab $true }
    Run = {
        param($n)
        $a = Get-Window 'ProbeA 1'
        $b = Get-Window 'ProbeB 1'
        Set-Front $a
        Set-Front $b
        $hangs = $n % 2 -eq 1
        $how = if ($hangs) { 'hung' } else { 'killed' }
        $process = $script:run.Process
        $since = Get-LogLength
        $from = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
        try {
            try {
                Open-Switcher $since
                if ($hangs) { [void][KaleoCi.Frozen]::NtSuspendProcess($process.Handle) } else { Stop-Process -Id $process.Id -Force; [void]$process.WaitForExit(5000) }
            } finally { Key-Up 0x12 }
            # Windows waits for a hung hook before it goes on, key by key.
            Start-Sleep -Milliseconds 1500
            Wait-Stable { Test-InFront $b } "ProbeB stays in front, Kaleo $how with its switcher open" 3000 200
            if ($hangs) {
                Invoke-WindowsAltTab
                Wait-Stable { Test-InFront $a } "Windows' own Alt+Tab goes to ProbeA with Kaleo hung" 6000 300
            } elseif (-not (Get-WindowsAltTabThatWorks 'alt-tab-dead' $n $a)) {
                Write-Missed
                throw "neither the first nor the second of Windows' own Alt+Tabs goes to ProbeA with Kaleo killed"
            }
        } finally {
            if ($hangs) {
                [void][KaleoCi.Frozen]::NtResumeProcess($process.Handle)
                # This stall was asked for (ui-stalls.ps1 -Asked); any other fails the job.
                "$from $([DateTimeOffset]::UtcNow.ToUnixTimeSeconds() + 3) the app frozen with its switcher open, by the scenario alt-tab-dead" | Add-Content $script:askedStalls
            }
        }
        if ($hangs) {
            Wait-Stable { (Test-InFront $a) -and -not (Test-SwitcherShown) } 'ProbeA stays in front and the switcher is gone once Kaleo answers again' 5000 1000
            # And the next Alt+Tab is Kaleo's, at once.
            $since = Get-LogLength
            try {
                Open-Switcher $since
                Wait-Until -TimeoutMs 2000 -What 'the switcher choosing ProbeB after the hang' -Condition { "$(Get-SwitcherChoice)" -match '^ProbeB 1\b' } | Out-Null
            } finally { Key-Up 0x12 }
            Wait-Stable { Test-InFront $b } "Kaleo's first Alt+Tab after the hang goes to ProbeB" 3000 200
        } else {
            Start-AfterKill
        }
    }
    Cleanup = { Set-AltTab $false }
}

# The control for it, with Kaleo not installed at all: the keys as Windows had
# them there (Kaleo had kept the first Tab), so an Alt pressed alone, then
# Windows' own Alt+Tab. A miss here is Windows' own, so it is said and
# counted, and fails nothing.
if ($Control -eq 'no-dock') {
    $scenarios['alt-tab-bare'] = @{
        Apps = @('ProbeA', 'ProbeB')
        Run = {
            param($n)
            $a = Get-Window 'ProbeA 1'
            $b = Get-Window 'ProbeB 1'
            Set-Front $a
            Set-Front $b
            Key-Down 0x12
            Start-Sleep -Milliseconds 300
            Key-Up 0x12
            Start-Sleep -Milliseconds 1500
            Wait-Stable { Test-InFront $b } 'ProbeB stays in front after an Alt pressed alone' 3000 200
            [void](Get-WindowsAltTabThatWorks 'alt-tab-bare' $n $a)
        }
    }
}

# KD-407: an always-on-top window lies over every other, so its place on the
# screen says nothing about when it was used. Windows' own Alt+Tab goes first,
# at the same steps: Kaleo's has to choose what Windows chooses.
$altTabApps = 'ProbeA', 'ProbeB', 'ProbeFlash'
function Get-AltTabNames { @{ (Get-Window 'ProbeA 1') = 'ProbeA'; (Get-Window 'ProbeB 1') = 'ProbeB'; (Get-Window 'ProbeFlash 1') = 'ProbeFlash (always on top)' } }

# HWND_TOPMOST; not moved, sized or brought forward.
function Set-OnTop { Expect ([KaleoCi.Matrix]::SetWindowPos((Get-Window 'ProbeFlash 1'), [IntPtr]::new(-1), 0, 0, 0, 0, 0x13)) 'set up: ProbeFlash always on top' }

function Undo-AltTab {
    if ($script:altTabOn) { Set-AltTab $false }
    [void][KaleoCi.Matrix]::SetWindowPos((Get-Window 'ProbeFlash 1'), [IntPtr]::new(-2), 0, 0, 0, 0, 0x13)
}

# Alt held and Tab: which test window comes forward, or none if none does.
# Fails if the wrong Alt+Tab took it, Windows' or Kaleo's.
function Invoke-AltTab([bool]$Ours, [hashtable]$Names, [bool]$Quick = $false) {
    $from = Get-Front
    $since = Get-LogLength
    Key-Down 0x12
    try {
        Press-Key 0x09
        if (-not $Quick) { Start-Sleep -Milliseconds 400 }
    } finally { Key-Up 0x12 }
    $came = [IntPtr]::Zero
    $sw = [Diagnostics.Stopwatch]::StartNew()
    # The same one for 200 ms: Windows' own card is in front for a moment.
    while ($sw.ElapsedMilliseconds -lt 3000) {
        $came = Get-Front
        if ($came -ne $from -and $Names.ContainsKey($came) -and -not (Test-Iconic $came)) {
            Start-Sleep -Milliseconds 200
            if (Test-InFront $came) { break }
        }
        $came = [IntPtr]::Zero
        Start-Sleep -Milliseconds 25
    }
    $took = (Read-LogSince $since) -match 'shortcuts: Alt\+Tab'
    Expect ([bool]$took -eq $Ours) "$(if ($Ours) { "Kaleo's" } else { "Windows'" }) Alt+Tab, but the dock's log says it took it: $([bool]$took)"
    return $came
}

$scenarios['alt-tab-always-on-top'] = @{
    Apps = $altTabApps
    Setup = { Wait-ShortcutsTaken }
    Run = {
        param($n)
        $a = Get-Window 'ProbeA 1'
        $b = Get-Window 'ProbeB 1'
        $top = Get-Window 'ProbeFlash 1'
        $names = Get-AltTabNames
        Set-OnTop
        # Each on its own: Windows' red doesn't hide Kaleo's (KD-436).
        $red = @()
        foreach ($ours in $false, $true) {
            $whose = if ($ours) { "Kaleo's" } else { "Windows'" }
            $expected = {
                param([IntPtr]$Want, [string]$When, [bool]$Quick)
                $came = Invoke-AltTab $ours $names $Quick
                Expect ($came -eq $Want) "$whose Alt+Tab brings $($names[$Want]) forward: $When; it brought $(if ($came -eq [IntPtr]::Zero) { 'none of the test windows' } else { $names[$came] }), in front: $(Describe (Get-Front))"
            }
            try {
                # The menu's row turns it round, so only where it isn't so already.
                if ([bool]$script:altTabOn -ne $ours) { Set-AltTab $ours }
                # Used first, then ProbeA, then ProbeB.
                Set-Front $top
                Set-Front $a
                Set-Front $b
                & $expected $a 'used before ProbeB' $false
                & $expected $b 'and back' $false
                if ($ours) {
                    & $expected $a 'quick, no card' $true
                    & $expected $b 'quick, and back' $true
                }
                # Used just before, the always-on-top one is the right one.
                Set-Front $top
                Set-Front $b
                & $expected $top 'used just before ProbeB' $false
            } catch { $red += $_.Exception.Message }
        }
        if ($red) { throw ($red -join ' | ') }
    }
    Cleanup = { Undo-AltTab }
}

# KD-436: where a minimised window stands. Windows goes first and the script
# notes which window it brings; Kaleo has to bring the same one.
$scenarios['alt-tab-minimised'] = @{
    Apps = $altTabApps
    Setup = { Wait-ShortcutsTaken }
    Run = {
        param($n)
        $a = Get-Window 'ProbeA 1'
        $b = Get-Window 'ProbeB 1'
        $top = Get-Window 'ProbeFlash 1'
        $names = Get-AltTabNames
        Set-OnTop
        $ways = [ordered]@{
            # In front, and minimised with its own button: Windows brings
            # another window forward, and Alt+Tab goes on from there.
            'ProbeA minimised by its user' = {
                Set-Front $top
                Set-Front $b
                Set-Front $a
                [void][KaleoCi.Matrix]::PostMessageW($a, 0x0112, [IntPtr]::new(0xF020), [IntPtr]::Zero) # WM_SYSCOMMAND, SC_MINIMIZE
            }
            # Behind ProbeB, used just before it.
            'ProbeA minimised from outside' = {
                Set-Front $top
                Set-Front $a
                Set-Front $b
                [void][KaleoCi.Matrix]::ShowWindow($a, 7) # SW_SHOWMINNOACTIVE
            }
            # Each put away by its user in turn, until none is left in front.
            'every window minimised' = {
                Set-Front $top
                Set-Front $b
                Set-Front $a
                foreach ($h in $a, $b, $top) {
                    [void][KaleoCi.Matrix]::PostMessageW($h, 0x0112, [IntPtr]::new(0xF020), [IntPtr]::Zero)
                    Wait-Stable { Test-Iconic $h } "set up: $($names[$h]) minimised" 3000 300
                }
            }
        }
        $seen = @{}
        $red = @()
        foreach ($ours in $false, $true) {
            foreach ($way in $ways.Keys) {
                try {
                    if ([bool]$script:altTabOn -ne $ours) { Set-AltTab $ours }
                    & $ways[$way]
                    Wait-Until -TimeoutMs 3000 -What 'ProbeA minimised' -Condition { Test-Iconic $a } | Out-Null
                    if ($way -eq 'every window minimised') {
                        Wait-Stable { -not $names.ContainsKey((Get-Front)) } "set up: no test window in front, $way" 3000 200
                        $from = 'the desktop'
                        Write-Host "    run $n, ${way}: in front $(Describe (Get-Front))"
                    } else {
                        Wait-Stable { (Test-InFront $b) -or (Test-InFront $top) } "set up: another test window in front, $way" 3000 200
                        $from = $names[(Get-Front)]
                    }
                    $came = Invoke-AltTab $ours $names
                    $brought = if ($came -eq [IntPtr]::Zero) { 'none of the test windows' } else { $names[$came] }
                    if (-not $ours) {
                        $seen[$way] = @{ From = $from; Brought = $brought }
                        Write-Host "    run $n, ${way}: Windows' Alt+Tab goes from $from to $brought"
                        Expect ($came -ne [IntPtr]::Zero) "NOT JUDGED: ${way}: Windows' Alt+Tab brought none of the test windows (in front: $(Describe (Get-Front)))"
                        continue
                    }
                    Expect ($seen.ContainsKey($way)) "NOT JUDGED: ${way}: what Windows does wasn't seen"
                    $windows = $seen[$way]
                    Expect ($from -eq $windows.From) "NOT JUDGED: ${way}: Kaleo's started from $from, Windows' from $($windows.From)"
                    Expect ($brought -eq $windows.Brought) "${way}: from $from, Windows' Alt+Tab brings $($windows.Brought) and Kaleo's $brought"
                } catch { $red += $_.Exception.Message }
            }
        }
        foreach ($h in $a, $b, $top) {
            if (Test-Iconic $h) { [void][KaleoCi.Matrix]::ShowWindow($h, 4) } # SW_SHOWNOACTIVATE
        }
        if ($red) { throw ($red -join ' | ') }
    }
    Cleanup = { Undo-AltTab }
}

# KD-408: File Explorer and Control Panel are folders to Windows, which only
# shows the window they have when they are started again by their app id. The
# handles of the open folder windows, as Explorer lists them.
function Get-Folders {
    @((New-Object -ComObject Shell.Application).Windows() | ForEach-Object { try { [long]$_.HWND } catch { } } | Where-Object { $_ })
}

function Close-Folders {
    foreach ($hwnd in Get-Folders) { [void][KaleoCi.Matrix]::PostMessageW([IntPtr]::new($hwnd), 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) }
    Wait-Until -TimeoutMs 8000 -What 'the folder windows closed' -Condition { @(Get-Folders).Count -eq 0 } | Out-Null
}

function Click-Middle([string]$Name) {
    $at = Get-RestCentre "^$Name, "
    Move-Pointer $at.X $at.Y
    [KaleoCi.Native]::mouse_event(0x0020, 0, 0, 0, [UIntPtr]::Zero)
    [KaleoCi.Native]::mouse_event(0x0040, 0, 0, 0, [UIntPtr]::Zero)
}

$folderApps = @{ Name = 'File Explorer'; Id = 'Microsoft.Windows.Explorer' }, @{ Name = 'Control Panel'; Id = 'Microsoft.Windows.ControlPanel' }
$newWindowWays = 'a middle click', 'Shift and a click', "the menu's New window", 'a plain click'
# What Windows' own File Explorer pin is here: whether it names a program, and
# with what arguments, decides how the dock knows it (apps::opens_folder).
function Write-ExplorerPin {
    $pins = Join-Path $env:APPDATA 'Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar'
    $links = @(Get-ChildItem $pins -Filter '*Explorer*.lnk' -ErrorAction SilentlyContinue)
    $links += @(Get-ChildItem "$env:APPDATA\Microsoft\Windows\Start Menu\Programs" -Filter '*Explorer*.lnk' -ErrorAction SilentlyContinue)
    Write-Host "  File Explorer's shortcuts on this machine: $($links.Count)"
    foreach ($file in $links) {
        $link = (New-Object -ComObject WScript.Shell).CreateShortcut($file.FullName)
        $id = (New-Object -ComObject Shell.Application).NameSpace($file.DirectoryName).ParseName($file.Name).ExtendedProperty('System.AppUserModel.ID')
        Write-Host "    $($file.Directory.Name)\$($file.Name): target '$($link.TargetPath)', arguments '$($link.Arguments)', id '$id'"
    }
}

$scenarios['explorer-new-window'] = @{
    Apps = @('ProbeA')
    Setup = { Write-ExplorerPin; Close-Folders }
    # One app and one way a run: 20 runs have each at least twice.
    Run = {
        param($n)
        $app = $folderApps[$n % 2]
        $way = $newWindowWays[[Math]::Floor(($n - 1) / 2) % 4]
        $name = $app.Name
        Close-Folders
        Start-Process "shell:AppsFolder\$($app.Id)"
        Wait-Until -TimeoutMs 10000 -What "set up: one $name window" -Condition { @(Get-Folders).Count -eq 1 } | Out-Null
        $first = @(Get-Folders)[0]
        [void](Wait-Button "^$name, 1 window")
        $since = Get-LogLength
        switch ($way) {
            'a middle click' { Click-Middle $name }
            'Shift and a click' { Click-App $name -Hold 0x10 }
            'a plain click' {
                Set-Front (Get-Window 'ProbeA 1')
                Click-App $name
            }
            default {
                $at = Get-RestCentre "^$name, "
                [void](Open-ContextMenu $at.X $at.Y)
                Invoke-MenuItem 'New window'
            }
        }
        if ($way -eq 'a plain click') {
            Wait-Stable { Test-InFront ([IntPtr]::new($first)) } "$name, ${way}: the open window comes forward" 3000 300
            Start-Sleep -Milliseconds 1500
            Expect (@(Get-Folders).Count -eq 1) "$name, ${way}: no second window"
        } else {
            Wait-Stable { @(Get-Folders).Count -eq 2 } "$name, ${way}: a second window, and only one" 10000 1000
            $second = @(Get-Folders | Where-Object { $_ -ne $first })
            Expect ($second.Count -eq 1) "$name, ${way}: the first window stays"
            Wait-Stable { Test-InFront ([IntPtr]::new($second[0])) } "$name, ${way}: the new window is in front" 3000 200
            Expect ((Read-LogSince $since) -match 'another window, by explorer\.exe') "$name, ${way}: the dock logs the way it took"
        }
        Close-Folders
    }
    Cleanup = { Close-Folders }
}

$scenarios['menu-while-windows-change'] = @{
    Apps = @('ProbeA', 'ProbeChurn')
    Run = {
        param($n)
        $a = Get-Window 'ProbeA 1'
        Set-Front $a
        $at = Get-RestCentre '^ProbeChurn, '
        $items = @(Open-ContextMenu $at.X $at.Y)
        Expect ($items -contains 'Pin to dock') "the menu has its rows ($($items -join ' | '))"
        # The app's second window comes and goes twice while it is open.
        $sw = [Diagnostics.Stopwatch]::StartNew()
        while ($sw.ElapsedMilliseconds -lt 1700) {
            Expect (Test-MenuShown) 'the menu stays open while the windows change'
            Start-Sleep -Milliseconds 100
        }
        Expect (@(Get-MenuRows).Count -eq $items.Count) 'the menu keeps its rows'
        if ($n % 2 -eq 0) { Send-Keys ([byte[]](0x1B)) } else { Send-Click 2 300 }
        Wait-Stable { -not [KaleoCi.Native]::IsWindowVisible((Get-MenuWindow)) } 'the menu closes' 3000 200
        $front = Get-Front
        Expect ($front -ne (Get-DockHwnd) -and $front -ne (Get-MenuWindow)) "the keyboard goes back to an app, not the dock (in front: $(Describe $front))"
        if ($n % 2 -eq 0) { Wait-Stable { Test-InFront $a } 'Esc gives the keyboard back to ProbeA' 3000 100 }
    }
}

# End task (Windows 11: Settings, System, For developers, End task). The
# row shows only while Windows' setting is on, read when the menu opens.
# The test turns the setting on and off for itself and puts it back after;
# the dock itself only reads it.
$endTaskKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarDeveloperSettings'
function Set-EndTask([int]$On) {
    if (-not (Test-Path $endTaskKey)) { New-Item -Path $endTaskKey -Force | Out-Null }
    Set-ItemProperty -Path $endTaskKey -Name 'TaskbarEndTask' -Value $On -Type DWord
}

function Save-EndTask {
    $script:endTaskHadKey = Test-Path $endTaskKey
    $script:endTaskBefore = (Get-ItemProperty -Path $endTaskKey -Name 'TaskbarEndTask' -ErrorAction SilentlyContinue).TaskbarEndTask
}

function Restore-EndTask {
    if ($null -ne $script:endTaskBefore) {
        Set-ItemProperty -Path $endTaskKey -Name 'TaskbarEndTask' -Value $script:endTaskBefore -Type DWord
    } elseif ($script:endTaskHadKey) {
        Remove-ItemProperty -Path $endTaskKey -Name 'TaskbarEndTask' -ErrorAction SilentlyContinue
    } else {
        Remove-Item -Path $endTaskKey -Recurse -ErrorAction SilentlyContinue
    }
}

$scenarios['end-task'] = @{
    Apps = @('ProbeA')
    Setup = { Save-EndTask }
    Run = {
        param($n)
        if ($null -eq (Get-Process ProbeA -ErrorAction SilentlyContinue)) { [void](Start-Probe 'ProbeA') }
        $at = Get-RestCentre '^ProbeA, '
        Set-EndTask 0
        $items = @(Open-ContextMenu $at.X $at.Y)
        Expect ($items -notcontains 'End task') "no End task row with the setting off ($($items -join ' | '))"
        Send-Keys ([byte[]](0x1B))
        Wait-Stable { -not [KaleoCi.Native]::IsWindowVisible((Get-MenuWindow)) } 'the menu closes on Esc' 3000 200
        Set-EndTask 1
        $items = @(Open-ContextMenu $at.X $at.Y)
        $row = [array]::IndexOf($items, 'End task')
        Expect ($row -ge 0 -and $items[$row + 1] -eq 'Close window') "End task above Close window with the setting on ($($items -join ' | '))"
        $probeId = (Get-Process ProbeA).Id
        $logAt = Get-LogLength
        Invoke-MenuItem 'End task'
        Wait-Until -TimeoutMs 3000 -What 'ProbeA ended within 3 s' -Condition { $null -eq (Get-Process -Id $probeId -ErrorAction SilentlyContinue) } | Out-Null
        Wait-Until -TimeoutMs 3000 -What "ProbeA's slot closes" -Condition { $null -eq (Find-Button '^ProbeA, ') } | Out-Null
        Expect ((Read-LogSince $logAt) -match 'apps: end task') 'the dock logs End task'
        Expect ($null -ne (Get-DockHwnd) -and (Test-DockAnswers)) 'the dock keeps running and answering'
        [void](Start-Probe 'ProbeA')
    }
    Cleanup = { Restore-EndTask }
}

# KD-386: an app opened from its pin in the dock is the dock's child
# (ShellExecuteEx), and End task ends it all the same. The case above starts
# ProbeA from this script; this one has the dock open it.
$scenarios['end-task-opened-from-dock'] = @{
    Apps = @('ProbeA')
    Setup = {
        Save-EndTask
        Set-Pinned 'ProbeA' $true
    }
    Run = {
        param($n)
        Get-Process ProbeA -ErrorAction SilentlyContinue | Stop-Process -Force
        [void](Wait-Button '^ProbeA, not running')
        $logAt = Get-LogLength
        Click-App 'ProbeA'
        Wait-Until -TimeoutMs 10000 -What 'ProbeA opened from its pin' -Condition { (Get-Window 'ProbeA 1') -ne [IntPtr]::Zero } | Out-Null
        Expect ((Read-LogSince $logAt) -match 'apps: launching') 'the dock logs the launch'
        $probe = @(Get-Process ProbeA)
        Expect ($probe.Count -eq 1) "one ProbeA ($($probe.Count))"
        $parent = (Get-CimInstance Win32_Process -Filter "ProcessId = $($probe[0].Id)").ParentProcessId
        Expect ($parent -eq $script:run.Process.Id) "ProbeA's parent is the dock ($parent, dock $($script:run.Process.Id))"
        Set-EndTask 1
        $at = Get-RestCentre '^ProbeA, 1 window'
        $items = @(Open-ContextMenu $at.X $at.Y)
        Expect ($items -contains 'End task') "End task in the menu ($($items -join ' | '))"
        $logAt = Get-LogLength
        Invoke-MenuItem 'End task'
        Wait-Until -TimeoutMs 3000 -What 'ProbeA ended within 3 s' -Condition { $null -eq (Get-Process -Id $probe[0].Id -ErrorAction SilentlyContinue) } | Out-Null
        Expect ((Read-LogSince $logAt) -match 'apps: end task.*ended=1') "the dock logs it ended ($(((Read-LogSince $logAt) -split "`n" | Where-Object { $_ -match 'apps: end task' }) -join ' / '))"
        [void](Wait-Button '^ProbeA, not running' 3000)
        Expect ($null -ne (Get-DockHwnd) -and (Test-DockAnswers)) 'the dock keeps running and answering'
    }
    Cleanup = {
        Set-Pinned 'ProbeA' $false
        Restore-EndTask
    }
}

# The names of the open menu's headed parts (a part is a group named by its
# heading: Pinned, Recent, Tasks).
function Get-MenuGroups {
    $hwnd = Get-MenuWindow
    if ($hwnd -eq [IntPtr]::Zero) { return @() }
    $group = New-Object Windows.Automation.PropertyCondition(
        [Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Group)
    return @([Windows.Automation.AutomationElement]::FromHandle($hwnd).FindAll([Windows.Automation.TreeScope]::Descendants, $group) |
        ForEach-Object { $_.Current.Name } | Where-Object { $_ })
}

# ProbeJump's own task, read from the jump list file Windows wrote for it:
# a "Tasks" heading over "Open ProbeB", above New window; choosing it starts
# ProbeB.
$scenarios['jump-list-tasks'] = @{
    Apps = @('ProbeJump')
    Run = {
        param($n)
        $at = Get-RestCentre '^ProbeJump, '
        $items = @(Open-ContextMenu $at.X $at.Y)
        $groups = @(Get-MenuGroups)
        Expect ($groups -contains 'Tasks') "the menu has a Tasks heading (parts: $($groups -join ' | '); rows: $($items -join ' | '))"
        $row = [array]::IndexOf($items, 'Open ProbeB')
        Expect ($row -ge 0 -and $items[$row + 1] -eq 'New window') "the task's row, then New window ($($items -join ' | '))"
        Invoke-MenuItem 'Open ProbeB'
        Wait-Until -TimeoutMs 5000 -What 'the task starts ProbeB' -Condition { (Get-Window 'ProbeB 1') -ne [IntPtr]::Zero } | Out-Null
        Get-Process ProbeB -ErrorAction SilentlyContinue | Stop-Process -Force
        Wait-Until -TimeoutMs 8000 -What 'ProbeB gone from the dock' -Condition { $null -eq (Find-Button '^ProbeB, ') } | Out-Null
    }
    Cleanup = { Start-Process -FilePath $probes['ProbeJump'].Exe -ArgumentList '--unlist' -Wait }
}

$scenarios['start-toggle'] = @{
    Apps = @('ProbeA')
    Run = {
        param($n)
        Set-Front (Get-Window 'ProbeA 1')
        $at = Get-RestCentre '^Start$'
        Click-At $at
        Wait-Stable { Test-StartOpen } 'a click opens Start' 4000 300
        Click-At $at
        Wait-Stable { -not (Test-StartOpen) } 'the next click closes Start' 4000 300
    }
}

# The strip at the dock's far end: the desktop is what is in front, then
# the window that was. The dock stays on screen, and what is restored was
# never closed (the same window).
$scenarios['show-desktop'] = @{
    Apps = @('ProbeB', 'ProbeA')
    Run = {
        param($n)
        $a = Get-Window 'ProbeA 1'
        Set-Front $a
        $at = Get-RestCentre '^Show desktop$'
        Click-At $at
        Wait-Stable { (Get-WindowClass (Get-Front)) -in 'WorkerW', 'Progman' } 'a click shows the desktop' 4000 400
        Expect ([KaleoCi.Native]::IsWindowVisible((Get-DockHwnd))) 'the dock stays on screen'
        Click-At $at
        Wait-Stable { Test-InFront $a } 'the next click brings the windows back' 4000 400
    }
}

# Start search (docs/dock-behaviour.md, "Start search"): typed into as a
# person types, with SendInput's Unicode characters, so the runner's
# keyboard layout doesn't matter. The results are read with UI Automation
# from the search window's options.
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
namespace KaleoCi {
    public static class Typing {
        [StructLayout(LayoutKind.Sequential)]
        struct KEYBDINPUT { public ushort Vk; public ushort Scan; public uint Flags; public uint Time; public IntPtr Extra; }
        // INPUT is 40 bytes on x64: its union is as big as MOUSEINPUT.
        [StructLayout(LayoutKind.Explicit, Size = 40)]
        struct INPUT { [FieldOffset(0)] public uint Type; [FieldOffset(8)] public KEYBDINPUT Key; }
        [DllImport("user32.dll", SetLastError = true)]
        static extern uint SendInput(uint count, INPUT[] inputs, int size);
        const uint KEYEVENTF_KEYUP = 2, KEYEVENTF_UNICODE = 4;
        public static uint Type(string text) {
            var inputs = new INPUT[text.Length * 2];
            for (int i = 0; i < text.Length; i++) {
                inputs[2 * i].Type = 1;
                inputs[2 * i].Key.Scan = text[i];
                inputs[2 * i].Key.Flags = KEYEVENTF_UNICODE;
                inputs[2 * i + 1].Type = 1;
                inputs[2 * i + 1].Key.Scan = text[i];
                inputs[2 * i + 1].Key.Flags = KEYEVENTF_UNICODE | KEYEVENTF_KEYUP;
            }
            return SendInput((uint)inputs.Length, inputs, Marshal.SizeOf(typeof(INPUT)));
        }
    }
}
'@

function Send-Text([string]$Text) {
    $sent = [KaleoCi.Typing]::Type($Text)
    if ($sent -ne $Text.Length * 2) { throw "typing '$Text': Windows took $sent of $($Text.Length * 2) key events" }
}

function Get-SearchHwnd { Get-Window 'Kaleo Dock search' }

function Get-SearchOptions {
    $hwnd = Get-SearchHwnd
    if ($hwnd -eq [IntPtr]::Zero) { return @() }
    $item = New-Object Windows.Automation.PropertyCondition($Uia::ControlTypeProperty, [Windows.Automation.ControlType]::ListItem)
    return @($Uia::FromHandle($hwnd).FindAll($Tree::Descendants, $item) | ForEach-Object { $_.Current.Name } | Where-Object { $_ -ne '' })
}

# Opens search with its dock button and waits until it is on screen with
# the keyboard: the field has it, so typing goes there.
function Open-Search {
    Click-At (Get-RestCentre '^Search$')
    Wait-Stable { $h = Get-SearchHwnd; $h -ne [IntPtr]::Zero -and (Test-PanelShown $h) -and (Get-Front) -eq $h } 'the Search button opens search with the keyboard' 4000 200
}

function Wait-SearchFirst([string]$Pattern, [string]$What) {
    $script:options = @()
    try {
        Wait-Until -TimeoutMs 3000 -What $What -Condition {
            # @(): one option comes back as a bare string, and [0] of a
            # string is its first character.
            $script:options = @(Get-SearchOptions)
            $script:options.Count -gt 0 -and $script:options[0] -match $Pattern
        } | Out-Null
    } catch {
        throw "$What (options: $($script:options -join ' | '))"
    }
}

$scenarios['search'] = @{
    Apps = @('ProbeB', 'ProbeA')
    Run = {
        param($n)
        $a = Get-Window 'ProbeA 1'
        $b = Get-Window 'ProbeB 1'
        Set-Front $b
        Open-Search
        Send-Text 'ProbeA'
        Wait-SearchFirst '^ProbeA, ' 'ProbeA is the first result'
        Send-Keys ([byte[]](0x0D))
        Wait-Stable { Test-InFront $a } 'Enter brings ProbeA forward' 4000 300
        Expect (-not (Test-PanelShown (Get-SearchHwnd))) 'search closed after Enter'
        Open-Search
        Send-Text '12*(3+4)'
        Wait-SearchFirst '^84, ' 'a row named with 84 for 12*(3+4)'
        Send-Keys ([byte[]](0x1B))
        Wait-Stable { -not (Test-PanelShown (Get-SearchHwnd)) -and (Test-InFront $a) } 'Esc closes search and gives the keyboard back to ProbeA' 4000 300
    }
}

$scenarios['attention'] = @{
    Apps = @('ProbeFlash', 'ProbeA')
    Run = {
        param($n)
        $f = Get-Window 'ProbeFlash 1'
        Set-Front (Get-Window 'ProbeA 1')
        New-Item -ItemType File -Force -Path (Join-Path $work 'ProbeFlash.flash') | Out-Null
        [void](Wait-Button '^ProbeFlash, .*wants attention' 5000)
        Click-App 'ProbeFlash'
        Wait-Stable { Test-InFront $f } 'a click brings the flashing window forward'
        Wait-Stable { $b = Find-Button '^ProbeFlash, '; $null -ne $b -and $b.Current.Name -notmatch 'wants attention' } 'bringing it forward clears attention' 3000 200
    }
}

# A hang is over once the app answers and Windows has swapped its "Ghost"
# stand-in back for the real window. The swap hands the real window the
# front, so a setup that runs before it ends loses the front to it.
function Wait-HangOver([IntPtr]$Hung) {
    Wait-Until -TimeoutMs 15000 -What 'the hung app answering again, its ghost gone' -Condition {
        -not [KaleoCi.Matrix]::IsHungAppWindow($Hung) -and [KaleoCi.Native]::FindWindowW('Ghost', [NullString]::Value) -eq [IntPtr]::Zero
    } | Out-Null
}

$scenarios['hung-app'] = @{
    Apps = @('ProbeA', 'ProbeHang')
    Run = {
        param($n)
        $h = Get-Window 'ProbeHang 1'
        $a = Get-Window 'ProbeA 1'
        $hold = Join-Path $work 'ProbeHang.hold'
        Remove-Item $hold -Force -ErrorAction SilentlyContinue
        Wait-HangOver $h
        Set-Front $a
        # ProbeHang stops answering until the hold is taken away, so the
        # checks below are never cut short; Windows calls it not
        # responding after 5 s.
        New-Item -ItemType File -Force -Path $hold | Out-Null
        New-Item -ItemType File -Force -Path (Join-Path $work 'ProbeHang.hang') | Out-Null
        try {
            Wait-Until -TimeoutMs 9000 -What 'Windows sees ProbeHang as not responding' -Condition { [KaleoCi.Matrix]::IsHungAppWindow($h) } | Out-Null
            Click-App 'ProbeHang'
            for ($i = 0; $i -lt 5; $i++) {
                Expect (Test-DockAnswers) 'the dock answers while the app it clicked is hung'
                Start-Sleep -Milliseconds 200
            }
            $hangButtons = @(Get-DockButtons | Where-Object { $_.Current.Name -match '^ProbeHang' })
            Expect ($hangButtons.Count -eq 1) "the hung app keeps one slot, its ghost none ($(($hangButtons | ForEach-Object { $_.Current.Name }) -join ' | '))"
            # The control: a click on ProbeA's own title bar, with the hung app
            # in front. Whether Windows acts on it says what the dock can do.
            $r = Get-WindowRect $a
            Click-At ([pscustomobject]@{ X = [int](($r.Left + $r.Right) / 2); Y = $r.Top + 12 })
            $windowsActs = $true
            try { Wait-Stable { Test-InFront $a } 'control' 2000 100 } catch { $windowsActs = $false }
            Expect ([KaleoCi.Matrix]::IsHungAppWindow($h)) 'set up: ProbeHang still hung for the dock click'
            # The dock, still during the hang: ProbeA in front minimises, else
            # comes to the front.
            $wasFront = Test-InFront $a
            $atA = Get-RestCentre '^ProbeA, '
            Click-At $atA
            try {
                Wait-Stable { if ($wasFront) { Test-Iconic $a } else { Test-InFront $a } } 'a click on another app acts while one is hung' 2500 100
                $script:hungNote['acted'] = $script:hungNote['acted'] + 1
            } catch {
                if ($windowsActs) {
                    $point = New-Object KaleoCi.Native+POINT
                    $point.X = $atA.X; $point.Y = $atA.Y
                    $under = [KaleoCi.Native]::GetAncestor([KaleoCi.Native]::WindowFromPoint($point), 2) # GA_ROOT
                    Write-Host "    in front: $(Describe (Get-Front)); under ProbeA's icon: $(Describe $under)"
                    throw
                }
                # Windows itself ignored a click on a window while the hung app
                # had the front, so no shell button could act either. Once the
                # hang ends the dock must act at once.
                $script:hungNote['windows-ignored'] = $script:hungNote['windows-ignored'] + 1
                Remove-Item $hold -Force -ErrorAction SilentlyContinue
                Wait-HangOver $h
                Set-Front $a
                Click-App 'ProbeA'
                Wait-Stable { Test-Iconic $a } 'a click acts as soon as the hang ends' 2500 100
            }
        } finally {
            Remove-Item $hold -Force -ErrorAction SilentlyContinue
        }
        Move-Pointer 0 0
    }
}

$scenarios['store-app'] = @{
    Apps = @('ProbeA')
    Run = {
        param($n)
        $frame = Get-StoreAppWindow
        if ($frame -eq [IntPtr]::Zero -or -not [KaleoCi.Matrix]::IsWindow($frame)) { throw "$($storeApp.Name) is not open" }
        Set-Front $frame
        $since = Get-LogLength
        $at = Get-RestCentre "^$($storeApp.Name), "
        $before = Describe (Get-Front)
        $under = Describe (Get-WindowAtPoint $at.X $at.Y)
        Click-At $at
        try {
            Wait-Stable { Test-Iconic $frame } "a click minimises $($storeApp.Name)"
        } catch {
            $clicks = @((Read-LogSince $since) -split "`n" | Where-Object { $_ -match 'apps: click' })
            throw "$($_.Exception.Message); in front before the click: $before; under the click: $under; clicks the dock logged: $($clicks.Count)"
        }
        Click-App $storeApp.Name
        Wait-Stable { Test-InFront $frame } "a click brings $($storeApp.Name) back"
    }
}

# --- Dragging --------------------------------------------------------------

$script:leftHeld = $false
function Press-Left { [KaleoCi.Native]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero); $script:leftHeld = $true }
function Release-Left { [KaleoCi.Native]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero); $script:leftHeld = $false }

# After a failed run: a button still held would drag whatever comes next.
# Off the dock first, so letting go there cancels instead of dropping.
function Reset-Pointer {
    if (-not $script:leftHeld) { return }
    Send-PointerTo 0 0
    Start-Sleep -Milliseconds 50
    Release-Left
}

# Presses at $From, moves through each point of $Path in $Steps moves of
# $StepMs, and lets go at the end unless -Hold.
function Drag-Pointer($From, [object[]]$Path, [int]$Steps = 8, [int]$StepMs = 16, [switch]$Hold) {
    Move-Pointer $From.X $From.Y
    # Exactly on the point, so a wobble is measured from where it presses.
    Send-PointerTo $From.X $From.Y
    Start-Sleep -Milliseconds 100
    Press-Left
    $at = $From
    foreach ($to in $Path) {
        for ($i = 1; $i -le $Steps; $i++) {
            Send-PointerTo ([int]($at.X + ($to.X - $at.X) * $i / $Steps)) ([int]($at.Y + ($to.Y - $at.Y) * $i / $Steps))
            Start-Sleep -Milliseconds $StepMs
        }
        $at = $to
    }
    if (-not $Hold) {
        Start-Sleep -Milliseconds 80
        Release-Left
    }
}

function Get-AppName($Button) { $Button.Current.Name -replace ',.*$', '' }

# The axis the dock's apps are laid out along: X, or Y on a side edge.
function Get-Along { if ((Get-DockEdge) -in 'left', 'right') { 'Y' } else { 'X' } }

# The test apps in the order the dock draws them, the pointer away and the
# icons at rest. The order Narrator reads (the UI Automation tree) must be
# the same.
function Get-ProbeOrder {
    Move-Pointer 0 0
    $last = $null
    $along = Get-Along
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt 3000) {
        $buttons = @(Get-DockButtons | Where-Object { $_.Current.Name -match '^Probe' })
        $drawn = @($buttons | Sort-Object { $_.Current.BoundingRectangle.$along })
        $now = ($drawn | ForEach-Object { "$(Get-AppName $_)@$([int]$_.Current.BoundingRectangle.$along)" }) -join ' '
        if ($now -eq $last) {
            $read = @($buttons | ForEach-Object { Get-AppName $_ }) -join ' '
            $shown = @($drawn | ForEach-Object { Get-AppName $_ })
            if ($read -ne ($shown -join ' ')) { throw "Narrator's order ($read) is not the order drawn ($($shown -join ' '))" }
            return $shown
        }
        $last = $now
        Start-Sleep -Milliseconds 60
    }
    throw 'the test apps never came to rest'
}

function Get-PinnedProbes {
    $settings = Get-Content (Join-Path $script:DataDir 'settings.json') -Raw | ConvertFrom-Json
    @($settings.apps.pinned | Where-Object { $_.name -match '^Probe' } | ForEach-Object { $_.name })
}

# $List with $Name moved to sit just before ($Side -1) or after ($Side 1) $Next.
function Move-InList([string[]]$List, [string]$Name, [string]$Next, [int]$Side) {
    $rest = [Collections.Generic.List[string]]@($List | Where-Object { $_ -ne $Name })
    $at = $rest.IndexOf($Next) + $(if ($Side -gt 0) { 1 } else { 0 })
    $rest.Insert($at, $Name)
    return @($rest)
}

# Drags $Name to sit before ($Side -1) or after ($Side 1) $Next: its icon's
# centre lands a third of a slot to that side of $Next's.
function Drag-App([string]$Name, [string]$Next, [int]$Side, [int]$Steps = 8, [int]$StepMs = 16, [switch]$Hold) {
    $from = Get-RestCentre "^$Name, "
    $target = Get-RestCentre "^$Next, "
    $pitch = Get-Pitch
    $to = [pscustomobject]@{ X = $target.X; Y = $target.Y }
    $along = Get-Along
    $to.$along = [int]($target.$along + $Side * $pitch / 3)
    Drag-Pointer $from @($to) -Steps $Steps -StepMs $StepMs -Hold:$Hold
    return $to
}

# The distance between two neighbouring apps' centres, at rest.
function Get-Pitch {
    $order = Get-ProbeOrder
    $a = Get-RestCentre "^$($order[0]), "
    $b = Get-RestCentre "^$($order[1]), "
    $along = Get-Along
    return [math]::Abs($b.$along - $a.$along)
}

# After a drop, every app springs from where it was drawn to its new place
# (about 300 ms). UI Automation can report the spring's start for a while,
# so a check right after a drop waits up to $SettleMs for the order. The
# dock must still end in exactly that order.
function Expect-Order([string[]]$Want, [string]$What, [int]$SettleMs = 0) {
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $have = Get-ProbeOrder
    while ((($have -join ' ') -ne ($Want -join ' ')) -and $sw.ElapsedMilliseconds -lt $SettleMs) {
        Start-Sleep -Milliseconds 100
        $have = Get-ProbeOrder
    }
    Expect (($have -join ' ') -eq ($Want -join ' ')) "$What`: the dock shows $($have -join ' '), expected $($Want -join ' ') (waited $($sw.ElapsedMilliseconds) ms)"
    if ($SettleMs -gt 0 -and $sw.ElapsedMilliseconds -gt 400) { Write-Host "    $What`: settled after $($sw.ElapsedMilliseconds) ms" }
}

# Waits for the drag's log line and returns it.
function Wait-DragLog([long]$Since, [string]$Name, [string]$Result) {
    $pattern = "(?i)apps: drag.*$Name.*result=`"?$Result"
    try {
        Wait-Until -TimeoutMs 4000 -What "drag log $Name $Result" -Condition { (Read-LogSince $Since) -match $pattern } | Out-Null
    } catch {
        $seen = ((Read-LogSince $Since) -split "`n" | Where-Object { $_ -match 'apps: drag|drag: ' }) -join ' / '
        throw "no '$Result' drag log for $Name (drag lines: $seen)"
    }
    return ((Read-LogSince $Since) -split "`n" | Where-Object { $_ -match $pattern } | Select-Object -Last 1).Trim()
}

function Get-DragLines([long]$Since) { @((Read-LogSince $Since) -split "`n" | Where-Object { $_ -match 'apps: drag' }) }

function Set-Pinned([string]$Name, [bool]$On) {
    $at = Get-RestCentre "^$Name, "
    [void](Open-ContextMenu $at.X $at.Y)
    Invoke-MenuItem $(if ($On) { 'Pin to dock' } else { 'Unpin from dock' })
    Wait-Until -TimeoutMs 5000 -What "$Name $(if ($On) { 'pinned' } else { 'unpinned' })" -Condition {
        (@(Get-PinnedProbes) -contains $Name) -eq $On
    } | Out-Null
}

# Started again, as far as start-up goes: the tooltip's window is the last
# one it makes (after the previews' and the menus'), each in turn on the
# dock's main thread.
function Restart-Dock {
    Stop-Dock $dock $script:run.Process
    $since = Get-LogLength
    $env:KALEO_LOG = 'debug'
    $script:run = Start-Dock $dock
    Remove-Item Env:\KALEO_LOG -ErrorAction SilentlyContinue
    Wait-Until -TimeoutMs 10000 -What 'every window made after a restart' -Condition { (Read-LogSince $since) -match 'tooltips ready' } | Out-Null
}

$scenarios['drag-reorder-restart'] = @{
    Apps = @('ProbeA', 'ProbeB', 'ProbeFlash')
    Setup = { foreach ($name in 'ProbeA', 'ProbeB', 'ProbeFlash') { Set-Pinned $name $true } }
    Cleanup = { foreach ($name in 'ProbeA', 'ProbeB', 'ProbeFlash') { Set-Pinned $name $false } }
    Run = {
        param($n)
        $order = Get-ProbeOrder
        Expect (((Get-PinnedProbes) -join ' ') -eq ($order -join ' ')) "pins saved as $((Get-PinnedProbes) -join ' '), dock shows $($order -join ' ')"
        # The middle one to the front, the first to the end, the last to the front.
        $move = @(@(1, 0, -1), @(0, 2, 1), @(2, 0, -1))[$n % 3]
        $name, $next, $side = $order[$move[0]], $order[$move[1]], $move[2]
        $want = Move-InList $order $name $next $side
        $since = Get-LogLength
        [void](Drag-App $name $next $side)
        $line = Wait-DragLog $since $name 'moved'
        Expect ($line -match 'pins_saved=true') "the new pin order is saved ($line)"
        Expect-Order $want "after dragging $name" 1000
        Expect (((Get-PinnedProbes) -join ' ') -eq ($want -join ' ')) "settings.json has $((Get-PinnedProbes) -join ' '), expected $($want -join ' ')"
        Restart-Dock
        foreach ($probe in $want) { [void](Wait-Button "^$probe, ") }
        Expect-Order $want 'after a restart'
    }
}

$scenarios['drag-unpinned-between-pins'] = @{
    Apps = @('ProbeA', 'ProbeB')
    Setup = { foreach ($name in 'ProbeA', 'ProbeB') { Set-Pinned $name $true } }
    Cleanup = { foreach ($name in 'ProbeA', 'ProbeB') { Set-Pinned $name $false } }
    Run = {
        param($n)
        $flash = Start-Probe 'ProbeFlash'
        try {
            # A newly running app that is not pinned comes last.
            Expect-Order @('ProbeA', 'ProbeB', 'ProbeFlash') 'ProbeFlash opens after the pins'
            $since = Get-LogLength
            if ($n % 2 -eq 0) { [void](Drag-App 'ProbeFlash' 'ProbeB' -1) } else { [void](Drag-App 'ProbeFlash' 'ProbeA' 1) }
            $line = Wait-DragLog $since 'ProbeFlash' 'moved'
            Expect ($line -match 'pins_saved=false') "moving an app that is not pinned saves no pins ($line)"
            $between = @('ProbeA', 'ProbeFlash', 'ProbeB')
            Expect-Order $between 'ProbeFlash dropped between the pins' 1000
            Expect (((Get-PinnedProbes) -join ' ') -eq 'ProbeA ProbeB') "the pins are unchanged ($((Get-PinnedProbes) -join ' '))"
            # It keeps its place while it runs, whatever comes to the front.
            Set-Front (Get-Window 'ProbeB 1')
            Set-Front (Get-Window 'ProbeFlash 1')
            Expect-Order $between 'ProbeFlash keeps its place while it runs'
            if ($n % 5 -eq 0) {
                # Pinning keeps it where it is; unpinning it while it runs too.
                Set-Pinned 'ProbeFlash' $true
                Expect (((Get-PinnedProbes) -join ' ') -eq ($between -join ' ')) "pinned where it is ($((Get-PinnedProbes) -join ' '))"
                Expect-Order $between 'pinning ProbeFlash keeps it in place'
                Set-Pinned 'ProbeFlash' $false
                Expect-Order $between 'unpinning a running ProbeFlash keeps it in place'
            }
        } finally {
            $flash | Stop-Process -Force -ErrorAction SilentlyContinue
        }
        Wait-Until -TimeoutMs 8000 -What 'ProbeFlash leaves the dock' -Condition { $null -eq (Find-Button '^ProbeFlash, ') } | Out-Null
        Expect-Order @('ProbeA', 'ProbeB') 'after ProbeFlash closes'
    }
}

$scenarios['drag-esc'] = @{
    Apps = @('ProbeA', 'ProbeB', 'ProbeTwo')
    Run = {
        param($n)
        $a = Get-Window 'ProbeA 1'
        Set-Front $a
        $order = Get-ProbeOrder
        $name = $order[$n % 3]
        $next = if ($name -eq $order[2]) { $order[0] } else { $order[2] }
        $side = if ($name -eq $order[2]) { -1 } else { 1 }
        $since = Get-LogLength
        [void](Drag-App $name $next $side -Hold)
        try {
            Start-Sleep -Milliseconds 150
            Send-Keys ([byte[]](0x1B))
            [void](Wait-DragLog $since $name 'cancelled')
            Expect ((Read-LogSince $since) -match 'drag: Esc pressed') 'the dock caught Esc'
            # Letting go after Esc is not a drop, and not a click.
            Start-Sleep -Milliseconds 100
        } finally {
            Release-Left
        }
        Start-Sleep -Milliseconds 300
        Expect-Order $order 'Esc puts the app back' 1000
        $lines = Get-DragLines $since
        Expect ($lines.Count -eq 1) "one drag, cancelled ($($lines -join ' / '))"
        Wait-Stable { Test-InFront $a } 'the window in front is untouched'
        # The dock holds Esc only during a drag: the next Esc is not caught.
        $after = Get-LogLength
        Send-Keys ([byte[]](0x1B))
        Start-Sleep -Milliseconds 300
        Expect (-not ((Read-LogSince $after) -match 'drag: Esc pressed')) 'Esc is let go after the drag'
        Close-PreviewsAndMenus
    }
}

$scenarios['drag-outside'] = @{
    Apps = @('ProbeA', 'ProbeB', 'ProbeTwo')
    Run = {
        param($n)
        $a = Get-Window 'ProbeA 1'
        Set-Front $a
        $order = Get-ProbeOrder
        $name = $order[$n % 3]
        $from = Get-RestCentre "^$name, "
        $pitch = Get-Pitch
        # Above the dock, or past the end of the dock's window along it (the
        # glass can span most of the screen; past its last app is still on it).
        $dockRight = (Get-DockWindowRect).Right
        $screenRight = [KaleoCi.Native]::GetSystemMetrics(0)
        Expect ($dockRight -le $screenRight - 16) "room beside the dock to drop (dock ends at $dockRight, screen at $screenRight)"
        $off = if ($n % 2 -eq 0) { [pscustomobject]@{ X = $from.X; Y = $from.Y - 200 } } else { [pscustomobject]@{ X = [int](($dockRight + $screenRight) / 2); Y = $from.Y } }
        $before = @(Get-Process ProbeA, ProbeB, ProbeTwo).Count
        $rest = @{}
        foreach ($other in $order) { $rest[$other] = (Get-RestCentre "^$other, ").X }
        $since = Get-LogLength
        Drag-Pointer $from @([pscustomobject]@{ X = $from.X + $pitch; Y = $from.Y }, $off) -Hold
        try {
            # Figma 682:56984: off the dock the icon follows the pointer in
            # its faded tile, "Let go to cancel" under it; its old place in
            # the dock stays open and the others are back at rest.
            Wait-Until -TimeoutMs 2000 -What 'the dragged icon by the pointer' -Condition { Test-FlyoutShown } | Out-Null
            $scale = [KaleoCi.Native]::GetDpiForWindow((Get-DockHwnd)) / 96
            $tile = [int][math]::Round(48 * $scale)
            $hold = [int][math]::Round(30 * $scale)
            $g = Get-WindowRect (Get-FlyoutHwnd)
            $heldX = $g.Left + [int](($g.Right - $g.Left - $tile) / 2) + $hold
            $heldY = $g.Top + $hold
            Expect ([math]::Abs($heldX - $off.X) -le 2 -and [math]::Abs($heldY - $off.Y) -le 2) "the tile is held at the pointer (held at $heldX,$heldY; pointer $($off.X),$($off.Y))"
            Expect ((Read-LogSince $since) -match 'drag: off the dock, the icon follows the pointer') 'the core logged the icon off the dock'
            # It follows: a move of 40 px takes the window with it. Up, away
            # from the dock: beside the dock, a move along it can land back on
            # the dock's window past its last app, which is a drop there.
            $further = [pscustomobject]@{ X = $off.X; Y = $off.Y - 40 }
            Send-PointerTo $further.X $further.Y
            Wait-Until -TimeoutMs 1000 -What 'the tile following the pointer' -Condition { $r = Get-WindowRect (Get-FlyoutHwnd); $r.Top -eq $g.Top - 40 -and $r.Left -eq $g.Left } | Out-Null
            Start-Sleep -Milliseconds 350
            $band = Get-Band
            Expect ((Find-Drawn $band $name).Width -eq 0) "$name is not drawn in the dock while it is off it"
            foreach ($other in $order | Where-Object { $_ -ne $name }) {
                $drawn = Find-Drawn $band $other
                Expect ([math]::Abs($drawn.Centre - $rest[$other]) -le 2) "$other is back at its place, leaving $name's open (drawn at $($drawn.Centre), rests at $($rest[$other]))"
            }
        } finally {
            Start-Sleep -Milliseconds 80
            Release-Left
        }
        $line = Wait-DragLog $since $name 'cancelled'
        Expect ($line -match 'Outside') "the drop is off the dock ($line)"
        Wait-Until -TimeoutMs 1000 -What 'the dragged icon gone' -Condition { -not [KaleoCi.Native]::IsWindowVisible((Get-FlyoutHwnd)) } | Out-Null
        Expect-Order $order 'a drop off the dock puts the app back' 1000
        Expect ((Get-DragLines $since).Count -eq 1) 'one drag'
        Expect (@(Get-Process ProbeA, ProbeB, ProbeTwo).Count -eq $before) 'nothing started'
        Wait-Stable { Test-InFront $a } 'the window in front is untouched'
        Close-PreviewsAndMenus
    }
}

$scenarios['drag-windows-churn'] = @{
    Apps = @('ProbeA', 'ProbeB', 'ProbeChurn')
    Run = {
        param($n)
        $order = Get-ProbeOrder
        $before = @(Get-Process ProbeChurn).Count
        # ProbeChurn's second window comes and goes every 400 ms; the drag
        # takes over a second.
        $next, $side = if ($order[0] -eq 'ProbeChurn') { $order[2], 1 } else { $order[0], -1 }
        $want = Move-InList $order 'ProbeChurn' $next $side
        $since = Get-LogLength
        [void](Drag-App 'ProbeChurn' $next $side -Steps (20 + 4 * ($n % 5)) -StepMs 50)
        [void](Wait-DragLog $since 'ProbeChurn' 'moved')
        Expect-Order $want 'ProbeChurn dropped while its windows came and went' 1000
        Expect (Test-DockAnswers) 'the dock answers'
        Expect (@(Get-Process ProbeChurn).Count -eq $before) 'no copy started'
        Expect ((Get-Front) -ne (Get-DockHwnd)) "the dock never takes the front (in front: $(Describe (Get-Front)))"
        Close-PreviewsAndMenus
    }
}

# Where the dock draws a test app's icon along the dock, from the screen:
# the centre and width of its colour in the dock's window (whose room for
# magnified icons shows while the pointer is on it; previews open outside it).
function Get-Band([switch]$Keep) {
    $dock = Get-DockWindowRect
    $bitmap = New-Object Drawing.Bitmap ($dock.Right - $dock.Left), ($dock.Bottom - $dock.Top)
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    $graphics.CopyFromScreen($dock.Left, $dock.Top, 0, 0, $bitmap.Size)
    $graphics.Dispose()
    $area = New-Object Drawing.Rectangle 0, 0, $bitmap.Width, $bitmap.Height
    $data = $bitmap.LockBits($area, [Drawing.Imaging.ImageLockMode]::ReadOnly, [Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $bytes = New-Object byte[] ($data.Stride * $data.Height)
    [Runtime.InteropServices.Marshal]::Copy($data.Scan0, $bytes, 0, $bytes.Length)
    $band = [pscustomobject]@{ Bytes = $bytes; Width = $bitmap.Width; Height = $bitmap.Height; Stride = $data.Stride; Left = $dock.Left; Png = $null; Rect = "$($dock.Left),$($dock.Top),$($dock.Right),$($dock.Bottom)" }
    $bitmap.UnlockBits($data)
    if ($Keep) {
        $png = New-Object IO.MemoryStream
        $bitmap.Save($png, [Drawing.Imaging.ImageFormat]::Png)
        $band.Png = [Convert]::ToBase64String($png.ToArray())
    }
    $bitmap.Dispose()
    return $band
}

# A screenshot into the log, as the design job writes them (KALEO_SHOT
# lines), for a failure that needs to be seen.
function Write-Shot([string]$Name, [string]$Png) {
    $size = 12000
    $count = [Math]::Ceiling($Png.Length / $size)
    for ($i = 0; $i -lt $count; $i++) {
        Write-Host "KALEO_SHOT $Name $($i + 1)/$count $($Png.Substring($i * $size, [Math]::Min($size, $Png.Length - $i * $size)))"
    }
}

function Find-Drawn($Band, [string]$Name) {
    $c = $probes[$Name].Colour
    $x = [KaleoCi.Pixels]::Extent($Band.Bytes, $Band.Width, $Band.Height, $Band.Stride, $c[0], $c[1], $c[2], 40, 6)
    if ($x[0] -lt 0) { return [pscustomobject]@{ Centre = [double]::NaN; Width = 0 } }
    return [pscustomobject]@{ Centre = $Band.Left + ($x[0] + $x[1]) / 2; Width = $x[1] - $x[0] + 1 }
}

# The call stacks of the threads behind the dock's windows (its own and
# its web view's), when the Windows debugger is on the runner. It looks
# without stopping the dock (-pvr) and gets a minute per thread.
function Get-DockStacks([IntPtr]$Dock) {
    $cdb = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\Debuggers\x64\cdb.exe'
    if (-not (Test-Path $cdb)) { return 'no debugger on this runner' }
    $stacks = foreach ($thread in [KaleoCi.Answers]::Threads($Dock)) {
        $out = Join-Path $env:TEMP "kaleo-stack-$($thread[1]).txt"
        $debugger = Start-Process -FilePath $cdb -NoNewWindow -PassThru -RedirectStandardOutput $out -ArgumentList '-pvr', '-p', $thread[0], '-y', 'srv*https://msdl.microsoft.com/download/symbols', '-c', "`"~~[0n$($thread[1])]s; kcn 25; qd`""
        if (-not $debugger.WaitForExit(60000)) { $debugger.Kill() }
        $frames = @(Get-Content $out -ErrorAction SilentlyContinue | Where-Object { $_ -match '^[0-9a-f]{2} ' } | ForEach-Object { ($_ -replace '^[0-9a-f]{2} ', '').Trim() })
        "thread $($thread[1]): $($frames -join ' < ')"
    }
    return $stacks -join ' | '
}

# A held drag drawn behind the pointer: where the pointer really is, which
# of the dock's windows answer and what their threads are doing, their
# stacks, then how long until the dock draws the icon under the pointer.
# The run fails either way; this says whether the dock stopped (and in
# which thread, on which call) or drew the drag wrong.
function Get-DragStall([string]$Name, [int]$Pitch) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $real = [KaleoCi.Answers]::Pointer()
    $dock = Get-DockHwnd
    if ($dock -eq [IntPtr]::Zero) { return "the pointer is really at $($real[0]),$($real[1]); the dock's window is gone" }
    $windows = [KaleoCi.Answers]::Describe($dock)
    $stacks = Get-DockStacks $dock
    $caught = 'not within 15 s more'
    $until = $clock.ElapsedMilliseconds + 15000
    while ($clock.ElapsedMilliseconds -lt $until) {
        $x = [KaleoCi.Answers]::Pointer()[0]
        if ((Test-DockAnswers) -and [math]::Abs((Find-Drawn (Get-Band) $Name).Centre - $x) -le $Pitch / 4) {
            $caught = "$($clock.ElapsedMilliseconds) ms after the check gave up"
            break
        }
        Start-Sleep -Milliseconds 100
    }
    return "the pointer is really at $($real[0]),$($real[1]); the dock's windows: $windows; stacks: $stacks; the icon was drawn under the pointer $caught"
}

# Windows' animation effects (SPI_GETCLIENTAREAANIMATION): off, the dock
# follows reduced motion and does not magnify.
$scenarios['drag-magnify'] = @{
    Apps = @('ProbeA', 'ProbeB', 'ProbeTwo', 'ProbeFlash')
    # The runner may have animation effects off; magnify needs them on. A
    # fresh start reads them for certain.
    Setup = {
        $script:animationWas = Get-AnimationEffects
        if (-not $script:animationWas) {
            Set-AnimationEffects $true
            Write-Host "  note: animation effects are off on this runner (so the dock does not magnify); turned on for this scenario, Windows now reads $(Get-AnimationEffects)"
            # A fresh WebView2 reads the setting: wait until the dock's
            # browser processes are gone before it starts again.
            Stop-Dock $dock $script:run.Process
            $exitCode = try { '{0:x}' -f $script:run.Process.ExitCode } catch { 'unknown' }
            $browsers = { @(Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe'" | Where-Object CommandLine -match 'KaleoDock') }
            $gone = [Diagnostics.Stopwatch]::StartNew()
            while ((& $browsers).Count -and $gone.ElapsedMilliseconds -lt 15000) { Start-Sleep -Milliseconds 100 }
            $left = & $browsers
            if ($left.Count) {
                # Which ones stayed, and whether they go at all.
                $names = ($left | ForEach-Object {
                        $type = if ($_.CommandLine -match '--type=(\S+)') { $Matches[1] } else { 'browser' }
                        "$($_.ProcessId) $type (parent $($_.ParentProcessId), started $($_.CreationDate.ToString('HH:mm:ss.fff')))"
                    }) -join '; '
                while ((& $browsers).Count -and $gone.ElapsedMilliseconds -lt 120000) { Start-Sleep -Milliseconds 250 }
                $after = if ((& $browsers).Count) { 'still there after 120 s' } else { "gone after $($gone.ElapsedMilliseconds) ms" }
                throw "the dock's WebView2 processes outlived it (the dock ended with 0x$exitCode): $names; $after"
            }
            $since = Get-LogLength
            $env:KALEO_LOG = 'debug'
            $script:run = Start-Dock $dock
            Remove-Item Env:\KALEO_LOG -ErrorAction SilentlyContinue
            Wait-Until -TimeoutMs 10000 -What 'every window made after a restart' -Condition { (Read-LogSince $since) -match 'tooltips ready' } | Out-Null
            foreach ($name in 'ProbeA', 'ProbeB', 'ProbeTwo', 'ProbeFlash') { [void](Wait-Button "^$name, ") }
        }
        # Magnify must now be on, or no run can say anything.
        $over = Get-RestCentre '^ProbeA, '
        $restBand = Get-Band -Keep
        $rest = Find-Drawn $restBand 'ProbeA'
        Move-Pointer $over.X $over.Y
        $script:hover = $null
        $script:polls = New-Object Collections.Generic.List[object]
        $clock = [Diagnostics.Stopwatch]::StartNew()
        try {
            Wait-Until -TimeoutMs 3000 -What 'magnify' -Condition {
                $band = Get-Band -Keep
                $script:polls.Add([pscustomobject]@{ Ms = $clock.ElapsedMilliseconds; Band = $band })
                $script:hover = Find-Drawn $band 'ProbeA'
                $script:hover.Width -ge $rest.Width * 1.15
            } | Out-Null
        } catch {
            Write-Host "  magnify check: pointer at $($over.X),$($over.Y); rest band $($restBand.Rect)"
            Write-Shot 'magnify-0-rest' $restBand.Png
            foreach ($poll in ($script:polls | Select-Object -First 4)) {
                Write-Host "  poll at $($poll.Ms) ms: band $($poll.Band.Rect), ProbeA $((Find-Drawn $poll.Band 'ProbeA').Width) px"
                Write-Shot "magnify-$($poll.Ms)" $poll.Band.Png
            }
            $motion = ((Read-LogSince 0) -split "`n" | Where-Object { $_ -match 'motion: ' } | Select-Object -Last 2 | ForEach-Object { $_.Trim() }) -join ' / '
            throw "magnify is still off with animation effects on (Windows reads $(Get-AnimationEffects); ProbeA $($script:hover.Width) px under the pointer, $($rest.Width) px at rest; the dock says: $motion)"
        } finally {
            Move-Pointer 0 0
        }
    }
    Cleanup = { if (-not $script:animationWas) { Set-AnimationEffects $false } }
    Run = {
        param($n)
        $order = Get-ProbeOrder
        $name, $neighbour = $order[0], $order[1]
        $want = Move-InList $order $name $order[2] 1
        $pitch = Get-Pitch
        # The last run's drop may still be settling (an icon drawn twice
        # reads a few slots wide): the rest picture is the one where each
        # icon is drawn once, no wider than a slot.
        try {
            Wait-Until -TimeoutMs 3000 -What 'the dock at rest' -Condition {
                $script:rest = Get-Band
                $d = Find-Drawn $script:rest $name
                $b = Find-Drawn $script:rest $neighbour
                $d.Width -gt 0 -and $d.Width -le $pitch -and $b.Width -gt 0 -and $b.Width -le $pitch
            } | Out-Null
        } catch {}
        $rest = $script:rest
        $restDragged = Find-Drawn $rest $name
        $restNeighbour = Find-Drawn $rest $neighbour
        Expect ($restNeighbour.Width -gt 0 -and $restDragged.Width -gt 0 -and $restNeighbour.Width -le $pitch -and $restDragged.Width -le $pitch) "$name and $neighbour are drawn once each at rest ($($restDragged.Width) and $($restNeighbour.Width) px, a slot is $pitch px)"
        # Magnify is on: the icon under a resting pointer grows.
        $over = Get-RestCentre "^$neighbour, "
        Move-Pointer $over.X $over.Y
        $script:hover = $null
        try {
            Wait-Until -TimeoutMs 2000 -What 'magnify' -Condition {
                $script:hover = Find-Drawn (Get-Band) $neighbour
                $script:hover.Width -ge $restNeighbour.Width * 1.15
            } | Out-Null
        } catch {
            throw "magnify is not on ($neighbour is $($script:hover.Width) px wide under the pointer, $($restNeighbour.Width) px at rest)"
        }
        $since = Get-LogLength
        # Slowly, so the icons under the pointer grow as it passes.
        $at = Drag-App $name $order[2] 1 -Steps 30 -StepMs 25 -Hold
        $script:dragged = $null
        $script:slid = $null
        try {
            try {
                Wait-Until -TimeoutMs 2000 -What 'the drag drawn' -Condition {
                    $band = Get-Band
                    $script:dragged = Find-Drawn $band $name
                    $script:slid = Find-Drawn $band $neighbour
                    [math]::Abs($script:dragged.Centre - $at.X) -le $pitch / 4 -and ($script:slid.Centre - $restNeighbour.Centre) -le -$pitch / 2
                } | Out-Null
            } catch {
                $what = "while held: $name drawn at $($script:dragged.Centre) (pointer sent to $($at.X), at rest $($restDragged.Centre)); $neighbour drawn at $($script:slid.Centre) (at rest $($restNeighbour.Centre)); a slot is $pitch px"
                throw "$what; $(Get-DragStall $name $pitch)"
            }
        } finally {
            Release-Left
        }
        [void](Wait-DragLog $since $name 'moved')
        Expect-Order $want 'the app lands where the slot opened' 1000
        Close-PreviewsAndMenus
    }
}

$scenarios['click-wobble'] = @{
    Apps = @('ProbeB', 'ProbeA')
    Run = {
        param($n)
        $a = Get-Window 'ProbeA 1'
        Set-Front $a
        $order = Get-ProbeOrder
        $threshold = [math]::Min([KaleoCi.Native]::GetSystemMetrics(68), [KaleoCi.Native]::GetSystemMetrics(69)) # SM_CXDRAG, SM_CYDRAG
        # 1 px up to 2 short of the threshold (absolute moves round to a pixel).
        $wobble = 1 + ($n % [math]::Max(1, $threshold - 2))
        $at = Get-RestCentre '^ProbeA, '
        $since = Get-LogLength
        $path = @(
            [pscustomobject]@{ X = $at.X + $wobble; Y = $at.Y },
            [pscustomobject]@{ X = $at.X - $wobble; Y = $at.Y + $wobble },
            [pscustomobject]@{ X = $at.X; Y = $at.Y - $wobble },
            [pscustomobject]@{ X = $at.X + $wobble; Y = $at.Y + $wobble }
        )
        Drag-Pointer $at $path -Steps 2
        Wait-Stable { Test-Iconic $a } "a press that wobbled $wobble px is a click: ProbeA minimised"
        Expect ((Get-DragLines $since).Count -eq 0) "no drag ($((Get-DragLines $since) -join ' / '))"
        Expect-Order $order 'nothing moved'
        Click-App 'ProbeA'
        Wait-Stable { Test-InFront $a } 'ProbeA back in front'
    }
}

# A Store app's window is the frame Windows draws around it.
function Get-StoreAppWindow { [KaleoCi.Native]::FindWindowW('ApplicationFrameWindow', $storeApp.Name) }

function Test-StartOpen { [KaleoCi.StartMenu]::IsOpen() }

# Start must stay shut for a whole second after a Windows shortcut the dock
# took: a lone Windows key release reaching Windows opens it a few hundred
# ms later, so one look at once would miss it.
function Expect-StartShut([string]$After) {
    $until = [DateTime]::UtcNow.AddMilliseconds(1000)
    while ([DateTime]::UtcNow -lt $until) {
        Expect (-not (Test-StartOpen)) "Start opened after $After ($([KaleoCi.StartMenu]::Describe()))"
        Start-Sleep -Milliseconds 25
    }
}

# Presses `Keys` in order and lets go in reverse, $GapMs between each event:
# 0 is a burst (a macro key, AutoHotkey or a Stream Deck), 40 a person.
function Send-KeysPaced([byte[]]$Keys, [int]$GapMs) {
    $extended = { param($key) if ($key -eq 0x5B -or ($key -ge 0x25 -and $key -le 0x28)) { 1 } else { 0 } }
    foreach ($key in $Keys) {
        [KaleoCi.Matrix]::keybd_event($key, 0, (& $extended $key), [UIntPtr]::Zero)
        if ($GapMs) { Start-Sleep -Milliseconds $GapMs }
    }
    $up = [byte[]]$Keys.Clone()
    [array]::Reverse($up)
    foreach ($key in $up) {
        [KaleoCi.Matrix]::keybd_event($key, 0, ((& $extended $key) -bor 2), [UIntPtr]::Zero)
        if ($GapMs) { Start-Sleep -Milliseconds $GapMs }
    }
}

# After a failed run: Start left open would keep every later window from
# the front, so one failure would fail the rest. Esc closes it.
function Close-Start {
    $shell = 'StartMenuExperienceHost', 'SearchHost'
    if (-not (Test-StartOpen) -and $shell -notcontains (Get-ProcessName (Get-Front))) { return }
    Write-Host "    shell windows: $([KaleoCi.StartMenu]::Describe())"
    Send-Keys ([byte[]](0x1B))
    try {
        Wait-Until -TimeoutMs 3000 -What 'Start closed' -Condition { -not (Test-StartOpen) -and $shell -notcontains (Get-ProcessName (Get-Front)) } | Out-Null
    } catch { Write-Host "    Start stayed open after Esc: $([KaleoCi.StartMenu]::Describe())" }
}

function Close-PreviewsAndMenus {
    Move-Pointer 0 0
    if ([KaleoCi.Native]::IsWindowVisible((Get-MenuWindow))) { Send-Keys ([byte[]](0x1B)) }
    try { Wait-Until -TimeoutMs 3000 -What 'previews and menus closed' -Condition { -not (Test-PreviewsShown) -and -not [KaleoCi.Native]::IsWindowVisible((Get-MenuWindow)) } | Out-Null } catch {}
}

# --- Run -------------------------------------------------------------------

# What gets past the dock's keyboard hook. This hook goes in before the
# dock starts, so Windows calls it after the dock's: it sees only the keys
# the dock let by (and the dock's own, marked), with the Windows, Alt,
# Shift and Ctrl state as Windows has it then. Printed when a Windows-key
# scenario fails, to tell "the dock passed the key on" from "the dock was
# never asked". The keys are the test's own; the dock itself logs none.
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Threading;
namespace KaleoCi {
public static class PassedKeys {
    [StructLayout(LayoutKind.Sequential)]
    struct KbdLl { public uint Vk, Scan, Flags, Time; public UIntPtr Extra; }
    [StructLayout(LayoutKind.Sequential)]
    struct Msg { public IntPtr Hwnd; public uint Message; public IntPtr W, L; public uint Time; public int X, Y; }
    delegate IntPtr HookProc(int code, IntPtr w, IntPtr l);
    [DllImport("user32.dll", SetLastError = true)] static extern IntPtr SetWindowsHookExW(int id, HookProc proc, IntPtr module, uint thread);
    [DllImport("user32.dll")] static extern IntPtr CallNextHookEx(IntPtr hook, int code, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] static extern int GetMessageW(out Msg msg, IntPtr hwnd, uint min, uint max);
    [DllImport("user32.dll")] static extern short GetAsyncKeyState(int vk);
    [DllImport("kernel32.dll")] static extern uint GetTickCount();
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern IntPtr LoadLibraryW(string name);
    const int Size = 256;
    static readonly string[] seen = new string[Size];
    static int next;
    static HookProc keep;
    static IntPtr hook;
    public static bool Start() {
        var ready = new ManualResetEventSlim();
        var thread = new Thread(() => {
            keep = OnKey;
            hook = SetWindowsHookExW(13, keep, LoadLibraryW("user32.dll"), 0);
            ready.Set();
            Msg msg;
            while (GetMessageW(out msg, IntPtr.Zero, 0, 0) > 0) { }
        });
        thread.IsBackground = true;
        thread.Priority = ThreadPriority.Highest;
        thread.Start();
        ready.Wait(5000);
        return hook != IntPtr.Zero;
    }
    static IntPtr OnKey(int code, IntPtr w, IntPtr l) {
        if (code >= 0) {
            var k = (KbdLl)Marshal.PtrToStructure(l, typeof(KbdLl));
            bool win = GetAsyncKeyState(0x5B) < 0 || GetAsyncKeyState(0x5C) < 0;
            string line = string.Format("{0:HH:mm:ss.fff} vk=0x{1:X2} {2}{3}{4} late={5}ms async: win={6} alt={7} shift={8} ctrl={9}",
                DateTime.UtcNow, k.Vk, (k.Flags & 0x80) != 0 ? "up" : "down",
                (k.Flags & 0x10) != 0 ? " injected" : "", k.Extra != UIntPtr.Zero ? " marked" : "",
                unchecked(GetTickCount() - k.Time), win, GetAsyncKeyState(0x12) < 0, GetAsyncKeyState(0x10) < 0, GetAsyncKeyState(0x11) < 0);
            int at = Interlocked.Increment(ref next) - 1;
            seen[at % Size] = line;
        }
        return CallNextHookEx(hook, code, w, l);
    }
    public static string[] Take() {
        int end = Interlocked.Exchange(ref next, 0);
        int count = Math.Min(end, Size);
        var lines = new string[count];
        for (int i = 0; i < count; i++) lines[i] = seen[(end - count + i) % Size];
        return lines;
    }
}
}
'@
# A second watcher, put in just before a scenario's last Windows-key press,
# so it is the newest hook and Windows asks it first, before the dock's. It
# times how long passing each key on takes. Seeing a key that the dock then
# never logs, with a quick pass-on, means a hook in between kept it; a slow
# pass-on means the dock's hook stalled. Its own keys only; printed on a
# failure.
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Threading;
namespace KaleoCi {
public static class FrontKeys {
    [StructLayout(LayoutKind.Sequential)]
    struct KbdLl { public uint Vk, Scan, Flags, Time; public UIntPtr Extra; }
    [StructLayout(LayoutKind.Sequential)]
    struct Msg { public IntPtr Hwnd; public uint Message; public IntPtr W, L; public uint Time; public int X, Y; }
    delegate IntPtr HookProc(int code, IntPtr w, IntPtr l);
    [DllImport("user32.dll", SetLastError = true)] static extern IntPtr SetWindowsHookExW(int id, HookProc proc, IntPtr module, uint thread);
    [DllImport("user32.dll")] static extern bool UnhookWindowsHookEx(IntPtr hook);
    [DllImport("user32.dll")] static extern IntPtr CallNextHookEx(IntPtr hook, int code, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] static extern int GetMessageW(out Msg msg, IntPtr hwnd, uint min, uint max);
    [DllImport("user32.dll")] static extern bool PostThreadMessageW(uint thread, uint msg, IntPtr w, IntPtr l);
    [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern IntPtr LoadLibraryW(string name);
    static readonly System.Collections.Generic.List<string> seen = new System.Collections.Generic.List<string>();
    static HookProc keep;
    static IntPtr hook;
    static uint thread;
    public static bool Start() {
        Stop();
        lock (seen) seen.Clear();
        var ready = new ManualResetEventSlim();
        var t = new Thread(() => {
            keep = OnKey;
            thread = GetCurrentThreadId();
            hook = SetWindowsHookExW(13, keep, LoadLibraryW("user32.dll"), 0);
            ready.Set();
            Msg msg;
            while (GetMessageW(out msg, IntPtr.Zero, 0, 0) > 0) { }
            if (hook != IntPtr.Zero) { UnhookWindowsHookEx(hook); hook = IntPtr.Zero; }
        });
        t.IsBackground = true;
        t.Priority = ThreadPriority.Highest;
        t.Start();
        ready.Wait(5000);
        return hook != IntPtr.Zero;
    }
    public static void Stop() {
        if (thread != 0) { PostThreadMessageW(thread, 0x0012, IntPtr.Zero, IntPtr.Zero); thread = 0; }
    }
    static IntPtr OnKey(int code, IntPtr w, IntPtr l) {
        if (code < 0) return CallNextHookEx(hook, code, w, l);
        var k = (KbdLl)Marshal.PtrToStructure(l, typeof(KbdLl));
        var watch = System.Diagnostics.Stopwatch.StartNew();
        var answer = CallNextHookEx(hook, code, w, l);
        var line = string.Format("{0:HH:mm:ss.fff} vk=0x{1:X2} {2}{3}{4} passed on in {5} ms, answer={6}",
            DateTime.UtcNow, k.Vk, (k.Flags & 0x80) != 0 ? "up" : "down",
            (k.Flags & 0x10) != 0 ? " injected" : "", k.Extra != UIntPtr.Zero ? " marked" : "",
            watch.ElapsedMilliseconds, answer);
        lock (seen) seen.Add(line);
        return answer;
    }
    public static string[] Take() {
        lock (seen) {
            var lines = seen.ToArray();
            seen.Clear();
            return lines;
        }
    }
}
}
'@

$script:watchKeys = [KaleoCi.PassedKeys]::Start()
if (-not $script:watchKeys) { Write-Host 'note: the test could not watch which keys get past the dock' }


# The clicks and the drags again with the dock on a side edge and at the
# top: the same scenarios, the dock moved there before their setup and back
# after. The pointer's rest (the screen's corner) is off the glass on both.
foreach ($edge in 'left', 'top') {
    foreach ($id in 'click-toggle', 'fast-clicks', 'click-during-animation', 'several-windows', 'click-wobble', 'drag-reorder-restart', 'drag-unpinned-between-pins', 'drag-esc') {
        $scenarios["$id-$edge"] = $scenarios[$id] + @{ Edge = $edge }
    }
}

$run = $null
$trayWnd = [IntPtr]::Zero
if ($Control -eq 'dock') {
    $null = Install-Dock $Installer
    $dock = Find-InstalledDock
    $logStart = Get-LogLength
    $env:KALEO_LOG = 'debug'
    $run = Start-Dock $dock
    Remove-Item Env:\KALEO_LOG -ErrorAction SilentlyContinue
    Wait-Until -TimeoutMs 10000 -What 'every window made' -Condition { (Read-LogSince $logStart) -match 'tooltips ready' } | Out-Null
    $registered = ((Read-LogSince $logStart) -split "`n" | Where-Object { $_ -match 'shortcut: focuses the dock' } | Select-Object -First 1)
    $script:shortcut = if ($registered -match 'Ctrl\+Win\+Alt\+D') { [byte[]](0x11, 0x5B, 0x12, 0x44) } else { [byte[]](0x5B, 0x12, 0x44) }
    Write-Host "dock shortcut: $(if ($script:shortcut.Count -eq 4) { 'Ctrl+Win+Alt+D' } else { 'Win+Alt+D' })"
} else {
    Write-Host "control: $Control (Kaleo is not installed or running)"
    if ($Control -eq 'taskbar-hidden') {
        $trayWnd = [KaleoCi.Native]::FindWindowW('Shell_TrayWnd', [NullString]::Value)
        [void][KaleoCi.Matrix]::ShowWindow($trayWnd, 0) # SW_HIDE
        Write-Host "control: Windows' taskbar hidden by this script ($trayWnd)"
    }
}

# The Store app: Calculator where it is installed, else Settings, which
# every Windows has and Windows frames the same way (ApplicationFrameHost).
$calculator = Get-AppxPackage -Name 'Microsoft.WindowsCalculator' -ErrorAction SilentlyContinue
$storeApp = if ($calculator) {
    @{ Name = 'Calculator'; Open = "shell:AppsFolder\$($calculator.PackageFamilyName)!App"; Processes = @('CalculatorApp', 'Calculator') }
} else {
    @{ Name = 'Settings'; Open = 'ms-settings:'; Processes = @('SystemSettings') }
}
Write-Host "Store app: $($storeApp.Name)"
$wanted = @($scenarios.Keys | Where-Object { $Only.Count -eq 0 -or $Only -contains $_ })
$unknown = @($Only | Where-Object { -not $scenarios.Contains($_) })
if ($unknown.Count) { throw "no scenario is called $($unknown -join ', ')" }
if ($wanted.Count -eq 0) { throw 'no scenario to run' }
Write-Host "$($wanted.Count) scenarios: $($wanted -join ', ')"
$results = [ordered]@{}
$script:hungNote = @{ 'acted' = 0; 'windows-ignored' = 0 }
$failed = 0

function Test-DockRuns { $null -ne (Get-DockHwnd) -and -not $script:run.Process.HasExited }

# One scenario, start to end. Whatever goes wrong in it is said, counted
# against it alone, and never reaches the ones after it: they get a dock as
# after a fresh install.
function Invoke-Scenario([string]$Id) {
    $scenario = $scenarios[$Id]
    $faults = [System.Collections.Generic.List[string]]::new()
    $say = { param($What, $Fault) Write-Host "  FAIL $What of $Id`: $($Fault.Exception.Message)"; $faults.Add($What) }
    $passes = 0
    $ready = $false
    try {
        if ($script:resetFirst) { Start-DockAgain -Fresh; $script:resetFirst = $false }
        Stop-Probes
        if ($Id -eq 'store-app') {
            Start-Process $storeApp.Open
            Wait-Until -TimeoutMs 15000 -What "$($storeApp.Name) window" -Condition { (Get-StoreAppWindow) -ne [IntPtr]::Zero } | Out-Null
            [void](Wait-Button "^$($storeApp.Name), ")
        }
        foreach ($name in $scenario.Apps) { [void](Start-Probe $name) }
        if ($scenario.Edge) { Set-DockEdge $scenario.Edge }
        if ($scenario.Setup) { & $scenario.Setup }
        $ready = $true
    } catch { & $say 'setup' $_ }
    $logFrom = Get-LogLength
    for ($n = 1; $ready -and $n -le $Runs; $n++) {
        $at = Get-LogLength
        if ($script:watchKeys) { [void][KaleoCi.PassedKeys]::Take() }
        try {
            & $scenario.Run $n
            $passes++
        } catch {
            Write-Host "  FAIL run $n of $Id`: $($_.Exception.Message)"
            # Everything the dock logged in this run and the one before
            # (which may have restarted it), so a stall names its step.
            (Read-LogSince $logFrom) -split "`n" | Where-Object { $_.Trim() } |
                Select-Object -Last 80 | ForEach-Object { Write-Host "    log | $($_.Trim())" }
            if ($script:watchKeys -and $Id -like 'win-*') {
                [KaleoCi.PassedKeys]::Take() | Select-Object -Last 40 | ForEach-Object { Write-Host "    past the dock | $_" }
            }
            if ($Id -like 'win-*') {
                [KaleoCi.FrontKeys]::Stop()
                [KaleoCi.FrontKeys]::Take() | Select-Object -Last 40 | ForEach-Object { Write-Host "    before the dock | $_" }
            }
            try {
                Reset-Pointer
                Close-Start
                Close-PreviewsAndMenus
            } catch { & $say "tidying up after run $n" $_ }
            # Without its dock no later run of it could pass.
            if ($script:run -and -not (Test-DockRuns)) {
                Write-Host "    the dock is gone after run $n of $Id; it is started again"
                try {
                    Start-DockAgain
                    foreach ($name in $scenario.Apps) { [void](Wait-Button "^$name, ") }
                } catch {
                    & $say "starting the dock again after run $n, the other $($Runs - $n) left out" $_
                    break
                }
            }
        }
        $logFrom = $at
    }
    if ($script:run -and -not (Test-DockRuns) -and $ready -and $n -gt $Runs) {
        Write-Host "  FAIL the dock is gone at the end of $Id"
        $faults.Add('no dock at the end')
    }
    try {
        if (-not $ready) { Reset-Pointer }
        if ($scenario.Cleanup) { & $scenario.Cleanup }
        if ($scenario.Edge) { Set-DockEdge 'bottom' }
    } catch { & $say 'cleanup' $_ }
    if ($Id -eq 'store-app') { Get-Process $storeApp.Processes -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue }
    if ($script:run -and $faults.Count) { $script:resetFirst = $true }
    $results[$Id] = "$passes/$Runs$(if ($faults.Count) { " FAILED: $($faults -join ', ')" })"
    if ($Id -eq 'hung-app') { $results[$Id] += " (acted during the hang $($script:hungNote['acted']) times; Windows ignored a direct click during the hang $($script:hungNote['windows-ignored']) times)" }
    if ($script:altTabs[$Id]) { $results[$Id] += " (right on Windows' first Alt+Tab $($script:altTabs[$Id][1]) times, only on the second $($script:altTabs[$Id][2]), on neither $($script:altTabs[$Id][0]))" }
    Write-Host "  $Id`: $($results[$Id])"
    if ($passes -ne $Runs -or $faults.Count) { $script:failed++ }
}

$script:resetFirst = $false
try {
    foreach ($id in $wanted) {
        Write-Host "== $id"
        try { Invoke-Scenario $id }
        catch {
            Write-Host "  FAIL $id`: $($_.Exception.Message)"
            $results[$id] = 'FAILED outside its runs'
            $failed++
            if ($script:run) { $script:resetFirst = $true }
        }
    }
} finally {
    # None of these may take the summary along.
    try {
        Stop-Probes
        [void][KaleoCi.Native]::SetCursorPos(0, 0)
        if ($run -and -not $run.Process.HasExited) { Stop-Dock $dock $run.Process }
    } catch { Write-Host "  FAIL at the end: $($_.Exception.Message)"; $failed++ }
    if ($trayWnd -ne [IntPtr]::Zero) { [void][KaleoCi.Matrix]::ShowWindow($trayWnd, 5) } # SW_SHOW
    Start-Sleep -Seconds 2
    if (-not (Test-TaskbarVisible)) { Write-Host '  FAIL the taskbar is not back after quitting'; $failed++ }
}

Write-Host ''
Write-Host 'Dock behaviour matrix'
foreach ($id in $wanted) { if (-not $results.Contains($id)) { $results[$id] = 'NEVER RAN'; $failed++ } }
foreach ($id in $results.Keys) { Write-Host ("  {0,-34} {1}" -f $id, $results[$id]) }
foreach ($label in $script:keyRates.Keys) {
    $rate = $script:keyRates[$label]
    Write-Host ("  Start opened ({0}) after {1,-16} {2} of {3}" -f $Control, $label, $rate.Opened, $rate.Sent)
}
if ($script:notJudged.Count) { Write-Host "::warning::Dock behaviour matrix: $($script:notJudged.Count) case(s) NOT JUDGED" }
Write-Host "Dock behaviour matrix: $failed failed, $($script:notJudged.Count) case(s) judged nothing$(if ($script:notJudged.Count) { ": $($script:notJudged -join '; ')" })"
if ($failed -gt 0) { throw "$failed scenario(s) did not pass $Runs out of $Runs" }
