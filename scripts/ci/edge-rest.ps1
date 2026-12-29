# A pointer at the edge brings a hidden dock out, however it came there
# (KD-473), on real Windows. In a look round the pointer jumped to the edge
# half a second after the dock had gone and lay still: the dock's page said
# nothing of it, and the dock stayed away for 10 s, with no taskbar either.
#
# - thrown to the edge: one jump, then still, again and again, from while
#   the dock slides out to 1.5 s after it has gone. It comes out each time.
#   How often the page had missed it is said, not judged, by how long
#   after the dock had gone the pointer came;
# - with -Starts, only this: the same after the first hide of a new start,
#   that many times. The page missed 3 of 128 first ones on the test
#   machines and none of about 1,490 later ones. It needs nothing of the
#   mend's, so it runs on a build without it too: -BenchDir is that build's;
# - the page misses it every time (the test build, edge-unheard): the dock
#   comes out all the same, stays while the pointer rests there, and hides
#   again after it;
# - another window lies over the strip, always on top, and the pointer comes
#   to rest there: the dock stays away. The window goes and the pointer
#   doesn't move: the dock comes out. The page hears nothing in this one
#   (edge-unheard), so it is Windows' word alone that is judged;
# - a window dragged to the edge brings nothing out while the button is
#   held;
# - what it costs while the pointer moves about and the dock is hidden:
#   said, not judged.
#
# -Expect caught puts the fault back (edge-page-only: Windows isn't asked)
# and passes only if both cases in which the page misses it go red. A case
# this PC can't set up is NOT JUDGED, which is not a pass: either run fails
# for it, and the last line names them.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$BenchDir,
    [ValidateSet('clean', 'caught')] [string]$Expect = 'clean',
    [int]$Starts = 0
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"

$script:rows = [System.Collections.Generic.List[string]]::new()
$script:red = [System.Collections.Generic.List[string]]::new()
$script:green = [System.Collections.Generic.List[string]]::new()
$script:unjudged = [System.Collections.Generic.List[string]]::new()
$missed = "Windows said that the pointer is at the edge, the page didn't"

function Say([string]$Word, [string]$Case, [string]$Why) {
    Write-Host "  $Word | $Case | $Why"
    $script:rows.Add("$Word | $Case | $Why")
}
function Pass([string]$Case, [string]$Why) { $script:green.Add($Case); Say 'PASS' $Case $Why }
function Fail([string]$Case, [string]$Why) { $script:red.Add($Case); Say 'FAIL' $Case $Why }
function Skip([string]$Case, [string]$Why) { $script:unjudged.Add($Case); Say 'NOT JUDGED' $Case $Why }

function Get-Dock { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock') }
function Test-DockAt($At) { (Get-WindowAtPoint $At.X $At.Y) -eq (Get-Dock) }

# How long until the dock is at $At, or -1 after $WithinMs.
function Wait-Out($At, [int]$WithinMs = 3000) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ($clock.ElapsedMilliseconds -lt $WithinMs) {
        if (Test-DockAt $At) { return [int]$clock.ElapsedMilliseconds }
        Start-Sleep -Milliseconds 5
    }
    return -1
}

# A start of the dock, and where its log begins.
$script:began = 0
function Start-Fresh([string]$Flags) {
    $script:began = Get-LogLength
    return Start-Dock $bench $Flags
}

# Whether the dock is hidden now: not at its place, and the last it said of
# the two is that it had gone. A dock on its way in or out is not.
function Test-Hidden($At) {
    if (Test-DockAt $At) { return $false }
    $last = [regex]::Matches([string](Read-LogSince $script:began), 'dock: (hidden|revealed)') | Select-Object -Last 1
    return $null -ne $last -and $last.Groups[1].Value -eq 'hidden'
}

# The pointer goes away; back once the dock has gone, or with $Sliding while
# its glass is still on its way out. One that was hidden already counts: with
# "Always" a new start hides after 2 s by itself, and no new word of it comes
# (run 52020865148 waited for one).
function Wait-Gone($At, [switch]$Sliding) {
    Send-PointerTo 100 60
    try {
        if ($Sliding) { Wait-Until -TimeoutMs 10000 -What 'the glass on its way out' -Condition { -not (Test-DockAt $At) } | Out-Null }
        else { Wait-Until -TimeoutMs 10000 -What 'the dock hidden' -Condition { Test-Hidden $At } | Out-Null }
        return $true
    } catch { return $false }
}

