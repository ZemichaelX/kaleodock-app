// Counts how often each thread of the dock's processes wakes while it
// idles, and the CPU cycles it spends (measure.ps1). Windows charges
// process CPU time in 15.6 ms ticks, too coarse to tell 0.05% from 0.1%
// over 30 s; a thread's context switches count its wakes exactly, and its
// cycle count is exact too. Threads are named as their code names them
// (Rust's named threads, Chromium's), which says what woke.
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;

namespace KaleoCi
{
    public static class Wakes
    {
        [DllImport("ntdll.dll")] static extern int NtQuerySystemInformation(int infoClass, IntPtr buffer, int length, out int needed);
        [DllImport("kernel32.dll")] static extern IntPtr OpenThread(uint access, bool inherit, uint id);
        [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
        [DllImport("kernel32.dll")] static extern bool QueryThreadCycleTime(IntPtr thread, out ulong cycles);
        [DllImport("kernel32.dll")] static extern int GetThreadDescription(IntPtr thread, out IntPtr description);
        [DllImport("kernel32.dll")] static extern IntPtr LocalFree(IntPtr memory);

        const int SystemProcessInformation = 5;
        const int InfoLengthMismatch = unchecked((int)0xC0000004);
        const uint ThreadQueryLimitedInformation = 0x0800;
        // SYSTEM_PROCESS_INFORMATION and SYSTEM_THREAD_INFORMATION on x64.
        const int ProcessId = 0x50, ThreadsAt = 0x100, ThreadSize = 0x50;
        const int ThreadId = 0x30, ContextSwitches = 0x40;

        public sealed class Thread
        {
            public int Pid, Tid;
            public long Switches;
            public ulong Cycles;
            public string Name = "";
        }

        /// <summary>One thread's wakes and cycles between two snapshots.</summary>
        public sealed class Row
        {
            public int Pid, Tid;
            public string Name = "";
            public long Wakes;
            public double MegaCycles;
        }

        /// <summary>Every thread of `pids` now.</summary>
        public static Dictionary<int, Thread> Take(int[] pids)
        {
            var wanted = new HashSet<int>(pids);
            var threads = new Dictionary<int, Thread>();
            int length = 1 << 20;
            while (true)
            {
                IntPtr buffer = Marshal.AllocHGlobal(length);
                try
                {
                    int status = NtQuerySystemInformation(SystemProcessInformation, buffer, length, out int needed);
                    if (status == InfoLengthMismatch)
                    {
                        length = Math.Max(length * 2, needed + (1 << 16));
                        continue;
                    }
                    if (status != 0) throw new InvalidOperationException("NtQuerySystemInformation: 0x" + status.ToString("X8"));
                    int offset = 0;
                    while (true)
                    {
                        IntPtr entry = buffer + offset;
                        int next = Marshal.ReadInt32(entry, 0);
                        int count = Marshal.ReadInt32(entry, 4);
                        int pid = (int)Marshal.ReadInt64(entry, ProcessId);
                        if (wanted.Contains(pid))
                        {
                            for (int i = 0; i < count; i++)
                            {
                                IntPtr t = entry + ThreadsAt + i * ThreadSize;
                                int tid = (int)Marshal.ReadInt64(t, ThreadId);
                                threads[tid] = new Thread { Pid = pid, Tid = tid, Switches = (uint)Marshal.ReadInt32(t, ContextSwitches) };
                            }
                        }
                        if (next == 0) break;
                        offset += next;
                    }
                    break;
                }
                finally
                {
                    Marshal.FreeHGlobal(buffer);
                }
            }
            foreach (var thread in threads.Values)
            {
                IntPtr handle = OpenThread(ThreadQueryLimitedInformation, false, (uint)thread.Tid);
                if (handle == IntPtr.Zero) continue;
                try
                {
                    if (QueryThreadCycleTime(handle, out ulong cycles)) thread.Cycles = cycles;
                    if (GetThreadDescription(handle, out IntPtr description) >= 0 && description != IntPtr.Zero)
                    {
                        thread.Name = Marshal.PtrToStringUni(description) ?? "";
                        LocalFree(description);
                    }
                }
                finally
                {
                    CloseHandle(handle);
                }
            }
            return threads;
        }

        /// <summary>What each thread of `pids` did since `before`, busiest first. A thread that
        /// started since counts from zero; one that ended is missed (its process's total is not).</summary>
        public static Row[] Since(Dictionary<int, Thread> before, int[] pids)
        {
            var rows = new List<Row>();
            foreach (var now in Take(pids).Values)
            {
                before.TryGetValue(now.Tid, out Thread then);
                bool same = then != null && then.Pid == now.Pid;
                long wakes = now.Switches - (same ? then.Switches : 0);
                ulong cycles = now.Cycles - (same && now.Cycles >= then.Cycles ? then.Cycles : 0);
                string name = now.Name.Length > 0 ? now.Name : (same ? then.Name : "");
                rows.Add(new Row { Pid = now.Pid, Tid = now.Tid, Name = name, Wakes = wakes, MegaCycles = cycles / 1e6 });
            }
            rows.Sort((a, b) => b.Wakes != a.Wakes ? b.Wakes.CompareTo(a.Wakes) : b.MegaCycles.CompareTo(a.MegaCycles));
            return rows.ToArray();
        }
    }
}
