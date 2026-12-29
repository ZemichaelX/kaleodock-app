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
# 'boxed' is 'opaque' with a minimise box in its style: Windows minimises
# such a window at Win+D and leaves the other under the desktop (KD-463). 'under' keeps itself below every
# window, the desktop too, as a live wallpaper's own window may.
param([Parameter(Mandatory)] [ValidateSet('opaque', 'clear', 'half', 'dimmed', 'perPixel', 'topmost', 'cloaked', 'frame', 'aside', 'tool', 'boxed', 'under')] [string]$Look)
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
    readonly string look;
    public OverAll(string look)
    {
        this.look = look;
        Text = "Kaleo CI over all";
        FormBorderStyle = FormBorderStyle.None;
        StartPosition = FormStartPosition.Manual;
        if (look == "frame") WindowState = FormWindowState.Maximized;
        else Bounds = Screen.PrimaryScreen.Bounds;
        TopMost = look != "opaque" && look != "boxed" && look != "under" && look != "cloaked" && look != "frame";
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
            // WS_MINIMIZEBOX.
            if (look == "boxed") made.Style |= 0x20000;
            if (look == "aside" || look == "under") made.ExStyle |= NoActivate;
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
    [StructLayout(LayoutKind.Sequential)] struct WindowPos { public IntPtr Hwnd, After; public int X, Y, Cx, Cy; public uint Flags; }
    protected override void WndProc(ref Message m)
    {
        // WM_WINDOWPOSCHANGING: HWND_BOTTOM, whatever is asked, SWP_NOZORDER
        // taken out.
        if (look == "under" && m.Msg == 0x46)
        {
            var pos = Marshal.PtrToStructure<WindowPos>(m.LParam);
            pos.After = (IntPtr)1;
            pos.Flags &= ~4u;
            Marshal.StructureToPtr(pos, m.LParam, false);
        }
        base.WndProc(ref m);
    }
    protected override bool ShowWithoutActivation { get { return look == "aside" || look == "under"; } }
    protected override void OnShown(EventArgs e) { base.OnShown(e); if (look != "aside" && look != "under") Activate(); }
}
'@
[System.Windows.Forms.Application]::Run([OverAll]::new($Look))