function Write-Said([long]$From) {
    foreach ($line in @((Read-LogSince $From) -split "`n" | Where-Object { $_.Trim() }) | Select-Object -Last 30) { Write-Host "    log | $($line.Trim())" }
}

# How the throws went, by how long after the dock had gone the pointer came.
$script:throws = [ordered]@{}
function Add-Throw([string]$When, [bool]$Out, [bool]$Unsaid) {
    if (-not $script:throws.Contains($When)) { $script:throws[$When] = [pscustomobject]@{ All = 0; Lost = 0; Unsaid = 0 } }
    $one = $script:throws[$When]
    $one.All++
    if (-not $Out) { $one.Lost++ }
    if ($Unsaid) { $one.Unsaid++ }
}
function Get-When([int]$Wait) { if ($Wait -lt 0) { 'sliding out' } else { "$Wait ms after it had gone" } }
function Write-Throws {
    foreach ($when in $script:throws.Keys) {
        $one = $script:throws[$when]
        $line = "$($one.All) throws, $($one.Lost) without the dock, $($one.Unsaid) the page had missed and Windows told"
        Write-Host "  $when`: $line"
        $script:rows.Add("SAID | $when | $line")
    }
}

# What there is to say of a dock that stayed away: where the pointer is, whose
# window lies there, the dock's clip (2 px while it is hidden), and whether
# one more pixel of the pointer's way brings it, as a hand would.
Add-Type -Namespace KaleoCi -Name Clip -MemberDefinition @'
[StructLayout(LayoutKind.Sequential)] public struct Box { public int Left, Top, Right, Bottom; }
[DllImport("user32.dll")] public static extern int GetWindowRgnBox(System.IntPtr hwnd, out Box box);
'@
Add-Type -AssemblyName System.Windows.Forms
function Get-WhyAway($At, [int]$X, [int]$Edge) {
    try {
        $pointer = [System.Windows.Forms.Cursor]::Position
        $there = Get-WindowAtPoint $pointer.X $pointer.Y
        $class = [Text.StringBuilder]::new(128)
        [void][KaleoCi.Layers]::GetClassNameW($there, $class, 128)
        $whose = if ($there -eq (Get-Dock)) { "the dock's own window" } else { "a window of class '$class'" }
        $box = [KaleoCi.Clip+Box]::new()
        $kind = [KaleoCi.Clip]::GetWindowRgnBox((Get-Dock), [ref]$box)
        $clip = if ($kind -lt 2) { 'none' } else { "$($box.Right - $box.Left) x $($box.Bottom - $box.Top)" }
        Send-PointerTo ($X + 1) $Edge
        $ms = Wait-Out $At 2000
        $then = if ($ms -ge 0) { "brought it after $ms ms" } else { 'did not bring it' }
        return "pointer at $($pointer.X), $($pointer.Y), thrown to $X, $Edge; under it $whose; the dock's clip: $clip; one more pixel $then"
    } catch { return "why is not known: $_" }
}

# The first hide after each of $Starts starts.
function Test-FirstHide($At, [int]$Edge) {
    $case = 'thrown to the edge after the first hide of a start'
    $lost = [System.Collections.Generic.List[string]]::new()
    $unsaid = 0
    foreach ($round in 1..$Starts) {
        $wait = @(0, 100, 300, 600, 1500)[$round % 5]
        # On the dock as it starts, so its page has had the pointer once, and
        # then gone from it: how it was in each of the three.
        Send-PointerTo $At.X $At.Y
        $script:run = Start-Fresh 'renderer-limit'
        Start-Sleep -Seconds 4
        if (-not (Wait-Gone $At)) { Skip $case "the dock did not hide by itself (start $round)"; return }
        if ($wait) { Start-Sleep -Milliseconds $wait }
        $from = Get-LogLength
        $x = $At.X - 60 + 10 * ($round % 13)
        Send-PointerTo $x $Edge
        $ms = Wait-Out $At
        $said = [string](Read-LogSince $from)
        $told = $said.Contains($missed)
        Add-Throw (Get-When $wait) ($ms -ge 0) $told
        if ($told) { $unsaid++ }
        if ($ms -lt 0) {
            $lost.Add("start $round, $(Get-When $wait)")
            Write-Host "    not out after 3 s: $($lost[-1])"
            Write-Said $from
            Write-Host "    $(Get-WhyAway $At $x $Edge)"
        }
        Stop-Dock $bench $script:run.Process
        $script:run = $null
    }
    Write-Throws
    $said = "out $($Starts - $lost.Count) of $Starts times; the page had missed the pointer $unsaid time(s), and Windows told"
    if ($lost.Count) { Fail $case "$said; not out: $($lost -join '; ')" } else { Pass $case $said }
}

