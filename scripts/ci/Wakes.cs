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

    /// <summary>The share of all processors that processes use, by the cycles they were given.
    /// By Windows' ticks a thread that runs as the tick falls pays for all 15.6 ms and one
    /// between two ticks for none: the same work read 0.13 % on one machine and 1.003 % on
    /// another, whose cycles were 1.31 times as many (jobs 161375776069 and 161416719589).</summary>
    public static class Cpu
    {
        [DllImport("kernel32.dll", SetLastError = true)] static extern IntPtr OpenProcess(uint access, bool inherit, uint id);
        [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
        [DllImport("kernel32.dll")] static extern bool QueryProcessCycleTime(IntPtr process, out ulong cycles);
        [DllImport("kernel32.dll")] static extern bool QueryThreadCycleTime(IntPtr thread, out ulong cycles);
        [DllImport("kernel32.dll")] static extern IntPtr GetCurrentThread();

        const uint ProcessQueryLimitedInformation = 0x1000;
        const int NoSuchProcess = 87;
        static double perMs;

        /// <summary>The cycles of each process so far, threads that ended included.</summary>
        public static Dictionary<int, ulong> Take(int[] pids)
        {
            var all = new Dictionary<int, ulong>();
            foreach (int pid in pids)
            {
                IntPtr handle = OpenProcess(ProcessQueryLimitedInformation, false, (uint)pid);
                if (handle == IntPtr.Zero)
                {
                    int why = Marshal.GetLastWin32Error();
                    if (why == NoSuchProcess) continue;
                    throw new InvalidOperationException("process " + pid + " can't be read: error " + why);
                }
                try
                {
                    if (!QueryProcessCycleTime(handle, out ulong cycles)) throw new InvalidOperationException("QueryProcessCycleTime failed for process " + pid);
                    all[pid] = cycles;
                }
                finally
                {
                    CloseHandle(handle);
                }
            }
            return all;
        }

        /// <summary>The cycles a thread is charged for a millisecond of running, read from one
        /// that does nothing else. The most of twenty tries: another thread in between only
        /// takes from it.</summary>
        public static double CyclesPerMs()
        {
            if (perMs > 0) return perMs;
            for (int i = 0; i < 20; i++)
            {
                ulong from = Own();
                var clock = System.Diagnostics.Stopwatch.StartNew();
                while (clock.Elapsed.TotalMilliseconds < 20) { }
                double ms = clock.Elapsed.TotalMilliseconds;
                perMs = Math.Max(perMs, (Own() - from) / ms);
            }
            if (perMs <= 0) throw new InvalidOperationException("Windows gave no cycles for a thread that ran for 400 ms");
            return perMs;
        }

        /// <summary>What part of all processors, in percent, `cycles` over `ms` are.</summary>
        public static double Percent(double cycles, double ms)
        {
            return 100 * cycles / CyclesPerMs() / (ms * Environment.ProcessorCount);
        }

        /// <summary>What part the processes used since `before`, in percent.</summary>
        public static double Since(Dictionary<int, ulong> before, double ms)
        {
            var pids = new int[before.Count];
            before.Keys.CopyTo(pids, 0);
            double cycles = 0;
            foreach (var now in Take(pids)) cycles += now.Value - before[now.Key];
            return Percent(cycles, ms);
        }

        /// <summary>Uses `percent` of all processors for `ms`, in bursts as an app's timers do,
        /// and says what the cycles make of it.</summary>
        public static double Read(double percent, double ms)
        {
            CyclesPerMs();
            double read = 0;
            var thread = new System.Threading.Thread(() =>
            {
                double share = percent / 100 * Environment.ProcessorCount, ran = 0;
                ulong from = Own();
                var clock = System.Diagnostics.Stopwatch.StartNew();
                while (clock.Elapsed.TotalMilliseconds < ms)
                {
                    double at = clock.Elapsed.TotalMilliseconds, owed = at * share - ran;
                    while (clock.Elapsed.TotalMilliseconds - at < owed) { }
                    ran += clock.Elapsed.TotalMilliseconds - at;
                    System.Threading.Thread.Sleep(20);
                }
                read = Percent(Own() - from, clock.Elapsed.TotalMilliseconds);
            });
            thread.Start();
            thread.Join();
            return read;
        }

        /// <summary>Throws unless a load over `limit` percent reads as over it and one under it
        /// as under it, on this machine, now.</summary>
        public static string Proof(double limit)
        {
            double over = Read(limit * 1.5, 5000), under = Read(limit * 0.5, 5000);
            string said = string.Format(System.Globalization.CultureInfo.InvariantCulture,
                "{0:0} cycles a ms; a load of {1:0.0##} % reads {2:0.000} %, one of {3:0.0##} % reads {4:0.000} %",
                CyclesPerMs(), limit * 1.5, over, limit * 0.5, under);
            if (over < limit || under >= limit) throw new InvalidOperationException("CPU by cycles can't be judged here: " + said);
            return said;
        }

        static ulong Own()
        {
            if (!QueryThreadCycleTime(GetCurrentThread(), out ulong cycles)) throw new InvalidOperationException("QueryThreadCycleTime failed");
            return cycles;
        }
    }
}
