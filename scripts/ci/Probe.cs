// Reads what Windows knows about the app's windows while it runs
// (windows.ps1): every top-level window of the app's processes with its
// class, styles and extended styles as set now (GetWindowLongPtr), its
// class style, owner, region and DWM attributes; what each answers to
// WM_NCHITTEST at a point, and which window and cursor the pointer gets
// there; and a recorder that grabs an area of the screen as fast as the
// runner allows, keeping every frame for the caller to score.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

namespace KaleoCi
{
    public static class Probe
    {
        delegate bool EnumProc(IntPtr hwnd, IntPtr data);

        [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
        [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
        [StructLayout(LayoutKind.Sequential)] struct CURSORINFO { public int Size; public int Flags; public IntPtr Cursor; public POINT At; }

        [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc proc, IntPtr data);
        [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr hwnd, StringBuilder name, int max);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr hwnd, StringBuilder text, int max);
        [DllImport("user32.dll")] static extern IntPtr GetWindowLongPtrW(IntPtr hwnd, int index);
        [DllImport("user32.dll")] static extern IntPtr GetClassLongPtrW(IntPtr hwnd, int index);
        [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr hwnd, uint cmd);
        [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr hwnd, uint flags);
        [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
        [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);
        [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr hwnd, out RECT rect);
        [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr hwnd, ref POINT point);
        [DllImport("user32.dll")] static extern int GetWindowRgnBox(IntPtr hwnd, out RECT box);
        [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(POINT point);
        [DllImport("user32.dll")] static extern IntPtr ChildWindowFromPointEx(IntPtr parent, POINT point, uint flags);
        [DllImport("user32.dll")] static extern bool ScreenToClient(IntPtr hwnd, ref POINT point);
        [DllImport("user32.dll")] static extern bool GetCursorInfo(ref CURSORINFO info);
        [DllImport("user32.dll")] static extern IntPtr LoadCursorW(IntPtr instance, IntPtr name);
        [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
        [DllImport("user32.dll")] static extern IntPtr SendMessageTimeoutW(IntPtr hwnd, uint msg, UIntPtr w, IntPtr l, uint flags, uint timeout, out UIntPtr result);
        [DllImport("user32.dll")] static extern IntPtr FindWindowExW(IntPtr parent, IntPtr after, string cls, string name);
        [DllImport("user32.dll")] static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
        [DllImport("user32.dll")] static extern int GetSystemMetrics(int index);
        [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr hwnd, int attr, out int value, int size);
        [DllImport("dwmapi.dll", EntryPoint = "DwmGetWindowAttribute")] static extern int DwmGetWindowRect(IntPtr hwnd, int attr, out RECT value, int size);

        public sealed class Info
        {
            public long Hwnd;
            public int Pid;
            public string Process, Class, Title, Style, ExStyle, ClassStyle, Owner, Region, Dwm;
            public uint StyleBits, ExStyleBits;
            public bool Visible;
            public RECT Rect, Client;
            public int Children;
        }

        static readonly (uint Bit, string Name)[] StyleNames =
        {
            (0x80000000, "WS_POPUP"), (0x40000000, "WS_CHILD"), (0x20000000, "WS_MINIMIZE"), (0x10000000, "WS_VISIBLE"),
            (0x08000000, "WS_DISABLED"), (0x04000000, "WS_CLIPSIBLINGS"), (0x02000000, "WS_CLIPCHILDREN"), (0x01000000, "WS_MAXIMIZE"),
            (0x00800000, "WS_BORDER"), (0x00400000, "WS_DLGFRAME"), (0x00200000, "WS_VSCROLL"), (0x00100000, "WS_HSCROLL"),
            (0x00080000, "WS_SYSMENU"), (0x00040000, "WS_THICKFRAME"), (0x00020000, "WS_MINIMIZEBOX"), (0x00010000, "WS_MAXIMIZEBOX"),
        };

        static readonly (uint Bit, string Name)[] ExStyleNames =
        {
            (0x00000001, "DLGMODALFRAME"), (0x00000004, "NOPARENTNOTIFY"), (0x00000008, "TOPMOST"), (0x00000010, "ACCEPTFILES"),
            (0x00000020, "TRANSPARENT"), (0x00000040, "MDICHILD"), (0x00000080, "TOOLWINDOW"), (0x00000100, "WINDOWEDGE"),
            (0x00000200, "CLIENTEDGE"), (0x00000400, "CONTEXTHELP"), (0x00001000, "RIGHT"), (0x00002000, "RTLREADING"),
            (0x00004000, "LEFTSCROLLBAR"), (0x00010000, "CONTROLPARENT"), (0x00020000, "STATICEDGE"), (0x00040000, "APPWINDOW"),
            (0x00080000, "LAYERED"), (0x00100000, "NOINHERITLAYOUT"), (0x00200000, "NOREDIRECTIONBITMAP"), (0x00400000, "LAYOUTRTL"),
            (0x02000000, "COMPOSITED"), (0x08000000, "NOACTIVATE"),
        };

        static readonly (uint Bit, string Name)[] ClassStyleNames =
        {
            (0x0001, "VREDRAW"), (0x0002, "HREDRAW"), (0x0008, "DBLCLKS"), (0x0020, "OWNDC"), (0x0040, "CLASSDC"),
            (0x0080, "PARENTDC"), (0x0200, "NOCLOSE"), (0x0800, "SAVEBITS"), (0x4000, "GLOBALCLASS"), (0x20000, "DROPSHADOW"),
        };

        static string Names(uint bits, (uint Bit, string Name)[] names, string empty)
        {
            var parts = new List<string>();
            uint known = 0;
            foreach (var (bit, name) in names)
            {
                known |= bit;
                if ((bits & bit) != 0) parts.Add(name);
            }
            if ((bits & ~known) != 0) parts.Add("0x" + (bits & ~known).ToString("X"));
            return parts.Count == 0 ? empty : string.Join(" ", parts);
        }

        public static string StyleText(uint bits) { return Names(bits, StyleNames, "WS_OVERLAPPED"); }
        public static string ExStyleText(uint bits) { return Names(bits, ExStyleNames, "none"); }

        public static string ClassOf(IntPtr hwnd)
        {
            var name = new StringBuilder(256);
            GetClassNameW(hwnd, name, 256);
            return name.ToString();
        }

        public static string TitleOf(IntPtr hwnd)
        {
            var text = new StringBuilder(256);
            GetWindowTextW(hwnd, text, 256);
            return text.ToString();
        }

        static int CountChildren(IntPtr parent)
        {
            int count = 0;
            IntPtr child = IntPtr.Zero;
            while ((child = FindWindowExW(parent, child, null, null)) != IntPtr.Zero) count += 1 + CountChildren(child);
            return count;
        }

        /// <summary>Every top-level window of the processes in `pids`, as Windows has it now.</summary>
        public static List<Info> Inventory(int[] pids, string[] names)
        {
            var wanted = new Dictionary<int, string>();
            for (int i = 0; i < pids.Length; i++) wanted[pids[i]] = names[i];
            var found = new List<Info>();
            EnumWindows((hwnd, _) =>
            {
                uint pid;
                GetWindowThreadProcessId(hwnd, out pid);
                string process;
                if (!wanted.TryGetValue((int)pid, out process)) return true;
                found.Add(Describe(hwnd, (int)pid, process));
                return true;
            }, IntPtr.Zero);
            return found;
        }

        public static Info Describe(IntPtr hwnd, int pid, string process)
        {
            var info = new Info { Hwnd = hwnd.ToInt64(), Pid = pid, Process = process };
            info.Class = ClassOf(hwnd);
            info.Title = TitleOf(hwnd);
            info.StyleBits = (uint)GetWindowLongPtrW(hwnd, -16).ToInt64();
            info.ExStyleBits = (uint)GetWindowLongPtrW(hwnd, -20).ToInt64();
            info.Style = StyleText(info.StyleBits);
            info.ExStyle = ExStyleText(info.ExStyleBits);
            info.ClassStyle = Names((uint)GetClassLongPtrW(hwnd, -26).ToInt64(), ClassStyleNames, "none");
            IntPtr owner = GetWindow(hwnd, 4); // GW_OWNER
            info.Owner = owner == IntPtr.Zero ? "none" : ClassOf(owner) + " '" + TitleOf(owner) + "'";
            info.Visible = IsWindowVisible(hwnd);
            GetWindowRect(hwnd, out info.Rect);
            RECT client;
            GetClientRect(hwnd, out client);
            var origin = new POINT();
            ClientToScreen(hwnd, ref origin);
            info.Client = new RECT { Left = origin.X, Top = origin.Y, Right = origin.X + client.Right, Bottom = origin.Y + client.Bottom };
            RECT box;
            int kind = GetWindowRgnBox(hwnd, out box);
            info.Region = kind == 0 ? "none" : (kind == 1 ? "empty" : (kind == 2 ? "simple " : "complex ") + box.Left + "," + box.Top + "-" + box.Right + "," + box.Bottom);
            info.Dwm = DwmText(hwnd);
            info.Children = CountChildren(hwnd);
            return info;
        }

        /// <summary>DWM's view: whether it draws the frame (non-client rendering), cloaking, the frame it shows, corners and backdrop.</summary>
        public static string DwmText(IntPtr hwnd)
        {
            var parts = new List<string>();
            int value;
            parts.Add(DwmGetWindowAttribute(hwnd, 1, out value, 4) == 0 ? "ncrendering=" + (value != 0 ? "on" : "off") : "ncrendering=?");
            parts.Add(DwmGetWindowAttribute(hwnd, 14, out value, 4) == 0 ? "cloaked=" + value : "cloaked=?");
            RECT frame;
            if (DwmGetWindowRect(hwnd, 9, out frame, 16) == 0) parts.Add("frame=" + frame.Left + "," + frame.Top + "-" + frame.Right + "," + frame.Bottom);
            if (DwmGetWindowAttribute(hwnd, 33, out value, 4) == 0) parts.Add("corners=" + value);
            if (DwmGetWindowAttribute(hwnd, 38, out value, 4) == 0) parts.Add("backdrop=" + value);
            if (DwmGetWindowAttribute(hwnd, 20, out value, 4) == 0) parts.Add("dark=" + value);
            return string.Join(" ", parts);
        }

        public static string HitName(long code)
        {
            switch (code)
            {
                case -2: return "HTERROR";
                case -1: return "HTTRANSPARENT";
                case 0: return "HTNOWHERE";
                case 1: return "HTCLIENT";
                case 2: return "HTCAPTION";
                case 3: return "HTSYSMENU";
                case 4: return "HTGROWBOX";
                case 8: return "HTMINBUTTON";
                case 9: return "HTMAXBUTTON";
                case 10: return "HTLEFT";
                case 11: return "HTRIGHT";
                case 12: return "HTTOP";
                case 13: return "HTTOPLEFT";
                case 14: return "HTTOPRIGHT";
                case 15: return "HTBOTTOM";
                case 16: return "HTBOTTOMLEFT";
                case 17: return "HTBOTTOMRIGHT";
                case 18: return "HTBORDER";
                case 20: return "HTCLOSE";
                case 21: return "HTHELP";
                case 999: return "no answer";
                default: return "HT" + code;
            }
        }

        /// <summary>What `hwnd` answers to WM_NCHITTEST at a screen point (999: no answer in 500 ms).</summary>
        public static long NcHitTest(IntPtr hwnd, int x, int y)
        {
            UIntPtr result;
            IntPtr l = (IntPtr)(((y & 0xFFFF) << 16) | (x & 0xFFFF));
            if (SendMessageTimeoutW(hwnd, 0x0084, UIntPtr.Zero, l, 0x0002, 500, out result) == IntPtr.Zero) return 999;
            return (long)(short)(ulong)result;
        }

        /// <summary>The deepest visible child of `top` under a screen point, or `top` itself.</summary>
        public static IntPtr Deepest(IntPtr top, int x, int y)
        {
            IntPtr at = top;
            for (int depth = 0; depth < 8; depth++)
            {
                var point = new POINT { X = x, Y = y };
                ScreenToClient(at, ref point);
                IntPtr child = ChildWindowFromPointEx(at, point, 0x0001); // CWP_SKIPINVISIBLE
                if (child == IntPtr.Zero || child == at) break;
                at = child;
            }
            return at;
        }

        /// <summary>The window a click at a screen point reaches, and its top-level window.</summary>
        public static string AtPoint(int x, int y)
        {
            IntPtr hit = WindowFromPoint(new POINT { X = x, Y = y });
            IntPtr root = GetAncestor(hit, 2);
            return ClassOf(hit) + (root != hit ? " in " + ClassOf(root) + " '" + TitleOf(root) + "'" : " '" + TitleOf(hit) + "'");
        }

        static readonly (int Id, string Name)[] CursorIds =
        {
            (32512, "arrow"), (32513, "ibeam"), (32514, "wait"), (32515, "cross"), (32516, "uparrow"),
            (32642, "size-nwse"), (32643, "size-nesw"), (32644, "size-we"), (32645, "size-ns"), (32646, "size-all"),
            (32648, "no"), (32649, "hand"), (32650, "appstarting"), (32651, "help"),
        };

        /// <summary>The cursor on screen now, by name for the system ones.</summary>
        public static string Cursor()
        {
            var info = new CURSORINFO { Size = Marshal.SizeOf(typeof(CURSORINFO)) };
            if (!GetCursorInfo(ref info)) return "?";
            if (info.Cursor == IntPtr.Zero) return "hidden";
            foreach (var (id, name) in CursorIds)
            {
                if (LoadCursorW(IntPtr.Zero, (IntPtr)id) == info.Cursor) return name;
            }
            return "other 0x" + info.Cursor.ToInt64().ToString("X");
        }

        public static bool IsResizeCursor(string name) { return name.StartsWith("size-"); }

        public static long Foreground() { return GetForegroundWindow().ToInt64(); }

        /// <summary>Sends WM_NCACTIVATE as Windows does when activation moves; returns what the window answered.</summary>
        public static long NcActivate(IntPtr hwnd, bool active)
        {
            UIntPtr result;
            SendMessageTimeoutW(hwnd, 0x0086, (UIntPtr)(active ? 1u : 0u), IntPtr.Zero, 0x0002, 500, out result);
            return (long)(ulong)result;
        }

        static void PointerTo(int x, int y)
        {
            int w = GetSystemMetrics(0), h = GetSystemMetrics(1);
            uint nx = (uint)Math.Round(x * 65535.0 / (w - 1));
            uint ny = (uint)Math.Round(y * 65535.0 / (h - 1));
            mouse_event(0x8001, nx, ny, 0, UIntPtr.Zero); // MOVE | ABSOLUTE
        }

        public sealed class Step
        {
            public int X, Y;
            public double At;
            public string Cursor, Window;
        }

        public sealed class Recording
        {
            public int X, Y, Width, Height;
            public List<byte[]> Frames = new List<byte[]>();
            public List<double> Times = new List<double>();
            public List<int[]> Pointer = new List<int[]>();
            public List<Step> Steps = new List<Step>();
        }

        /// <summary>
        /// Moves the pointer along `path` (x, y pairs), one point every `stepMs`,
        /// grabbing the area (x, y, width, height) as fast as it can all the
        /// while and noting at each point the cursor and the window under it.
        /// Then grabs on for `afterMs`.
        /// </summary>
        public static Recording Sweep(int x, int y, int width, int height, int[] path, int stepMs, int afterMs, int maxFrames)
        {
            var rec = new Recording { X = x, Y = y, Width = width, Height = height };
            var clock = Stopwatch.StartNew();
            int[] pointer = { -1, -1 };
            using (var grabber = new Frames.Grabber(x, y, width, height))
            {
                Action<int> grab = ms =>
                {
                    var span = Stopwatch.StartNew();
                    do
                    {
                        if (rec.Frames.Count < maxFrames)
                        {
                            rec.Frames.Add(grabber.Grab());
                            rec.Times.Add(clock.Elapsed.TotalMilliseconds);
                            rec.Pointer.Add(new[] { pointer[0], pointer[1] });
                        }
                        else Thread.Sleep(4);
                    } while (span.ElapsedMilliseconds < ms);
                };
                for (int i = 0; i + 1 < path.Length; i += 2)
                {
                    pointer = new[] { path[i], path[i + 1] };
                    PointerTo(path[i], path[i + 1]);
                    grab(Math.Max(1, stepMs / 2));
                    rec.Steps.Add(new Step { X = path[i], Y = path[i + 1], At = clock.Elapsed.TotalMilliseconds, Cursor = Cursor(), Window = AtPoint(path[i], path[i + 1]) });
                    grab(Math.Max(1, stepMs - stepMs / 2));
                }
                grab(afterMs);
            }
            return rec;
        }

        /// <summary>Grabs the area for `ms` after running `act`, as fast as it can.</summary>
        public static Recording During(int x, int y, int width, int height, Action act, int ms, int maxFrames)
        {
            var rec = new Recording { X = x, Y = y, Width = width, Height = height };
            var clock = Stopwatch.StartNew();
            using (var grabber = new Frames.Grabber(x, y, width, height))
            {
                rec.Frames.Add(grabber.Grab());
                rec.Times.Add(0);
                rec.Pointer.Add(new[] { -1, -1 });
                act();
                while (clock.ElapsedMilliseconds < ms && rec.Frames.Count < maxFrames)
                {
                    rec.Frames.Add(grabber.Grab());
                    rec.Times.Add(clock.Elapsed.TotalMilliseconds);
                    rec.Pointer.Add(new[] { -1, -1 });
                }
            }
            return rec;
        }

        /// <summary>
        /// How many pixels of a frame, in the rectangle (left, top, right,
        /// bottom, in the frame's pixels), differ from the colour (r, g, b) by
        /// more than `tolerance` in any channel; columns within `skip` of
        /// `skipX` are left out (where the pointer magnifies icons).
        /// </summary>
        public static int OffColour(byte[] frame, int width, int left, int top, int right, int bottom, int r, int g, int b, int tolerance, int skipX, int skip)
        {
            int count = 0;
            for (int yy = top; yy < bottom; yy++)
            {
                for (int xx = left; xx < right; xx++)
                {
                    if (skip > 0 && Math.Abs(xx - skipX) <= skip) continue;
                    int i = (yy * width + xx) * 4;
                    int d = Math.Max(Math.Abs(frame[i + 2] - r), Math.Max(Math.Abs(frame[i + 1] - g), Math.Abs(frame[i] - b)));
                    if (d > tolerance) count++;
                }
            }
            return count;
        }

        /// <summary>How many pixels in the rectangle differ between two frames by more than `tolerance`.</summary>
        public static int Changed(byte[] a, byte[] b, int width, int left, int top, int right, int bottom, int tolerance)
        {
            int count = 0;
            for (int yy = top; yy < bottom; yy++)
            {
                for (int xx = left; xx < right; xx++)
                {
                    int i = (yy * width + xx) * 4;
                    int d = Math.Max(Math.Abs(a[i + 2] - b[i + 2]), Math.Max(Math.Abs(a[i + 1] - b[i + 1]), Math.Abs(a[i] - b[i])));
                    if (d > tolerance) count++;
                }
            }
            return count;
        }
    }
}
