// A small app with three notification area icons, for tray-probe.ps1.
// Icon 1 uses the modern callback (NOTIFYICON_VERSION_4), icon 2 the legacy
// one most older apps still use, icon 3 is added later on command. Every
// callback message lands in the log with the time, so the probe can tell
// which clicks reached the app and how. Commands come in through cmd.txt.
using System;
using System.Drawing;
using System.IO;
using System.Runtime.InteropServices;
using System.Windows.Forms;

static class Program
{
    [STAThread]
    static void Main(string[] args)
    {
        Application.EnableVisualStyles();
        var probe = new Probe(args[0]);
        Application.Run(probe.Window);
    }
}

class Probe : NativeWindow
{
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct NOTIFYICONDATA
    {
        public int cbSize; public IntPtr hWnd; public uint uID; public uint uFlags;
        public uint uCallbackMessage; public IntPtr hIcon;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string szTip;
        public uint dwState, dwStateMask;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 256)] public string szInfo;
        public uint uVersion;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 64)] public string szInfoTitle;
        public uint dwInfoFlags; public Guid guidItem; public IntPtr hBalloonIcon;
    }
    [DllImport("shell32.dll", CharSet = CharSet.Unicode)] static extern bool Shell_NotifyIconW(uint msg, ref NOTIFYICONDATA data);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern uint RegisterWindowMessageW(string name);
    [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr hwnd);
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern IntPtr CreatePopupMenu();
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool AppendMenuW(IntPtr menu, uint flags, UIntPtr id, string text);
    [DllImport("user32.dll")] static extern int TrackPopupMenuEx(IntPtr menu, uint flags, int x, int y, IntPtr hwnd, IntPtr tpm);
    [DllImport("user32.dll")] static extern bool DestroyMenu(IntPtr menu);
    [DllImport("user32.dll")] static extern bool EndMenu();
    [DllImport("user32.dll")] static extern bool GetCursorPos(out Point p);

    const uint NIM_ADD = 0, NIM_MODIFY = 1, NIM_DELETE = 2, NIM_SETVERSION = 4;
    const uint NIF_MESSAGE = 1, NIF_ICON = 2, NIF_TIP = 4, NIF_INFO = 0x10, NIF_SHOWTIP = 0x80;
    const uint CallbackModern = 0x8001, CallbackLegacy = 0x8002;

    public readonly Form Window;
    readonly string dir;
    readonly StreamWriter log;
    readonly uint taskbarCreated;
    readonly Timer timer = new Timer();
    readonly bool[] added = new bool[4];
    readonly string[] tips = { "", "Kaleo probe modern", "Kaleo probe legacy", "Kaleo probe late" };
    readonly Color[] colors = { Color.Empty, Color.FromArgb(0, 120, 212), Color.FromArgb(16, 124, 16), Color.FromArgb(202, 80, 16) };
    readonly IntPtr[] icons = new IntPtr[4];
    DateTime menuSince = DateTime.MaxValue;

    public Probe(string dir)
    {
        this.dir = dir;
        var stream = new FileStream(Path.Combine(dir, "probe.log"), FileMode.Append, FileAccess.Write, FileShare.ReadWrite);
        log = new StreamWriter(stream) { AutoFlush = true };
        taskbarCreated = RegisterWindowMessageW("TaskbarCreated");
        // A window to bring forward on a left click, as an app would.
        Window = new Form { Text = "Kaleo probe window", Width = 360, Height = 160, StartPosition = FormStartPosition.CenterScreen, ShowInTaskbar = false };
        Window.Load += (s, e) => Window.BeginInvoke(new Action(() => Window.Hide()));
        CreateHandle(new CreateParams { Caption = "Kaleo probe callback" });
        for (uint id = 1; id <= 3; id++) icons[id] = MakeIcon(colors[id], id);
        Add(1);
        Add(2);
        timer.Interval = 100;
        timer.Tick += (s, e) => Tick();
        timer.Start();
    }

    void Log(string line)
    {
        log.WriteLine(DateTime.Now.ToString("HH:mm:ss.fff") + " " + line);
    }

    static IntPtr MakeIcon(Color color, uint id)
    {
        using (var bitmap = new Bitmap(32, 32))
        using (var g = Graphics.FromImage(bitmap))
        using (var brush = new SolidBrush(color))
        using (var ink = new SolidBrush(Color.FromArgb(247, 245, 240)))
        using (var font = new Font("Segoe UI", 15, FontStyle.Bold, GraphicsUnit.Pixel))
        {
            g.FillEllipse(brush, 1, 1, 30, 30);
            g.DrawString(id.ToString(), font, ink, 9, 5);
            return bitmap.GetHicon();
        }
    }

    NOTIFYICONDATA Data(uint id)
    {
        var data = new NOTIFYICONDATA();
        data.cbSize = Marshal.SizeOf(typeof(NOTIFYICONDATA));
        data.hWnd = Handle;
        data.uID = id;
        data.szTip = tips[id];
        data.szInfo = "";
        data.szInfoTitle = "";
        return data;
    }

    void Add(uint id)
    {
        var data = Data(id);
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | (id == 2 ? 0 : NIF_SHOWTIP);
        data.uCallbackMessage = id == 2 ? CallbackLegacy : CallbackModern;
        data.hIcon = icons[id];
        bool ok = Shell_NotifyIconW(NIM_ADD, ref data);
        bool version = true;
        if (id != 2)
        {
            data.uVersion = 4;
            version = Shell_NotifyIconW(NIM_SETVERSION, ref data);
        }
        added[id] = ok;
        Log("added " + id + " " + (ok ? "ok" : "failed") + (id != 2 ? " v4=" + version : ""));
    }

    void Modify(uint id, uint flags, string tip, IntPtr icon, string title, string text)
    {
        var data = Data(id);
        data.uFlags = flags | (id == 2 ? 0 : NIF_SHOWTIP);
        if (tip != null) { tips[id] = tip; data.szTip = tip; }
        data.hIcon = icon;
        if (title != null) { data.szInfoTitle = title; data.szInfo = text; }
        Log("modify " + id + " " + (Shell_NotifyIconW(NIM_MODIFY, ref data) ? "ok" : "failed"));
    }

    void Tick()
    {
        if (DateTime.Now - menuSince > TimeSpan.FromSeconds(4))
        {
            Log("menu still open after 4 s, ending it");
            EndMenu();
        }
        var path = Path.Combine(dir, "cmd.txt");
        if (!File.Exists(path)) return;
        string[] lines;
        try { lines = File.ReadAllLines(path); File.Delete(path); }
        catch (IOException) { return; }
        foreach (var line in lines) Command(line);
    }

    void Command(string line)
    {
        Log("cmd " + line);
        var parts = line.Split(new[] { ' ' }, 3);
        uint id = parts.Length > 1 ? uint.Parse(parts[1]) : 0;
        switch (parts[0])
        {
            case "add": Add(id); break;
            case "tip": Modify(id, NIF_TIP, parts[2], IntPtr.Zero, null, null); break;
            case "icon":
                icons[id] = MakeIcon(ColorTranslator.FromHtml(parts[2]), id);
                Modify(id, NIF_ICON, null, icons[id], null, null);
                break;
            case "balloon":
                var both = parts[2].Split('|');
                Modify(id, NIF_INFO, null, IntPtr.Zero, both[0], both[1]);
                break;
            case "hidewin": Window.Hide(); break;
            case "quit": RemoveAll(); Application.Exit(); break;
        }
    }

    static string Name(uint msg)
    {
        switch (msg)
        {
            case 0x200: return "WM_MOUSEMOVE";
            case 0x201: return "WM_LBUTTONDOWN";
            case 0x202: return "WM_LBUTTONUP";
            case 0x203: return "WM_LBUTTONDBLCLK";
            case 0x204: return "WM_RBUTTONDOWN";
            case 0x205: return "WM_RBUTTONUP";
            case 0x206: return "WM_RBUTTONDBLCLK";
            case 0x207: return "WM_MBUTTONDOWN";
            case 0x208: return "WM_MBUTTONUP";
            case 0x7B: return "WM_CONTEXTMENU";
            case 0x400: return "NIN_SELECT";
            case 0x401: return "NIN_KEYSELECT";
            case 0x402: return "NIN_BALLOONSHOW";
            case 0x403: return "NIN_BALLOONHIDE";
            case 0x404: return "NIN_BALLOONTIMEOUT";
            case 0x405: return "NIN_BALLOONUSERCLICK";
            case 0x406: return "NIN_POPUPOPEN";
            case 0x407: return "NIN_POPUPCLOSE";
            default: return "0x" + msg.ToString("X");
        }
    }

    protected override void WndProc(ref Message m)
    {
        uint msg = (uint)m.Msg;
        if (msg == taskbarCreated)
        {
            Log("TaskbarCreated");
            for (uint id = 1; id <= 3; id++) if (added[id]) Add(id);
        }
        else if (msg == CallbackModern || msg == CallbackLegacy)
        {
            long l = m.LParam.ToInt64(), w = m.WParam.ToInt64();
            bool modern = msg == CallbackModern;
            uint ev = modern ? (uint)(l & 0xFFFF) : (uint)l;
            uint id = modern ? (uint)((l >> 16) & 0xFFFF) : (uint)w;
            string at = modern ? " at " + (short)(w & 0xFFFF) + "," + (short)((w >> 16) & 0xFFFF) : "";
            if (ev != 0x200) Log("icon " + id + " " + Name(ev) + at);
            bool select = modern ? ev == 0x400 || ev == 0x401 : ev == 0x202;
            bool menu = modern ? ev == 0x7B : ev == 0x205;
            if (select) Front();
            if (menu) Menu(modern ? (short)(w & 0xFFFF) : int.MinValue, modern ? (short)((w >> 16) & 0xFFFF) : 0);
        }
        base.WndProc(ref m);
    }

    // What an app does on a left click: bring its window forward.
    void Front()
    {
        Window.Show();
        bool asked = SetForegroundWindow(Window.Handle);
        Log("window shown, SetForegroundWindow=" + asked + " foreground=" + (GetForegroundWindow() == Window.Handle));
    }

    // What an app does on a right click: take the foreground and track a menu.
    void Menu(int x, int y)
    {
        if (x == int.MinValue) { Point p; GetCursorPos(out p); x = p.X; y = p.Y; }
        bool asked = SetForegroundWindow(Handle);
        Log("menu at " + x + "," + y + " SetForegroundWindow=" + asked + " foreground=" + (GetForegroundWindow() == Handle));
        var menu = CreatePopupMenu();
        AppendMenuW(menu, 0, (UIntPtr)1, "Kaleo probe menu item");
        AppendMenuW(menu, 0, (UIntPtr)2, "Quit probe");
        menuSince = DateTime.Now;
        Log("menu shown");
        int picked = TrackPopupMenuEx(menu, 0x100 /* TPM_RETURNCMD */, x, y, Handle, IntPtr.Zero);
        menuSince = DateTime.MaxValue;
        Log("menu closed, picked " + picked);
        DestroyMenu(menu);
    }

    void RemoveAll()
    {
        for (uint id = 1; id <= 3; id++)
        {
            if (!added[id]) continue;
            var data = Data(id);
            Shell_NotifyIconW(NIM_DELETE, ref data);
            added[id] = false;
        }
        Log("removed");
    }
}
