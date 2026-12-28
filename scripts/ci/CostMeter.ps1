# What Kaleo costs while something happens: for dock-behind-cost.ps1 and
# widget-patch-cost.ps1. Dot-source it after Kaleo.ps1 and Memory.ps1.
Add-Type -Path (Join-Path $PSScriptRoot 'Wakes.cs')
# What it says is judged by its callers: it has to read a known load right first.
Write-Host "CPU by cycles: $([KaleoCi.Cpu]::Proof(1))"

# What Kaleo's processes used while $Work ran.
function Measure-While([int]$RootId, [scriptblock]$Work) {
    $tree = @(Get-DockProcessTree $RootId)
    $pids = [int[]]@($tree | ForEach-Object { [int]$_.ProcessId })
    $used = {
        $sum = @{}
        foreach ($id in $pids) {
            $proc = Get-Process -Id $id -ErrorAction SilentlyContinue
            if ($proc) { $sum[$id] = $proc.TotalProcessorTime.TotalMilliseconds }
        }
        $sum
    }
    $at = Get-LogLength
    $before = & $used
    $threads0 = [KaleoCi.Wakes]::Take($pids)
    $cycles0 = [KaleoCi.Cpu]::Take($pids)
    $clock = [Diagnostics.Stopwatch]::StartNew()
    & $Work
    $elapsed = $clock.Elapsed.TotalMilliseconds
    $cpuPercent = [KaleoCi.Cpu]::Since($cycles0, $elapsed)
    $threads = [KaleoCi.Wakes]::Since($threads0, $pids)
    $after = & $used
    $cpu = 0.0
    foreach ($id in $after.Keys) { $cpu += $after[$id] - ($before[$id] ?? 0) }
    $ended = @($pids | Where-Object { -not $after.ContainsKey($_) }).Count
    $reads = @([regex]::Matches([string](Read-LogSince $at), "read the colours behind its texts again.*?\bms=([\d.]+)") | ForEach-Object { [double]$_.Groups[1].Value })
    # The pages' own work: their scripts, their layout and what they draw.
    $pages = @($threads | Where-Object Name -eq 'CrRendererMain')
    $own = @($threads | Where-Object Pid -eq $RootId)
    return [pscustomobject]@{
        Seconds = [math]::Round($elapsed / 1000, 1)
        CpuPercent = [math]::Round($cpuPercent, 3)
        TickPercent = [math]::Round(100 * $cpu / ($elapsed * [Environment]::ProcessorCount), 3)
        WakesPerSecond = [math]::Round((($threads | Measure-Object Wakes -Sum).Sum ?? 0) / ($elapsed / 1000), 1)
        MegaCycles = [math]::Round((($threads | Measure-Object MegaCycles -Sum).Sum ?? 0), 1)
        OwnMegaCycles = [math]::Round((($own | Measure-Object MegaCycles -Sum).Sum ?? 0), 1)
        PageMegaCycles = [math]::Round((($pages | Measure-Object MegaCycles -Sum).Sum ?? 0), 1)
        Reads = $reads.Count
        ReadMs = if ($reads.Count) { [math]::Round(($reads | Measure-Object -Average).Average, 1) } else { 0 }
        SlowestMs = if ($reads.Count) { [math]::Round(($reads | Measure-Object -Maximum).Maximum, 1) } else { 0 }
        Ended = $ended
    }
}