function Test-Thrown($At, [int]$Edge) {
    $case = 'thrown to the edge, then still'
    $all = Get-LogLength
    $took = [System.Collections.Generic.List[int]]::new()
    $lost = [System.Collections.Generic.List[string]]::new()
    foreach ($round in 1..12) {
        # -1: while it still slides out.
        foreach ($wait in -1, 0, 30, 100, 300, 600, 1500) {
            if (-not (Wait-Gone $At -Sliding:($wait -lt 0))) { Skip $case "the dock did not hide by itself (round $round)"; return }
            if ($wait -gt 0) { Start-Sleep -Milliseconds $wait }
            $from = Get-LogLength
            # A new place along the edge each time.
            Send-PointerTo ($At.X - 60 + 10 * $round) $Edge
            $ms = Wait-Out $At
            Add-Throw (Get-When $wait) ($ms -ge 0) ([string](Read-LogSince $from)).Contains($missed)
            if ($ms -lt 0) {
                $lost.Add("round $round, $(Get-When $wait)")
                Write-Host "    not out after 3 s: $($lost[-1])"
                Write-Said $from
                # A nudge, so the next round begins with it out.
                Send-PointerTo ($At.X + 80) $Edge
                [void](Wait-Out $At)
            } else { $took.Add($ms) }
        }
    }
    $unsaid = @((Read-LogSince $all) -split "`n" | Where-Object { $_.Contains($missed) }).Count
    Write-Throws
    $worst = ($took | Measure-Object -Maximum).Maximum
    $said = "out $($took.Count) of $($took.Count + $lost.Count) times, the slowest after $worst ms; the page had missed the pointer $unsaid time(s)"
    if ($lost.Count) { Fail $case "$said; not out: $($lost -join '; ')" } else { Pass $case $said }
}

function Test-Unheard($At, [int]$Edge) {
    $case = 'the page misses the pointer'
    $from = Get-LogLength
    $took = [System.Collections.Generic.List[int]]::new()
    foreach ($round in 1..5) {
        if (-not (Wait-Gone $At)) { Skip $case "the dock did not hide by itself (round $round)"; return }
        Start-Sleep -Milliseconds 500
        Send-PointerTo $At.X $Edge
        $ms = Wait-Out $At
        if ($ms -lt 0) { Fail $case "round $round`: the dock is not out after 3 s at the edge"; Write-Said $from; return }
        $took.Add($ms)
        $clock = [Diagnostics.Stopwatch]::StartNew()
        while ($clock.ElapsedMilliseconds -lt 2000) {
            if (-not (Test-DockAt $At)) { Fail $case "round $round`: it went away with the pointer still on it"; Write-Said $from; return }
            Start-Sleep -Milliseconds 20
        }
    }
    $unsaid = @((Read-LogSince $from) -split "`n" | Where-Object { $_.Contains($missed) }).Count
    if ($unsaid -eq 0) { Skip $case 'the page said it all the same: the fault was not there'; return }
    if (-not (Wait-Gone $At)) { Fail $case 'it did not hide again once the pointer had left'; Write-Said $from; return }
    Pass $case "out after $($took -join ', ') ms, there while the pointer rested on it, and gone after it"
}

