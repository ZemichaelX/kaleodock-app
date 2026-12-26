# A window over the whole screen, for covered.ps1: opaque, or one of the
# ways an overlay (Discord, NVIDIA, Game Bar, a recorder) lets the desktop
# show. All of them have a taskbar button, so only how they look tells them
# apart. Runs until it is stopped.
#
# 'frame' is for full-screen.ps1: not over all, but maximised, with a
# resize frame and no title bar, as the apps that draw their own title bar
# are (Discord, Spotify). An ordinary window, however much it covers.
#
# 'aside' is for on-top.ps1: as 'dimmed', half clear and taking the clicks,
# but it never comes in front, so the window in front stays the same as it
# comes and goes. 'tool' is a topmost tool window, solid by every other
# style, as a picker may be.
#
# 'sized' and 'framed' are for full-screen.ps1 (KD-469): both have a title
# bar and a resize frame and aren't maximised. 'sized' is an ordinary window
# as big as the screen, its resize border over the edges; 'framed' ends
# exactly at them and draws all of its box itself, as an app in full
# screen that keeps its style does.
param([Parameter(Mandatory)] [ValidateSet('opaque', 'clear', 'half', 'dimmed', 'perPixel', 'topmost', 'cloaked', 'frame', 'aside', 'tool', 'sized', 'framed')] [string]$Look)
$ErrorActionPreference = 'Stop'
# The class below only needs the assembly to compile; this script needs it loaded.
Add-Type -AssemblyName System.Windows.Forms
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Windows.Forms.Primitives, System.Drawing.Primitives, System.ComponentModel.Primitives, System.Runtime.InteropServices -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Windows.Forms;
public class OverAll : Form
{
    [DllImport("dwmapi.dll")] static extern int DwmSetWindowAttribute(IntPtr hwnd, int attribute, ref int value, int size);
    const int Layered = 0x80000, Transparent = 0x20, Cloak = 13, ThickFrame = 0x40000, NoActivate = 0x8000000, ToolWindow = 0x80;
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr hwnd, int attribute, out Box value, int size);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hwnd, out Box box);
    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr hwnd, IntPtr after, int x, int y, int width, int height, uint flags);
    [StructLayout(LayoutKind.Sequential)] struct Box { public int Left, Top, Right, Bottom; }
    readonly string look;
    bool Bordered { get { return look == "sized" || look == "framed"; } }
    public OverAll(string look)
    {
        this.look = look;
        Text = "Kaleo CI over all";
        FormBorderStyle = Bordered ? FormBorderStyle.Sizable : FormBorderStyle.None;
        StartPosition = FormStartPosition.Manual;
        if (look == "frame") WindowState = FormWindowState.Maximized;
        else Bounds = Screen.PrimaryScreen.Bounds;
        TopMost = look != "opaque" && look != "cloaked" && look != "frame" && !Bordered;
        if (look == "clear") Opacity = 0;
        if (look == "half" || look == "dimmed" || look == "aside") Opacity = 0.5;
    }
    protected override CreateParams CreateParams
    {
        get
        {
            var made = base.CreateParams;
            // Clicks go through, as with every overlay that stays.
            if (look == "clear" || look == "half") made.ExStyle |= Layered | Transparent;
            // Without one alpha for all of it, as after UpdateLayeredWindow.
            if (look == "perPixel") made.ExStyle |= Layered;
            // WS_THICKFRAME, with no caption beside it.
            if (look == "frame") made.Style |= ThickFrame;
            if (look == "aside") made.ExStyle |= NoActivate;
            if (look == "tool") made.ExStyle |= ToolWindow;
            return made;
        }
    }
    protected override void OnHandleCreated(EventArgs e)
    {
        base.OnHandleCreated(e);
        int on = 1;
        // What Windows does to the windows of another virtual desktop.
        if (look == "cloaked" && DwmSetWindowAttribute(Handle, Cloak, ref on, 4) != 0) throw new Exception("not cloaked");
    }
    // WM_NCCALCSIZE: no title bar and no border of Windows' own.
    protected override void WndProc(ref Message m)
    {
        if (look == "framed" && m.Msg == 0x83 && m.WParam != IntPtr.Zero) { m.Result = IntPtr.Zero; return; }
        base.WndProc(ref m);
    }
    protected override bool ShowWithoutActivation { get { return look == "aside"; } }
    protected override void OnShown(EventArgs e)
    {
        base.OnShown(e);
        if (Bordered) Fill();
        if (look != "aside") Activate();
    }
    void Fill()
    {
        var screen = Screen.PrimaryScreen.Bounds;
        int left = 0, right = 0, bottom = 0;
        Box box, frame;
        // What of its box can't be seen: DWMWA_EXTENDED_FRAME_BOUNDS is 9.
        if (look == "sized" && GetWindowRect(Handle, out box) && DwmGetWindowAttribute(Handle, 9, out frame, 16) == 0)
        {
            left = frame.Left - box.Left;
            right = box.Right - frame.Right;
            bottom = box.Bottom - frame.Bottom;
        }
        // SWP_NOZORDER and SWP_FRAMECHANGED.
        SetWindowPos(Handle, IntPtr.Zero, screen.Left - left, screen.Top, screen.Width + left + right, screen.Height + bottom, 0x24);
    }
}
'@
[System.Windows.Forms.Application]::Run([OverAll]::new($Look))
