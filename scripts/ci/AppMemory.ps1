# What the app's own process (kaleo-dock.exe, not WebView2) holds in Task
# Manager's Memory column (its private working set), page by page: each
# page Windows counts in the working set and does not share is put under
# what owns its region. A DLL or the exe (by file name), a heap (the
# process heap or another, by its order), the thread stacks, or any other
# private region (VirtualAlloc, large heap blocks), listed by allocation.
# Nothing but our own process is read, and only how its memory is used.

Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

namespace KaleoCi {
public static class AppMemory {
    [StructLayout(LayoutKind.Sequential)]
    struct MEMORY_BASIC_INFORMATION {
        public IntPtr BaseAddress, AllocationBase;
        public uint AllocationProtect; public ushort PartitionId;
        public IntPtr RegionSize;
        public uint State, Protect, Type;
    }
    [StructLayout(LayoutKind.Sequential)]
    struct WS_EX { public IntPtr VirtualAddress; public UIntPtr Attributes; }
    [StructLayout(LayoutKind.Sequential)]
    struct HEAPLIST32 { public UIntPtr dwSize; public uint th32ProcessID; public UIntPtr th32HeapID; public uint dwFlags; }
    [StructLayout(LayoutKind.Sequential)]
    struct THREADENTRY32 { public uint dwSize, cntUsage, th32ThreadID, th32OwnerProcessID; public int tpBasePri, tpDeltaPri; public uint dwFlags; }
    [StructLayout(LayoutKind.Sequential)]
    struct THREAD_BASIC_INFORMATION { public int ExitStatus; public IntPtr TebBaseAddress, UniqueProcess, UniqueThread, AffinityMask; public int Priority, BasePriority; }

    [DllImport("kernel32.dll", SetLastError = true)] static extern IntPtr OpenProcess(uint access, bool inherit, int pid);
    [DllImport("kernel32.dll", SetLastError = true)] static extern IntPtr OpenThread(uint access, bool inherit, uint tid);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
    [DllImport("kernel32.dll")] static extern IntPtr VirtualQueryEx(IntPtr p, IntPtr addr, out MEMORY_BASIC_INFORMATION info, IntPtr size);
    [DllImport("kernel32.dll", EntryPoint = "K32QueryWorkingSetEx")] static extern bool QueryWorkingSetEx(IntPtr p, [In, Out] WS_EX[] pages, int size);
    [DllImport("kernel32.dll", EntryPoint = "K32GetMappedFileNameW", CharSet = CharSet.Unicode)] static extern uint GetMappedFileName(IntPtr p, IntPtr addr, StringBuilder name, uint size);
    [DllImport("kernel32.dll", SetLastError = true)] static extern IntPtr CreateToolhelp32Snapshot(uint flags, uint pid);
    [DllImport("kernel32.dll")] static extern bool Heap32ListFirst(IntPtr snap, ref HEAPLIST32 list);
    [DllImport("kernel32.dll")] static extern bool Heap32ListNext(IntPtr snap, ref HEAPLIST32 list);
    [DllImport("kernel32.dll")] static extern bool Thread32First(IntPtr snap, ref THREADENTRY32 entry);
    [DllImport("kernel32.dll")] static extern bool Thread32Next(IntPtr snap, ref THREADENTRY32 entry);
    [DllImport("kernel32.dll")] static extern bool ReadProcessMemory(IntPtr p, IntPtr addr, out IntPtr value, IntPtr size, out IntPtr read);
    [DllImport("ntdll.dll")] static extern int NtQueryInformationThread(IntPtr t, int cls, out THREAD_BASIC_INFORMATION info, int size, IntPtr ret);

    const uint MEM_COMMIT = 0x1000, MEM_IMAGE = 0x1000000, MEM_MAPPED = 0x40000;
    const int PAGE = 4096;

    // Allocation bases of the heaps (their first segments), in the order
    // Windows lists them (the first is the process heap).
    static List<long> Heaps(int pid) {
        var heaps = new List<long>();
        IntPtr snap = CreateToolhelp32Snapshot(0x1, (uint)pid);
        if (snap == (IntPtr)(-1)) return heaps;
        var list = new HEAPLIST32 { dwSize = (UIntPtr)Marshal.SizeOf(typeof(HEAPLIST32)) };
        for (bool ok = Heap32ListFirst(snap, ref list); ok; ok = Heap32ListNext(snap, ref list))
            heaps.Add((long)list.th32HeapID.ToUInt64());
        CloseHandle(snap);
        return heaps;
    }

