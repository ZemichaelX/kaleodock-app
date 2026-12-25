# The dock's memory, every process it runs (the app, the watchdog, every
# WebView2 process), for measure.ps1 and memory-soak.ps1.
#
# For each process:
#   PrivateWsMB  private working set: Task Manager's Memory column.
#   CommitMB     private bytes: what the process has committed for itself,
#                in RAM or paged out (Task Manager's Commit size).
#   WorkingSetMB working set: everything it has in RAM, its share of DLLs
#                and other shared pages included. Summed over processes
#                this counts a page shared by six of them six times.
#   SharedSplitMB the working set with each shared page split between the
#                processes that share it (proportional set size): summed,
#                about what the whole tree holds in RAM.
#   Handles, Threads, GdiObjects, UserObjects  what the process holds, so
#                a leak of kernel, GDI or window objects shows by its kind.

if (-not ('KaleoCi.GuiObjects' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
namespace KaleoCi {
    public static class GuiObjects {
        [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint access, bool inherit, int pid);
        [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
        [DllImport("user32.dll")] static extern uint GetGuiResources(IntPtr process, uint flags);

        /// <summary>GDI (kind 0) or USER (kind 1) objects `pid` holds, or -1.</summary>
        public static long Count(int pid, uint kind) {
            IntPtr process = OpenProcess(0x1000, false, pid); // QUERY_LIMITED_INFORMATION
            if (process == IntPtr.Zero) return -1;
            try { return GetGuiResources(process, kind); } finally { CloseHandle(process); }
        }
    }
}
'@
}

if (-not ('KaleoCi.WorkingSet' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
namespace KaleoCi {
    public static class WorkingSet {
        [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint access, bool inherit, int pid);
        [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
        [DllImport("psapi.dll", SetLastError = true)] static extern bool QueryWorkingSet(IntPtr process, IntPtr buffer, int size);

        /// <summary>
        /// Bytes of `pid`'s working set with each shared page divided by
        /// the number of processes sharing it (Windows counts up to 7), or
        /// -1 if it can't be read.
        /// </summary>
        public static long SharedSplit(int pid) {
            IntPtr process = OpenProcess(0x0400 | 0x0010, false, pid); // QUERY_INFORMATION | VM_READ
            if (process == IntPtr.Zero) return -1;
            try {
                int size = 1 << 20;
                for (int attempt = 0; attempt < 6; attempt++) {
                    IntPtr buffer = Marshal.AllocHGlobal(size);
                    try {
                        if (QueryWorkingSet(process, buffer, size)) {
                            long entries = Marshal.ReadIntPtr(buffer).ToInt64();
                            double bytes = 0;
                            for (long i = 0; i < entries; i++) {
                                long entry = Marshal.ReadIntPtr(buffer, (int)((i + 1) * IntPtr.Size)).ToInt64();
                                bool shared = ((entry >> 8) & 1) == 1;
                                long count = (entry >> 5) & 7;
                                bytes += shared ? 4096.0 / Math.Max(1, count) : 4096.0;
                            }
                            return (long)bytes;
                        }
                        if (Marshal.GetLastWin32Error() != 24) return -1; // ERROR_BAD_LENGTH
                        long needed = (Marshal.ReadIntPtr(buffer).ToInt64() + 4096) * IntPtr.Size;
                        size = (int)Math.Max(needed, (long)size * 2);
                    } finally { Marshal.FreeHGlobal(buffer); }
                }
                return -1;
            } finally { CloseHandle(process); }
        }
    }
}
'@
}

# The dock's processes: the root and everything it started. A parent's id
# can be reused once it ends, so a process only counts as a child if it
# started after the process now holding that id. Without this, Windows'
# own csrss and winlogon (whose parent, a session's smss, ends at once)
# joined the tree whenever the dock or one of its processes was given
# that smss's old id, bringing dwm and fontdrvhost with them.
function Get-DockProcessTree([int]$RootId) {
    $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, Name, CommandLine, CreationDate
    $started = @{}
    foreach ($p in $all) { $started[[int]$p.ProcessId] = $p.CreationDate }
    $ids = [System.Collections.Generic.HashSet[int]]::new()
    [void]$ids.Add($RootId)
    do {
        $added = $false
        foreach ($p in $all) {
            $parent = [int]$p.ParentProcessId
            if ($ids.Contains($parent) -and $started[$parent] -le $p.CreationDate -and $ids.Add([int]$p.ProcessId)) { $added = $true }
        }
    } while ($added)
    # The watchdog is detached on purpose, so it isn't in the tree.
    foreach ($p in $all | Where-Object Name -eq 'kaleo-watchdog.exe') { [void]$ids.Add([int]$p.ProcessId) }
    return $all | Where-Object { $ids.Contains([int]$_.ProcessId) }
}

function Get-Role($p) {
    if ($p.Name -ne 'msedgewebview2.exe') { return $p.Name -replace '\.exe$', '' }
    if ($p.CommandLine -match '--type=([\w-]+)') {
        $type = $Matches[1]
        # network.mojom.NetworkService, storage.mojom.StorageService, ...
        if ($type -eq 'utility' -and $p.CommandLine -match '--utility-sub-type=([\w.]+)') { $type = "utility:$($Matches[1].Split('.')[0])" }
        return "webview2 $type"
    }
    return 'webview2 browser'
}

function Get-MemoryRows([int]$RootId) {
    $perf = @{}
    Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | ForEach-Object { $perf[[int]$_.IDProcess] = $_ }
    foreach ($p in Get-DockProcessTree $RootId) {
        $proc = Get-Process -Id $p.ProcessId -ErrorAction SilentlyContinue
        if (-not $proc) { continue }
        [pscustomobject]@{
            Role = Get-Role $p
            Pid = $p.ProcessId
            PrivateWsMB = [math]::Round(($perf[[int]$p.ProcessId].WorkingSetPrivate ?? 0) / 1MB, 1)
            CommitMB = [math]::Round($proc.PrivateMemorySize64 / 1MB, 1)
            WorkingSetMB = [math]::Round($proc.WorkingSet64 / 1MB, 1)
            SharedSplitMB = [math]::Round([math]::Max(0, [KaleoCi.WorkingSet]::SharedSplit([int]$p.ProcessId)) / 1MB, 1)
            Handles = $proc.HandleCount
            Threads = $proc.Threads.Count
            GdiObjects = [KaleoCi.GuiObjects]::Count([int]$p.ProcessId, 0)
            UserObjects = [KaleoCi.GuiObjects]::Count([int]$p.ProcessId, 1)
        }
    }
}
function Get-MemorySample([string]$When, [int]$RootId, [double]$AtSeconds) {
    $rows = @(Get-MemoryRows $RootId)
    $sample = [pscustomobject]@{
        When = $When
        AtSeconds = [math]::Round($AtSeconds)
        Processes = $rows.Count
        PrivateWsMB = [math]::Round(($rows | Measure-Object PrivateWsMB -Sum).Sum, 1)
        CommitMB = [math]::Round(($rows | Measure-Object CommitMB -Sum).Sum, 1)
        WorkingSetMB = [math]::Round(($rows | Measure-Object WorkingSetMB -Sum).Sum, 1)
        SharedSplitMB = [math]::Round(($rows | Measure-Object SharedSplitMB -Sum).Sum, 1)
        Breakdown = $rows
    }
    Write-Host "KALEO_MEMORY $($sample | ConvertTo-Json -Compress -Depth 3)"
    return $sample
}

# The same processes read every $EverySeconds from now until $UntilSeconds
# after the start, beside whatever the script does meanwhile: it runs in a
# thread of its own, so the use and the judged reading keep their moments.
# Reported, never judged: it shows when Windows takes pages back, so whether
# a reading stood on level ground or on a slope. $Rows is a reading of the
# tree (Get-MemoryRows); a process that started later isn't in it.
function Start-MemoryRow([object[]]$Rows, [Diagnostics.Stopwatch]$Clock, [int]$UntilSeconds, [int]$EverySeconds = 5) {
    $roles = [ordered]@{}
    foreach ($row in $Rows) { $roles[[string][int]$row.Pid] = $row.Role }
    $next = [math]::Ceiling($Clock.Elapsed.TotalSeconds / $EverySeconds) * $EverySeconds
    return Start-ThreadJob -ArgumentList $roles, $Clock, $next, $UntilSeconds, $EverySeconds -ScriptBlock {
        param($roles, $clock, $next, $until, $every)
        $ErrorActionPreference = 'Stop'
        $only = ($roles.Keys | ForEach-Object { "IDProcess = $_" }) -join ' OR '
        for (; $next -le $until; $next += $every) {
            $wait = $next - $clock.Elapsed.TotalSeconds
            # A slow read before this one: leave this one out, don't read twice at once.
            if ($wait -le -$every) { continue }
            if ($wait -gt 0) { Start-Sleep -Milliseconds ([int]($wait * 1000)) }
            $at = $clock.Elapsed.TotalSeconds
            $read = @(Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter $only -Property IDProcess, WorkingSetPrivate, PrivateBytes)
            $free = (Get-CimInstance Win32_OperatingSystem -Property FreePhysicalMemory).FreePhysicalMemory
            $by = [ordered]@{}
            foreach ($id in $roles.Keys) {
                $process = $read | Where-Object { [string][int]$_.IDProcess -eq $id } | Select-Object -First 1
                # Two renderers are two entries; a process that ended has none.
                if ($process) { $by["$($roles[$id]) $id"] = [math]::Round($process.WorkingSetPrivate / 1MB, 1) }
            }
            [pscustomobject]@{
                AtSeconds = [math]::Round($at, 1)
                PrivateWsMB = [math]::Round(($read | Measure-Object WorkingSetPrivate -Sum).Sum / 1MB, 1)
                CommitMB = [math]::Round(($read | Measure-Object PrivateBytes -Sum).Sum / 1MB, 1)
                FreeRamMB = [math]::Round($free / 1KB)
                ByProcess = $by
            }
        }
    }
}

# Waits for the row to end, prints each reading and returns them. What went
# wrong is printed, never thrown: nothing is judged by it.
function Receive-MemoryRow([string]$When, $Job) {
    $failed = @()
    $readings = @(Receive-Job $Job -Wait -AutoRemoveJob -ErrorAction SilentlyContinue -ErrorVariable failed)
    foreach ($reading in $readings) { Write-Host "KALEO_MEMORY_ROW $When $($reading | ConvertTo-Json -Compress)" }
    if ($failed) { Write-Host "KALEO_MEMORY_ROW ${When} stopped after $($readings.Count) readings: $($failed[0])" }
    return $readings
}
