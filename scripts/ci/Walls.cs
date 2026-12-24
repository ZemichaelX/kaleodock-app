// Windows' own wallpaper, read and set through the documented
// IDesktopWallpaper as Windows' Settings do, for wallpaper.ps1.
using System;
using System.Runtime.InteropServices;
namespace KaleoCi {
    [StructLayout(LayoutKind.Sequential)]
    public struct WallRect { public int Left, Top, Right, Bottom; }

    [ComImport, Guid("43826d1e-e718-42ee-bc55-a1e261c37bfe"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    public interface IWallItem {
        void BindToHandler(IntPtr context, ref Guid handler, ref Guid wanted, out IntPtr found);
        void GetParent(out IWallItem parent);
        void GetDisplayName(uint form, [MarshalAs(UnmanagedType.LPWStr)] out string name);
        void GetAttributes(uint mask, out uint found);
        void Compare(IWallItem other, uint hint, out int order);
    }

    [ComImport, Guid("b63ea76d-1f85-456f-a19c-48159efa858b"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    public interface IWallItems {
        void BindToHandler(IntPtr context, ref Guid handler, ref Guid wanted, out IntPtr found);
        void GetPropertyStore(int flags, ref Guid wanted, out IntPtr found);
        void GetPropertyDescriptionList(IntPtr key, ref Guid wanted, out IntPtr found);
        void GetAttributes(int flags, uint mask, out uint found);
        void GetCount(out uint count);
        void GetItemAt(uint index, out IWallItem item);
        void EnumItems(out IntPtr all);
    }

    [ComImport, Guid("b92b56a9-8b55-4e14-9a89-0199bbb6f93b"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    public interface IWalls {
        void SetWallpaper([MarshalAs(UnmanagedType.LPWStr)] string screen, [MarshalAs(UnmanagedType.LPWStr)] string file);
        void GetWallpaper([MarshalAs(UnmanagedType.LPWStr)] string screen, [MarshalAs(UnmanagedType.LPWStr)] out string file);
        void GetMonitorDevicePathAt(uint index, [MarshalAs(UnmanagedType.LPWStr)] out string screen);
        void GetMonitorDevicePathCount(out uint count);
        void GetMonitorRECT([MarshalAs(UnmanagedType.LPWStr)] string screen, out WallRect place);
        void SetBackgroundColor(uint colour);
        void GetBackgroundColor(out uint colour);
        void SetPosition(int position);
        void GetPosition(out int position);
        void SetSlideshow(IWallItems items);
        void GetSlideshow(out IWallItems items);
        void SetSlideshowOptions(int options, uint everyMs);
        void GetSlideshowOptions(out int options, out uint everyMs);
        void AdvanceSlideshow([MarshalAs(UnmanagedType.LPWStr)] string screen, int direction);
        void GetStatus(out int status);
        void Enable([MarshalAs(UnmanagedType.Bool)] bool on);
    }

    public static class Walls {
        const uint FileSystemPath = 0x80058000;
        const int SlideshowOn = 2;

        [DllImport("shell32.dll", CharSet = CharSet.Unicode, PreserveSig = false)]
        static extern void SHCreateItemFromParsingName(string path, IntPtr context, ref Guid wanted, [MarshalAs(UnmanagedType.Interface)] out IWallItem item);
        [DllImport("shell32.dll", PreserveSig = false)]
        static extern void SHCreateShellItemArrayFromShellItem(IWallItem item, ref Guid wanted, [MarshalAs(UnmanagedType.Interface)] out IWallItems items);

        static IWalls Make() {
            var type = Type.GetTypeFromCLSID(new Guid("c2cf3110-460e-4fc1-b9d0-8a1c0c9cc4bd"), true);
            return (IWalls)Activator.CreateInstance(type);
        }

        // The file on the first connected screen.
        public static string File() {
            var walls = Make();
            uint count;
            walls.GetMonitorDevicePathCount(out count);
            for (uint at = 0; at < count; at++) {
                string screen;
                walls.GetMonitorDevicePathAt(at, out screen);
                WallRect place;
                try { walls.GetMonitorRECT(screen, out place); } catch (COMException) { continue; }
                if (place.Right <= place.Left) continue;
                string file;
                walls.GetWallpaper(screen, out file);
                return file;
            }
            return "";
        }

        // The slideshow's folder, or nothing with none on.
        public static string Slides() {
            var walls = Make();
            int status;
            walls.GetStatus(out status);
            if ((status & SlideshowOn) == 0) return "";
            IWallItems items;
            walls.GetSlideshow(out items);
            IWallItem first;
            items.GetItemAt(0, out first);
            string path;
            first.GetDisplayName(FileSystemPath, out path);
            return path;
        }

        public static int Position() {
            int position;
            Make().GetPosition(out position);
            return position;
        }

        public static void Set(string file, int position) {
            var walls = Make();
            walls.SetWallpaper(null, file);
            walls.SetPosition(position);
        }

        public static void SetSlides(string folder) {
            var itemId = typeof(IWallItem).GUID;
            var itemsId = typeof(IWallItems).GUID;
            IWallItem item;
            SHCreateItemFromParsingName(folder, IntPtr.Zero, ref itemId, out item);
            IWallItems items;
            SHCreateShellItemArrayFromShellItem(item, ref itemsId, out items);
            var walls = Make();
            walls.SetSlideshow(items);
            walls.SetSlideshowOptions(0, 1800000);
        }
    }
}