# Always on top, and moved without taking the keyboard.
Add-Type -Namespace KaleoCi -Name Over -MemberDefinition @'
[DllImport("user32.dll")] static extern bool SetWindowPos(System.IntPtr hwnd, System.IntPtr after, int x, int y, int w, int h, uint flags);
public static bool Put(System.IntPtr hwnd, int x, int y, int w, int h) { return SetWindowPos(hwnd, new System.IntPtr(-1), x, y, w, h, 0x10); }
'@
function Test-Covered($At, [int]$Edge) {
    $case = 'a window over the strip goes, and the pointer lies there'
    $over = Start-Process notepad -PassThru
    try {
        Wait-Until -What 'the window' -Condition { $over.Refresh(); $over.MainWindowHandle -ne [IntPtr]::Zero } | Out-Null
        $hwnd = $over.MainWindowHandle
        if (-not (Wait-Gone $At)) { Skip $case 'the dock did not hide by itself'; return }
        # Past the edge, so its frame isn't what the pointer is on.
        if (-not [KaleoCi.Over]::Put($hwnd, $At.X - 240, $Edge - 260, 480, 300)) { Skip $case 'Windows did not put the window there'; return }
        Start-Sleep -Milliseconds 500
        $from = Get-LogLength
        Send-PointerTo $At.X $Edge
        Start-Sleep -Milliseconds 1200
        if ((Get-WindowAtPoint $At.X $Edge) -ne $hwnd) { Skip $case 'the window was not over the strip'; return }
        if ((Read-LogSince $from) -match 'dock: revealed') { Fail $case 'the dock came out under the window'; Write-Said $from; return }
        [void][KaleoCi.Over]::Put($hwnd, 100, 100, 480, 300)
        $ms = Wait-Out $At
        if ($ms -ge 0) { Pass $case "away while it lay there, out $ms ms after it had gone" }
        else { Fail $case 'the dock is not out 3 s after the window went'; Write-Said $from; Write-Host "    $(Get-WhyAway $At $At.X $Edge)" }
    } catch { Skip $case "no window to put there: $_" }
    finally {
        if (-not $over.HasExited) { Stop-Process -Id $over.Id -Force -ErrorAction SilentlyContinue }
        Send-PointerTo 100 60
        Start-Sleep -Seconds 2
    }
}

# The left button down on a window's title bar, and up again.
function Set-Button([bool]$Down) { [KaleoCi.Native]::mouse_event($(if ($Down) { 0x2 } else { 0x4 }), 0, 0, 0, [UIntPtr]::Zero) }
function Test-Dragged($At, [int]$Edge) {
    $case = 'a window dragged to the edge'
    if (-not (Wait-Gone $At)) { Skip $case 'the dock did not hide by itself'; return }
    $plain = Start-Process notepad -PassThru
    # The runner drags an outline and moves the window only as it is let go
    # (lane 4, run 51976023189). A PC as Windows sets it up moves the window
    # itself: so for this one drag, saved nowhere, and put back.
    $whole = 0
    [void][KaleoCi.Native]::SpiInt(0x26, 0, [ref]$whole, 0) # SPI_GETDRAGFULLWINDOWS
    [void][KaleoCi.Native]::SpiSet(0x25, 1, [IntPtr]::Zero, 0) # SPI_SETDRAGFULLWINDOWS
    try {
        Wait-Until -What 'the plain window' -Condition { $plain.Refresh(); $plain.MainWindowHandle -ne [IntPtr]::Zero } | Out-Null
        [void][KaleoCi.Native]::MoveWindow($plain.MainWindowHandle, $At.X - 240, 200, 480, 300, $true)
        Start-Sleep -Milliseconds 500
        $box = Get-FrameBounds $plain.MainWindowHandle
        Send-PointerTo ($box.Left + 160) ($box.Top + 12)
        Start-Sleep -Milliseconds 200
        Set-Button $true
        try {
            foreach ($y in 1..20) { Send-PointerTo $At.X ([int]($box.Top + ($Edge - $box.Top) * $y / 20)); Start-Sleep -Milliseconds 15 }
            Start-Sleep -Milliseconds 200
            $now = Get-FrameBounds $plain.MainWindowHandle
            if ($now.Top -le $box.Top + 100) { Skip $case 'the window did not come with the pointer'; return }
            if ((Wait-Out $At 1500) -ge 0) { Fail $case 'the dock came out over the drag' }
            else { Pass $case 'the dock stayed away for 1.5 s with the button held at the edge' }
        } finally { Set-Button $false }
    } catch { Skip $case "no window to drag: $_" }
    finally {
        [void][KaleoCi.Native]::SpiSet(0x25, [uint32]$whole, [IntPtr]::Zero, 0)
        if (-not $plain.HasExited) { Stop-Process -Id $plain.Id -Force -ErrorAction SilentlyContinue }
        Send-PointerTo 100 60
        Start-Sleep -Seconds 2
    }
}

