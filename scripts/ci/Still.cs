// Keeps a window of ours where it is, whatever Windows asks (backdrop.ps1).
//
// When the work area changes, Windows moves the windows on the desktop along
// with it: the dock taking the top 70 px pushed the backdrop from 0..720 to
// 70 and below. Undone a moment later, the move was still on screen for a
// frame, and the glitch watcher took the backdrop's end for the dock on its
// old edge (job 160187519849). So the move is refused before it happens.
//
// What came of it stands on the window as properties, for the checks to read
// from their own process: "KaleoHeld" once it is held, "KaleoMovesAsked",
// moves refused, and "KaleoMovesMade", times it stood somewhere else all the
// same.
using System;
using System.Runtime.InteropServices;

namespace KaleoCi
{
    public static class Still
    {
        [StructLayout(LayoutKind.Sequential)]
        public struct RECT { public int Left, Top, Right, Bottom; }

        [StructLayout(LayoutKind.Sequential)]
        public struct WINDOWPOS { public IntPtr Hwnd, After; public int X, Y, Width, Height; public uint Flags; }

        delegate IntPtr WindowProc(IntPtr hwnd, uint message, IntPtr wide, IntPtr param);

        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SetWindowLongPtrW(IntPtr hwnd, int index, WindowProc proc);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr CallWindowProcW(IntPtr proc, IntPtr hwnd, uint message, IntPtr wide, IntPtr param);
        [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr hwnd, IntPtr after, int x, int y, int width, int height, uint flags);
        [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool SetPropW(IntPtr hwnd, string name, IntPtr value);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr GetPropW(IntPtr hwnd, string name);

        const uint NoSize = 0x1, NoMove = 0x2, NoOrder = 0x4, NoActivate = 0x10;
        const int ProcIndex = -4; // GWLP_WNDPROC
        const uint Changing = 0x46, Changed = 0x47;
        // Where Windows keeps a minimised window.
        const int Parked = -32000;

        static readonly WindowProc Proc = Heard; // kept: Windows calls it as long as the window lives
        static IntPtr before;
        static RECT place;
        static int asked, made;

        /// <summary>From here on `hwnd` (of this process, one at most) stays at the place it has now.</summary>
        public static void Hold(IntPtr hwnd)
        {
            if (before != IntPtr.Zero || !GetWindowRect(hwnd, out place)) return;
            before = SetWindowLongPtrW(hwnd, ProcIndex, Proc);
            if (before != IntPtr.Zero) SetPropW(hwnd, "KaleoHeld", new IntPtr(1));
        }

        /// <summary>
        /// Takes the move and the new size out of `pos` where they lead away
        /// from `place`; true when it did. Going back to it is let through,
        /// and so is minimising.
        /// </summary>
        public static bool Refuse(ref WINDOWPOS pos, RECT place)
        {
            bool moves = (pos.Flags & NoMove) == 0 && (pos.X != place.Left || pos.Y != place.Top);
            bool sizes = (pos.Flags & NoSize) == 0 && (pos.Width != place.Right - place.Left || pos.Height != place.Bottom - place.Top);
            if (!moves && !sizes) return false;
            if ((pos.Flags & NoMove) == 0 && pos.X <= Parked && pos.Y <= Parked) return false;
            pos.Flags |= NoMove | NoSize;
            return true;
        }

        static IntPtr Heard(IntPtr hwnd, uint message, IntPtr wide, IntPtr param)
        {
            if (message == Changing)
            {
                var pos = Marshal.PtrToStructure<WINDOWPOS>(param);
                if (Refuse(ref pos, place))
                {
                    Marshal.StructureToPtr(pos, param, false);
                    SetPropW(hwnd, "KaleoMovesAsked", new IntPtr(++asked));
                }
            }
            else if (message == Changed)
            {
                RECT now;
                if (GetWindowRect(hwnd, out now) && now.Left > Parked
                    && (now.Left != place.Left || now.Top != place.Top || now.Right != place.Right || now.Bottom != place.Bottom))
                    SetPropW(hwnd, "KaleoMovesMade", new IntPtr(++made));
            }
            return CallWindowProcW(before, hwnd, message, wide, param);
        }

        /// <summary>
        /// A held window of any process: whether it is held (0 or 1), the
        /// moves it refused and the times it stood somewhere else.
        /// </summary>
        public static int[] State(IntPtr hwnd)
        {
            return new[] { GetPropW(hwnd, "KaleoHeld").ToInt32(), GetPropW(hwnd, "KaleoMovesAsked").ToInt32(), GetPropW(hwnd, "KaleoMovesMade").ToInt32() };
        }

        /// <summary>Asks a window of any process to go `down` pixels lower, as Windows does.</summary>
        public static bool Push(IntPtr hwnd, int down)
        {
            RECT now;
            return GetWindowRect(hwnd, out now) && SetWindowPos(hwnd, IntPtr.Zero, now.Left, now.Top + down, 0, 0, NoSize | NoOrder | NoActivate);
        }
    }
}