    // The stack base (from each thread's TEB) of every thread.
    static List<long> Stacks(IntPtr process, int pid) {
        var stacks = new List<long>();
        IntPtr snap = CreateToolhelp32Snapshot(0x4, 0);
        if (snap == (IntPtr)(-1)) return stacks;
        var entry = new THREADENTRY32 { dwSize = (uint)Marshal.SizeOf(typeof(THREADENTRY32)) };
        for (bool ok = Thread32First(snap, ref entry); ok; ok = Thread32Next(snap, ref entry)) {
            if (entry.th32OwnerProcessID != (uint)pid) continue;
            IntPtr thread = OpenThread(0x40, false, entry.th32ThreadID);
            if (thread == IntPtr.Zero) continue;
            THREAD_BASIC_INFORMATION info;
            if (NtQueryInformationThread(thread, 0, out info, Marshal.SizeOf(typeof(THREAD_BASIC_INFORMATION)), IntPtr.Zero) == 0) {
                IntPtr limit, read;
                // NT_TIB: ExceptionList, StackBase, StackLimit.
                if (ReadProcessMemory(process, info.TebBaseAddress + 2 * IntPtr.Size, out limit, (IntPtr)IntPtr.Size, out read))
                    stacks.Add((long)limit);
            }
            CloseHandle(thread);
        }
        CloseHandle(snap);
        return stacks;
    }

    // Owner name -> private working set bytes.
    public static Dictionary<string, long> Read(int pid) {
        var owners = new Dictionary<string, long>();
        IntPtr process = OpenProcess(0x0400 | 0x0010, false, pid);
        if (process == IntPtr.Zero) throw new Exception("the app's process could not be opened: " + Marshal.GetLastWin32Error());
        try {
            var heaps = Heaps(pid);
            var stackBases = new HashSet<long>();
            foreach (long limit in Stacks(process, pid)) {
                MEMORY_BASIC_INFORMATION s;
                if (VirtualQueryEx(process, (IntPtr)limit, out s, (IntPtr)Marshal.SizeOf(typeof(MEMORY_BASIC_INFORMATION))) != IntPtr.Zero)
                    stackBases.Add((long)s.AllocationBase);
            }
            // Heap segments after the first: a heap's later segments are
            // separate allocations, so a region whose allocation starts
            // inside no known heap and is not a stack is "other private".
            long address = 0;
            MEMORY_BASIC_INFORMATION m;
            var size = (IntPtr)Marshal.SizeOf(typeof(MEMORY_BASIC_INFORMATION));
            while (VirtualQueryEx(process, (IntPtr)address, out m, size) != IntPtr.Zero) {
                long regionSize = (long)m.RegionSize;
                if (m.State == MEM_COMMIT) {
                    long privatePages = PrivatePages(process, (long)m.BaseAddress, regionSize);
                    if (privatePages > 0) {
                        string owner = Owner(process, m, heaps, stackBases);
                        long had;
                        owners.TryGetValue(owner, out had);
                        owners[owner] = had + privatePages * PAGE;
                    }
                }
                address = (long)m.BaseAddress + regionSize;
                if (regionSize <= 0) break;
            }
        } finally {
            CloseHandle(process);
        }
        return owners;
    }

    static long PrivatePages(IntPtr process, long start, long size) {
        int count = (int)(size / PAGE);
        var pages = new WS_EX[count];
        for (int i = 0; i < count; i++) pages[i].VirtualAddress = (IntPtr)(start + (long)i * PAGE);
        if (!QueryWorkingSetEx(process, pages, count * Marshal.SizeOf(typeof(WS_EX)))) return 0;
        long found = 0;
        foreach (var page in pages) {
            ulong a = page.Attributes.ToUInt64();
            bool valid = (a & 1) != 0, shared = (a & (1UL << 15)) != 0;
            if (valid && !shared) found++;
        }
        return found;
    }

    static string Owner(IntPtr process, MEMORY_BASIC_INFORMATION m, List<long> heaps, HashSet<long> stackBases) {
        long allocation = (long)m.AllocationBase;
        if (m.Type == MEM_IMAGE || m.Type == MEM_MAPPED) {
            var name = new StringBuilder(1024);
            string file = GetMappedFileName(process, m.BaseAddress, name, 1024) > 0
                ? System.IO.Path.GetFileName(name.ToString()) : "?";
            return (m.Type == MEM_IMAGE ? "image " : "mapped ") + file;
        }
        int heap = heaps.IndexOf(allocation);
        if (heap == 0) return "heap: the process heap";
        if (heap > 0) return "heap: another heap (#" + heap + ")";
        if (stackBases.Contains(allocation)) return "thread stacks";
        return "other private at 0x" + allocation.ToString("x");
    }
}
}
'@

# Prints what the app's own process holds, largest first: every owner of
# 0.25 MB or more, the private regions with no known owner summed too.
function Write-AppMemory([int]$Id, [string]$Label) {
    $owners = [KaleoCi.AppMemory]::Read($Id)
    $threads = (Get-Process -Id $Id).Threads.Count
    $total = ($owners.Values | Measure-Object -Sum).Sum
    $other = ($owners.GetEnumerator() | Where-Object { $_.Key -like 'other private*' } | Measure-Object Value -Sum)
    Write-Host ("KALEO_APP_MEMORY {0}: {1:N1} MB private working set, {2} threads; other private regions {3:N1} MB in {4}" -f $Label, ($total / 1MB), $threads, ($other.Sum / 1MB), $other.Count)
    $owners.GetEnumerator() | Sort-Object Value -Descending | Where-Object { $_.Value -ge 256KB } | ForEach-Object {
        Write-Host ("KALEO_APP_MEMORY   {0,7:N2} MB  {1}" -f ($_.Value / 1MB), $_.Key)
    }
}