# About 500 moves a second for 5 s in the middle of the screen.
function Write-Cost($At, $Process, [string]$What) {
    if (-not (Wait-Gone $At)) { Write-Host "  no cost $What`: the dock did not hide"; return }
    Start-Sleep -Seconds 3
    $Process.Refresh()
    $before = $Process.TotalProcessorTime
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $moves = 0
    while ($clock.ElapsedMilliseconds -lt 5000) {
        Send-PointerTo (300 + $moves % 400) 300
        $moves++
        if ($clock.ElapsedMilliseconds -lt 2 * $moves) { [Threading.Thread]::Sleep(1) }
    }
    $Process.Refresh()
    $cpu = ($Process.TotalProcessorTime - $before).TotalMilliseconds
    $line = '{0}: {1} moves in 5 s cost the dock {2:N0} ms, {3:N2} % of this PC' -f $What, $moves, $cpu, (100 * $cpu / $clock.ElapsedMilliseconds / [Environment]::ProcessorCount)
    Write-Host "  $line"
    $script:rows.Add("SAID | the cost of a moving pointer | $line")
}

function Set-DockHide([string]$Mode) {
    $file = Join-Path $script:DataDir 'settings.json'
    $settings = Get-Content $file -Raw | ConvertFrom-Json
    $settings.dock | Add-Member -NotePropertyName hide -NotePropertyValue $Mode -Force
    Set-Content -Path $file -Value ($settings | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM
}

$null = Install-Dock $Installer
$bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
$run = $null
try {
    # The dock's place, while it is there; then a dock that hides.
    Send-PointerTo 100 60
    $run = Start-Fresh 'renderer-limit'
    Start-Sleep -Seconds 4
    $glass = Get-DockGlassRect
    if ($null -eq $glass) { throw "the dock's glass was not found" }
    $at = [pscustomobject]@{ X = [int](($glass.Left + $glass.Right) / 2); Y = [int](($glass.Top + $glass.Bottom) / 2) }
    $edge = [KaleoCi.Native]::GetSystemMetrics(1) - 1
    Write-Host "The pointer at the edge ($Expect): the dock is looked for at $($at.X), $($at.Y), the edge is $edge"
    Stop-Dock $bench $run.Process
    $run = $null
    Set-DockHide 'always'

    if ($Starts) { Test-FirstHide $at $edge }
    elseif ($Expect -eq 'clean') {
        $run = Start-Fresh 'renderer-limit'
        Start-Sleep -Seconds 4
        Test-Thrown $at $edge
        Test-Dragged $at $edge
        Write-Cost $at $run.Process 'with Windows asked'
        Stop-Dock $bench $run.Process
        $run = Start-Fresh 'renderer-limit,edge-page-only'
        Start-Sleep -Seconds 4
        Write-Cost $at $run.Process 'with only the page'
        Stop-Dock $bench $run.Process
    }
    if (-not $Starts) {
        $run = Start-Fresh ('renderer-limit,edge-unheard' + $(if ($Expect -eq 'caught') { ',edge-page-only' }))
        Start-Sleep -Seconds 4
        Test-Unheard $at $edge
        Test-Covered $at $edge
        if ($run.Process.HasExited) { Fail 'the dock' 'it ended during the check' }
    }
} finally {
    if ($run -and -not $run.Process.HasExited) { Stop-Dock $bench $run.Process }
    try { Set-DockHide 'never' } catch { Write-Host "  the dock's hide setting was not put back: $_" }
}

$count = "$($script:unjudged.Count) NOT JUDGED$(if ($script:unjudged.Count) { ": $($script:unjudged -join '; ')" })"
$verdict = if ($Expect -eq 'caught') { "with the fault put back $($script:red.Count) went red as they should, $($script:green.Count) stayed green; $count" }
else { "$($script:green.Count) passed, $($script:red.Count) failed; $count" }
if ($env:GITHUB_STEP_SUMMARY) {
    "### The pointer at the edge ($Expect)`n`n| | Case | |`n|---|---|---|`n$(($script:rows | ForEach-Object { "| $_ |" }) -join "`n")`n`n$verdict`n" | Out-File -Append $env:GITHUB_STEP_SUMMARY
}
Write-Host $verdict
$wrong = if ($Expect -eq 'caught') { $script:green.Count + [int]($script:red.Count -eq 0) } else { $script:red.Count }
if ($wrong -gt 0 -or $script:unjudged.Count -gt 0) { throw $verdict }
