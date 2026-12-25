# Taskbar safety tests on a real Windows desktop (GitHub's Windows runner).
# Every way Kaleo Dock can end must give the taskbar back. Exits non-zero on
# the first failure.
#
# -Alongside TranslucentTB runs every test with TranslucentTB running too
# (scripts/ci/alongside.ps1), plus the tests of the two together.
# -Smoke runs only the fast tier's few (every PR): install, start, the
# taskbar hides, then quit, End task and uninstall each give it back.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$BenchDir,
    [ValidateSet('', 'TranslucentTB')] [string]$Alongside = '',
    [switch]$Smoke,
    # Runs only the tests whose name matches this wildcard, each -Repeat
    # times (chasing a race; the full suite runs everything once).
    [string]$Only = '',
    [ValidateRange(1, 100)] [int]$Repeat = 1,
    # Stalls this script asks for on purpose (a start that hangs, KD-065):
    # one "from to why" line each, for ui-stalls.ps1 -Asked.
    [string]$AskedStalls = (Join-Path $env:RUNNER_TEMP 'safety-asked-stalls.txt')
)
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
. "$PSScriptRoot\alongside.ps1"

$results = [System.Collections.Generic.List[object]]::new()
# The judge of "the taskbar is back" that doesn't ask Kaleo: a program of
# its own that asks Windows what is on screen (TaskbarSeen.cs). Every case
# ends with it, right after the case's own ending and before the harness
# puts anything back itself (KD-032: a check after our own --restore
# judged the harness, not the app).
$script:TaskbarSeenExe = Join-Path $env:RUNNER_TEMP 'taskbar-seen.exe'
& (Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe') /nologo /target:exe "/out:$script:TaskbarSeenExe" (Join-Path $PSScriptRoot 'TaskbarSeen.cs') | Out-Host
if (-not (Test-Path $script:TaskbarSeenExe)) { throw 'could not build taskbar-seen.exe' }
# Waits up to $TimeoutMs for the taskbar to be seen on screen. Returns
# what taskbar-seen.exe last said, and whether it was seen.
function Wait-TaskbarSeen([int]$TimeoutMs = 20000) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    do {
        $said = & $script:TaskbarSeenExe
        if ($LASTEXITCODE -eq 0) { return [pscustomobject]@{ Seen = $true; Said = "$said"; Ms = $clock.ElapsedMilliseconds } }
        Start-Sleep -Milliseconds 250
    } while ($clock.ElapsedMilliseconds -lt $TimeoutMs)
    return [pscustomobject]@{ Seen = $false; Said = "$said"; Ms = $clock.ElapsedMilliseconds }
}
$smokeTests = @(
    'Clean quit restores the taskbar and the work area',
    'Killing the app (End task) restores the taskbar via the watchdog',
    'Uninstall while running restores the taskbar and keeps settings'
)
function Record([string]$Name, [scriptblock]$Body) {
    if ($Smoke -and $Name -notin $smokeTests) { return }
    if ($Only -and $Name -notlike $Only) { return }
    foreach ($n in 1..$Repeat) {
        Record-Once $(if ($Repeat -gt 1) { "$Name (run $n)" } else { $Name }) $Body
    }
}
function Record-Once([string]$Name, [scriptblock]$Body) {
    Write-Host "::group::$Name"
    try {
        & $Body
        $results.Add([pscustomobject]@{ Test = $Name; Result = 'pass'; Detail = '' })
        # Its own ending (an Explorer restart can end it) is its business,
        # not a failure of ours: noted, and it is started again below.
        if ($Alongside -eq 'TranslucentTB' -and -not $script:TtbStopped -and (Get-TranslucentTB).Count -eq 0) { Write-Host "::warning::TranslucentTB ended during '$Name'" }
        Write-Host "PASS $Name"
    } catch {
        $results.Add([pscustomobject]@{ Test = $Name; Result = 'FAIL'; Detail = "$_" })
        Write-Host "::error::FAIL $Name : $_"
        # The uninstall test deletes the logs, so show them while they exist.
        if (Test-Path $script:LogFile) { Get-Content $script:LogFile -Tail 40 | ForEach-Object { Write-Host "  log: $_" } }
    } finally {
        # Whatever the case asserted, it fails if the taskbar is not on
        # screen once it has ended, as a program that doesn't ask Kaleo sees
        # it. Judged before the harness puts anything back: a dock the case
        # left running is quit (an ending of its own), then the screen is
        # looked at.
        $left = @(Get-Process kaleo-dock, kaleo-dock-bench -ErrorAction SilentlyContinue)
        foreach ($exe in @($left | ForEach-Object { $_.Path } | Where-Object { $_ } | Sort-Object -Unique)) {
            Start-Process -FilePath $exe -ArgumentList '--quit' -Wait -NoNewWindow
        }
        if ($left.Count) {
            try { Wait-Until -TimeoutMs 15000 -What 'the dock quit' -Condition { @(Get-Process kaleo-dock, kaleo-dock-bench -ErrorAction SilentlyContinue).Count -eq 0 } | Out-Null }
            catch { Write-Host "::warning::a dock left by '$Name' didn't quit in 15 s" }
        }
        $look = Wait-TaskbarSeen
        Write-Host "taskbar-seen after the case: $($look.Said) ($($look.Ms) ms)"
        if (-not $look.Seen) {
            $results[$results.Count - 1] = [pscustomobject]@{ Test = $Name; Result = 'FAIL'; Detail = "the taskbar was not on screen after the case: $($look.Said)" }
            Write-Host "::error::FAIL $Name : the taskbar was not on screen after the case: $($look.Said)"
        }
        # Then, whatever happened, leave the runner with a taskbar for the
        # next test.
        Get-Process kaleo-dock, kaleo-dock-bench -ErrorAction SilentlyContinue | Stop-Process -Force
        Start-Sleep -Milliseconds 500
        if (Test-Path $script:Watchdog) {
            Start-Process -FilePath $script:Watchdog -ArgumentList '--restore' -Wait -NoNewWindow
        }
        $script:TtbStopped = $false
        # The next test runs alongside it again, whatever this one did, with
        # no dialog of its own open (a flashing one keeps an auto-hidden
        # taskbar on screen).
        if ($Alongside -eq 'TranslucentTB') {
            $closed = Close-TranslucentTBDialogs
            if ($closed) { Write-Host "::warning::TranslucentTB showed: $closed" }
        }
        if ($Alongside -eq 'TranslucentTB' -and (Get-TranslucentTB).Count -eq 0) {
            try { Start-TranslucentTB $ttb } catch { Write-Host "::warning::TranslucentTB did not start again: $_" }
        }
        Write-Host '::endgroup::'
    }
}

function Assert([bool]$Condition, [string]$Message) { if (-not $Condition) { throw $Message } }

# The dock paints its first frame a few ms before the taskbar is hidden (the
# hide waits for the watchdog), so "hidden" is waited for, not sampled.
function Assert-Hidden {
    try {
        Wait-Until -TimeoutMs 5000 -What 'taskbar hidden' -Condition {
            $s = Get-TaskbarStatus $script:Watchdog
            $s.primaryTaskbarVisible -eq $false -and $s.autohide -eq $true -and $s.journal -eq 'present'
        } | Out-Null
    } catch {
        throw "taskbar should be hidden, with auto-hide on and a journal: $(Get-TaskbarStatus $script:Watchdog | ConvertTo-Json -Compress)"
    }
}

# Restored and verified: the watchdog removes the journal once Windows has
# kept the auto-hide setting for a few seconds.
function Assert-Restored([bool]$ExpectAutoHide = $false) {
    try {
        Wait-Until -TimeoutMs 20000 -What 'taskbar restored' -Condition {
            $s = Get-TaskbarStatus $script:Watchdog
            $s.primaryTaskbarVisible -eq $true -and $s.autohide -eq $ExpectAutoHide -and $s.journal -eq 'missing'
        } | Out-Null
    } catch {
        throw "taskbar should be visible, auto-hide $ExpectAutoHide, journal gone: $(Get-TaskbarStatus $script:Watchdog | ConvertTo-Json -Compress)"
    }
    Assert (-not (Test-RunOnceArmed)) 'sign-in safety net should be removed after a restore'
    $look = Wait-TaskbarSeen 5000
    Assert $look.Seen "Kaleo says the taskbar is back, but it is not on screen: $($look.Said)"
}

Add-Type -Namespace KaleoCi -Name Keys -MemberDefinition @'
[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, System.UIntPtr extra);
[DllImport("user32.dll")] public static extern short GetAsyncKeyState(int key);
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(System.IntPtr hwnd);
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(System.IntPtr hwnd, out uint pid);
[DllImport("user32.dll")] public static extern void mouse_event(uint flags, int dx, int dy, uint data, System.UIntPtr extra);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern System.IntPtr SendMessageW(System.IntPtr hwnd, uint msg, System.IntPtr w, System.Text.StringBuilder l);
'@

# Win+key as a person presses it: the Windows key (an extended key) down,
# the key down and up, the Windows key up.
function Send-WinKey([byte]$Key) {
    [KaleoCi.Keys]::keybd_event(0x5B, 0, 1, [UIntPtr]::Zero)
    [KaleoCi.Keys]::keybd_event($Key, 0, 0, [UIntPtr]::Zero)
    [KaleoCi.Keys]::keybd_event($Key, 0, 2, [UIntPtr]::Zero)
    [KaleoCi.Keys]::keybd_event(0x5B, 0, 3, [UIntPtr]::Zero)
}

# The running dock has the taskbar's shortcuts: Win+B (focus to its tray,
# harmless) reaches it. $Since: the log length before the dock started.
function Assert-KeysTaken([long]$Since) {
    Wait-Until -TimeoutMs 5000 -What 'the dock taking the taskbar shortcuts' -Condition {
        (Read-LogSince $Since) -match 'shortcuts: Win\+1 to Win\+0, Win\+T and Win\+B act on the dock'
    } | Out-Null
    $at = Get-LogLength
    Send-WinKey 0x42
    Wait-Until -TimeoutMs 3000 -What 'Win+B reaching the dock' -Condition { (Read-LogSince $at) -match 'shortcuts: Win\+B' } | Out-Null
}

# Once the dock has ended, the shortcuts are Windows' again: Win+B (which
# only moves the keyboard to the taskbar's tray, so it opens nothing) and
# Alt+Tab reach nothing of ours, and the taskbar stays on screen. $Clean: the
# dock quit on its own, so it said it gave the keys back.
function Assert-KeysGivenBack([long]$Since, [bool]$Clean) {
    if ($Clean) {
        Assert ((Read-LogSince $Since) -match 'shortcuts: given back to Windows') 'a clean quit should remove the keyboard hook'
    }
    $at = Get-LogLength
    Send-WinKey 0x42
    Start-Sleep -Milliseconds 1500
    $heard = @((Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'shortcuts: ' })
    Assert ($heard.Count -eq 0) "Win+B still reached the dock after it ended: $($heard -join ' / ')"
    Assert (Test-TaskbarVisible) 'the taskbar should be on screen after Win+B'
    [KaleoCi.Keys]::keybd_event(0x1B, 0, 0, [UIntPtr]::Zero)
    [KaleoCi.Keys]::keybd_event(0x1B, 0, 2, [UIntPtr]::Zero)
    # Alt+Tab is Windows' own too: nothing of ours hears it.
    $at = Get-LogLength
    [KaleoCi.Keys]::keybd_event(0x12, 0, 0, [UIntPtr]::Zero)
    [KaleoCi.Keys]::keybd_event(0x09, 0, 0, [UIntPtr]::Zero)
    [KaleoCi.Keys]::keybd_event(0x09, 0, 2, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 300
    [KaleoCi.Keys]::keybd_event(0x12, 0, 2, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 1000
    $heard = @((Read-LogSince $at) -split "`n" | Where-Object { $_ -match 'shortcuts: ' })
    Assert ($heard.Count -eq 0) "Alt+Tab still reached the dock after it ended: $($heard -join ' / ')"
    Assert (Test-TaskbarVisible) 'the taskbar should be on screen after Alt+Tab'
}

# Install, the way a user would (per-user, no admin prompt).
Write-Host "Installing $Installer"
$null = Install-Dock $Installer
$dock = Find-InstalledDock
$installDir = Split-Path $dock
$script:Watchdog = Join-Path $installDir 'kaleo-watchdog.exe'
Assert (Test-Path $script:Watchdog) 'watchdog is installed next to the app'

$initial = Get-TaskbarStatus $script:Watchdog
Write-Host "Initial: $($initial | ConvertTo-Json -Compress)"
if (-not $initial.shellRunning) {
    Write-Host '::error::No Explorer shell on this runner; the taskbar tests cannot run.'
    exit 1
}
Set-TaskbarAutoHide $false
if ($Alongside -eq 'TranslucentTB') {
    $ttb = Install-TranslucentTB
    Start-TranslucentTB $ttb
    Write-ScreenShot 'translucenttb-started'
    Write-Host "TranslucentTB running, taskbar: $(Get-TaskbarStatus $script:Watchdog | ConvertTo-Json -Compress)"
}
$fullWorkArea = Get-WorkArea

# Dock heights (DIPs) from design/tokens.json. The gap is 8 while windows
# are kept clear (reserved with the dock), 20 while the dock floats.
$dockHeights = @{ s = 48; m = 62; l = 76 }
$gapReserved = 8
$gapFloating = 20
$dockInset = 32
function PxAt([double]$Dip, [double]$Scale) { [int][math]::Ceiling($Dip * $Scale) }

function Write-DockSettings([string]$Size, [bool]$Reserve) {
    $json = @{ version = 2; taskbar = @{ mode = 'full' }; dock = @{ size = $Size; reserveSpace = $Reserve } }
    New-Item -ItemType Directory -Force -Path $script:DataDir | Out-Null
    $text = $json | ConvertTo-Json -Depth 4
    # Something may hold the file for a moment (the dock re-reading it after
    # the last change, or Windows scanning it), as with any editor's save.
    for ($attempt = 1; ; $attempt++) {
        try {
            Set-Content -Path (Join-Path $script:DataDir 'settings.json') -Value $text -Encoding utf8NoBOM -ErrorAction Stop
            return
        } catch {
            if ($attempt -ge 20) { throw }
            Start-Sleep -Milliseconds 100
        }
    }
}

Record 'Clean quit restores the taskbar and the work area' {
    $since = Get-LogLength
    $run = Start-Dock $dock
    Assert-Hidden
    $wa = Get-WorkArea
    $scale = Get-DisplayScale
    $want = (PxAt $dockHeights.m $scale) + (PxAt $gapReserved $scale)
    Assert ($wa.ScreenHeight - $wa.Bottom -eq $want) "maximised windows should stop $want px up, at the dock (work area bottom $($wa.Bottom))"
    $dockTop = (Get-DockWindowRect).Top
    Assert ($dockTop -eq $wa.Bottom) "the dock's top ($dockTop) should be where maximised windows end ($($wa.Bottom))"
    # The shadow is drawn just after the dock appears.
    Wait-Until -TimeoutMs 2000 -What 'the shadow window showing' -Condition {
        [KaleoCi.Native]::IsWindowVisible((Get-ShadowWindow))
    } | Out-Null
    $exStyle = [KaleoCi.Native]::GetWindowLongW((Get-ShadowWindow), -20) # GWL_EXSTYLE
    Assert (($exStyle -band 0x20) -ne 0 -and ($exStyle -band 0x80000) -ne 0) 'the shadow window should be layered and click-through'
    Write-Host "Work area bottom with dock: $($wa.Bottom) of $($wa.ScreenHeight)"
    Assert-KeysTaken $since
    Stop-Dock $dock $run.Process
    Assert-Restored
    Wait-Until -What 'work area back' -Condition { (Get-WorkArea).Bottom -eq $fullWorkArea.Bottom } | Out-Null
    Assert-KeysGivenBack $since $true
}


Record 'The dock shadow never takes a click' {
    $run = Start-Dock $dock
    $notepad = $null
    try {
        Assert-Hidden
        Wait-Until -TimeoutMs 2000 -What 'the shadow window showing' -Condition {
            [KaleoCi.Native]::IsWindowVisible((Get-ShadowWindow))
        } | Out-Null
        $shadow = Get-ShadowWindow
        $exStyle = [KaleoCi.Native]::GetWindowLongW($shadow, -20) # GWL_EXSTYLE
        foreach ($style in @(@{ Bit = 0x20; Name = 'TRANSPARENT' }, @{ Bit = 0x80000; Name = 'LAYERED' }, @{ Bit = 0x8000000; Name = 'NOACTIVATE' })) {
            Assert (($exStyle -band $style.Bit) -ne 0) "the shadow window should have WS_EX_$($style.Name) (styles 0x$('{0:X}' -f $exStyle))"
        }
        $s = Get-WindowRect $shadow
        $d = Get-DockWindowRect
        Write-Host "Shadow $($s.Left),$($s.Top)-$($s.Right),$($s.Bottom); dock window $($d.Left),$($d.Top)-$($d.Right),$($d.Bottom)"
        # A window under the whole shadow, the way an app's bottom strip
        # sits above the dock.
        $notepad = Start-Process notepad -PassThru
        Wait-Until -TimeoutMs 10000 -What 'Notepad' -Condition {
            $notepad.Refresh(); $notepad.MainWindowHandle -ne [IntPtr]::Zero
        } | Out-Null
        [void][KaleoCi.Native]::MoveWindow($notepad.MainWindowHandle, $s.Left - 40, $s.Top - 300, $s.Right - $s.Left + 80, $s.Bottom - $s.Top + 300, $true)
        Start-Sleep -Milliseconds 500
        # Every 8 px of the shadow outside the dock window: a click there
        # reaches Notepad, never the shadow.
        $checked = 0
        for ($y = $s.Top + 1; $y -lt $s.Bottom; $y += 8) {
            for ($x = $s.Left + 1; $x -lt $s.Right; $x += 8) {
                if ($x -ge $d.Left -and $x -lt $d.Right -and $y -ge $d.Top -and $y -lt $d.Bottom) { continue }
                $hit = Get-WindowAtPoint $x $y
                Assert ($hit -ne $shadow) "a click at $x,$y hit the shadow window"
                $checked++
            }
        }
        Write-Host "Shadow area: $checked points, none hit the shadow"
        Assert ($checked -gt 100) "too few shadow points checked ($checked)"
        # A real click in the strip just above the dock brings Notepad forward.
        Send-Click 2 2
        Start-Sleep -Milliseconds 300
        $x = [int](($d.Left + $d.Right) / 2)
        $y = [int](($s.Top + $d.Top) / 2)
        Send-Click $x $y
        Wait-Until -TimeoutMs 3000 -What 'Notepad in front after a click through the shadow' -Condition {
            [KaleoCi.Native]::GetForegroundWindow() -eq $notepad.MainWindowHandle
        } | Out-Null
        Write-Host "A click at $x,$y, $($d.Top - $y) px above the dock, reached Notepad"
    } finally {
        if ($notepad) { Stop-Process -Id $notepad.Id -Force -ErrorAction SilentlyContinue }
        Stop-Dock $dock $run.Process
    }
    Assert-Restored
}


Add-Type -Namespace KaleoCi -Name Freeze -MemberDefinition @'
[DllImport("kernel32.dll")] public static extern System.IntPtr OpenProcess(uint access, bool inherit, uint pid);
[DllImport("kernel32.dll")] public static extern bool CloseHandle(System.IntPtr handle);
[DllImport("ntdll.dll")] public static extern int NtSuspendProcess(System.IntPtr process);
[DllImport("ntdll.dll")] public static extern int NtResumeProcess(System.IntPtr process);
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(System.IntPtr hwnd, out uint pid);
'@
# Explorer that doesn't act on the show for 10 s (frozen, as when it hangs):
# the dock is ended with the taskbar hidden, and Explorer only gets the
# show when it answers again. Until the taskbar is seen on screen nothing
# may count the restore as done: the journal and the sign-in safety net
# stay the whole time. Then it must come back and the restore finish.
Record 'Explorer frozen for 10 s when the dock ends: the journal and safety net stay until the taskbar is seen' {
    # What this case is for needs the taskbar off screen while Explorer is
    # frozen. On f591cbd7's run it showed all the same (Windows drew it from
    # what it had, the watchdog saw it at 0 ms and was right not to wait), so
    # nothing here was tried. Such a try is made again, once.
    $journal = Join-Path $script:DataDir 'taskbar-journal.json'
    for ($try = 1; ; $try++) {
        $since = Get-LogLength
        $watchdogSince = @(Get-ChildItem (Join-Path $script:DataDir 'logs') -Filter 'watchdog*' -ErrorAction SilentlyContinue | Get-Content).Count
        $run = Start-Dock $dock
        Assert-Hidden
        $tray = [KaleoCi.Native]::FindWindowW('Shell_TrayWnd', [NullString]::Value)
        $explorerPid = 0
        [void][KaleoCi.Freeze]::GetWindowThreadProcessId($tray, [ref]$explorerPid)
        $explorer = [KaleoCi.Freeze]::OpenProcess(0x0800, $false, $explorerPid) # PROCESS_SUSPEND_RESUME
        Assert ($explorer -ne [IntPtr]::Zero) 'could open Explorer to freeze it'
        $gone = @()
        try {
            [void][KaleoCi.Freeze]::NtSuspendProcess($explorer)
            $clock = [Diagnostics.Stopwatch]::StartNew()
            Stop-Process -Id $run.Process.Id -Force
            while ($clock.ElapsedMilliseconds -lt 9500) {
                if (-not (Test-Path $journal)) { $gone += "journal at $($clock.ElapsedMilliseconds) ms" }
                if (-not (Test-RunOnceArmed)) { $gone += "safety net at $($clock.ElapsedMilliseconds) ms" }
                if ($gone.Count) { break }
                Start-Sleep -Milliseconds 250
            }
            $said = & $script:TaskbarSeenExe
            Write-Host "while Explorer was frozen (try $try): $said"
        } finally {
            [void][KaleoCi.Freeze]::NtResumeProcess($explorer)
            [void][KaleoCi.Freeze]::CloseHandle($explorer)
        }
        Assert ($gone.Count -eq 0) "the restore was counted as done while the taskbar was not on screen: $($gone -join ', ') gone"
        Assert-Restored
        $watchdogLog = (@(Get-ChildItem (Join-Path $script:DataDir 'logs') -Filter 'watchdog*' -ErrorAction SilentlyContinue | Get-Content) | Select-Object -Skip $watchdogSince) -join "`n"
        Write-Host "watchdog: $(($watchdogLog -split "`n" | Select-Object -Last 12) -join ' | ')"
        Assert-KeysGivenBack $since $false
        if ("$said" -notmatch '^seen') { break }
        Assert ($try -lt 2) "the taskbar was on screen while Explorer was frozen, twice: the frozen case could not be made on this runner"
        Write-Host 'the taskbar was on screen while Explorer was frozen: the case did not happen; once more'
    }
    # The watchdog must have known it hadn't seen it (fails before bd9cca3,
    # which counted the restore done at once).
    Assert ($watchdogLog -match 'the taskbar is not on screen yet') "the watchdog never said the taskbar wasn't on screen yet"
}

Record 'Killing the app (End task) restores the taskbar via the watchdog' {
    $since = Get-LogLength
    $run = Start-Dock $dock
    Assert-Hidden
    Assert-KeysTaken $since
    Stop-Process -Id $run.Process.Id -Force
    Assert-Restored
    Assert-KeysGivenBack $since $false
}

# Killed while a Windows key is down, right after the dock took Win+B: once
# the dock is gone Windows must not still count a Windows key as down (every
# key would be a Windows shortcut). The watchdog lets it go, with the mask
# key first so Start stays shut, and typing in Notepad gives plain letters.
Record 'Killed with a Windows key down: the key is let go and typing gives plain letters' {
    Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
    $since = Get-LogLength
    $run = Start-Dock $dock
    $notepad = $null
    try {
        Assert-Hidden
        Assert-KeysTaken $since
        $notepad = Start-Process notepad -PassThru
        Wait-Until -TimeoutMs 10000 -What 'Notepad' -Condition {
            $notepad.Refresh(); $notepad.MainWindowHandle -ne [IntPtr]::Zero
        } | Out-Null
        $hwnd = $notepad.MainWindowHandle
        $front = {
            [KaleoCi.Keys]::mouse_event(0x0001, 0, 0, 0, [UIntPtr]::Zero)
            [void][KaleoCi.Keys]::SetForegroundWindow($hwnd)
            [KaleoCi.Native]::GetForegroundWindow() -eq $hwnd
        }
        Wait-Until -TimeoutMs 3000 -What 'Notepad in front' -Condition $front | Out-Null
        # Win down, B down and up (the dock takes it), and Win stays down.
        [KaleoCi.Keys]::keybd_event(0x5B, 0, 1, [UIntPtr]::Zero)
        [KaleoCi.Keys]::keybd_event(0x42, 0, 0, [UIntPtr]::Zero)
        [KaleoCi.Keys]::keybd_event(0x42, 0, 2, [UIntPtr]::Zero)
        Wait-Until -TimeoutMs 3000 -What 'Win+B reaching the dock' -Condition { (Read-LogSince $since) -match 'shortcuts: Win\+B' } | Out-Null
        Assert ([KaleoCi.Keys]::GetAsyncKeyState(0x5B) -lt 0) 'the Windows key should still be down before the kill'
        Stop-Process -Id $run.Process.Id -Force
        Assert-Restored
        Wait-Until -TimeoutMs 5000 -What 'the Windows key let go after the kill' -Condition {
            [KaleoCi.Keys]::GetAsyncKeyState(0x5B) -ge 0
        } | Out-Null
        $shell = 'StartMenuExperienceHost', 'SearchHost'
        Start-Sleep -Milliseconds 800
        [uint32]$frontPid = 0
        [void][KaleoCi.Keys]::GetWindowThreadProcessId([KaleoCi.Native]::GetForegroundWindow(), [ref]$frontPid)
        $frontName = (Get-Process -Id $frontPid -ErrorAction SilentlyContinue).ProcessName
        Assert ($shell -notcontains $frontName) "Start opened when the Windows key was let go (in front: $frontName)"
        Wait-Until -TimeoutMs 3000 -What 'Notepad in front again' -Condition $front | Out-Null
        # Notepad's text box, given the keyboard focus: in front, Notepad
        # may still have its tabs or menu focused, and the letters then
        # never reach the text (the first run read '' with Start shut).
        # Notepad's text box: a Document or Edit inside its window, or a
        # Win32 edit control by its class (classic Notepad on the runners
        # shows its "Edit" as a Pane), or else the focused element in
        # Notepad's process if it holds text.
        $findBox = {
            $root = [Windows.Automation.AutomationElement]::FromHandle($hwnd)
            foreach ($kind in [Windows.Automation.ControlType]::Document, [Windows.Automation.ControlType]::Edit) {
                $cond = New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::ControlTypeProperty, $kind)
                $found = $root.FindFirst([Windows.Automation.TreeScope]::Descendants, $cond)
                if ($null -ne $found) { return $found }
            }
            foreach ($class in 'Edit', 'RichEditD2DPT') {
                $cond = New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::ClassNameProperty, $class)
                $found = $root.FindFirst([Windows.Automation.TreeScope]::Descendants, $cond)
                if ($null -ne $found) { return $found }
            }
            $now = [Windows.Automation.AutomationElement]::FocusedElement
            if ($null -ne $now -and $now.Current.ProcessId -eq $notepad.Id) {
                $pattern = $null
                if ($now.TryGetCurrentPattern([Windows.Automation.TextPattern]::Pattern, [ref]$pattern) -or
                    $now.TryGetCurrentPattern([Windows.Automation.ValuePattern]::Pattern, [ref]$pattern)) { return $now }
            }
            return $null
        }
        $script:box = $null
        try {
            Wait-Until -TimeoutMs 5000 -What "Notepad's text box" -Condition { $script:box = & $findBox; $null -ne $script:box } | Out-Null
        } catch {
            # What Notepad's window holds, to see what the box is called here.
            $root = [Windows.Automation.AutomationElement]::FromHandle($hwnd)
            $all = $root.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)
            $seen = @($all | Select-Object -First 40 | ForEach-Object { "$($_.Current.ControlType.ProgrammaticName -replace 'ControlType\.', '')/$($_.Current.ClassName)" })
            throw "Notepad's text box was not found (its window holds $($all.Count): $($seen -join ', '))"
        }
        $box = $script:box
        $focused = {
            $now = [Windows.Automation.AutomationElement]::FocusedElement
            $null -ne $now -and [Windows.Automation.Automation]::Compare($now, $box)
        }
        try {
            Wait-Until -TimeoutMs 3000 -What "Notepad's text box focused" -Condition { try { $box.SetFocus() } catch { }; & $focused } | Out-Null
        } catch {
            $now = [Windows.Automation.AutomationElement]::FocusedElement
            throw "Notepad's text box would not take the focus (focused: $(if ($now) { "$($now.Current.ControlType.ProgrammaticName) in process $($now.Current.ProcessId)" } else { 'nothing' }))"
        }
        foreach ($key in [byte[]](0x4B, 0x41, 0x4C, 0x45, 0x4F)) { # K A L E O
            [KaleoCi.Keys]::keybd_event($key, 0, 0, [UIntPtr]::Zero)
            [KaleoCi.Keys]::keybd_event($key, 0, 2, [UIntPtr]::Zero)
            Start-Sleep -Milliseconds 30
        }
        $read = {
            foreach ($box in @(& $findBox)) {
                if (-not $box) { continue }
                $pattern = $null
                if ($box.TryGetCurrentPattern([Windows.Automation.TextPattern]::Pattern, [ref]$pattern)) { return $pattern.DocumentRange.GetText(-1).Trim() }
                if ($box.TryGetCurrentPattern([Windows.Automation.ValuePattern]::Pattern, [ref]$pattern)) { return $pattern.Current.Value.Trim() }
                # A Win32 edit control without either: its text, from
                # the control itself (WM_GETTEXT).
                $handle = [IntPtr]$box.Current.NativeWindowHandle
                if ($handle -ne [IntPtr]::Zero) {
                    $text = New-Object System.Text.StringBuilder 256
                    [void][KaleoCi.Keys]::SendMessageW($handle, 0x000D, [IntPtr]$text.Capacity, $text)
                    return $text.ToString().Trim()
                }
            }
            return $null
        }
        $script:typed = $null
        try {
            Wait-Until -TimeoutMs 3000 -What 'Notepad holding the typed letters' -Condition { $script:typed = & $read; $script:typed -ceq 'kaleo' } | Out-Null
        } catch {
            # Which: the letters went elsewhere, or acted as Windows
            # shortcuts (Win+E opens Explorer, Win+K, Win+A a panel).
            [uint32]$afterPid = 0
            [void][KaleoCi.Keys]::GetWindowThreadProcessId([KaleoCi.Native]::GetForegroundWindow(), [ref]$afterPid)
            $afterName = (Get-Process -Id $afterPid -ErrorAction SilentlyContinue).ProcessName
            $win = "LWIN $([KaleoCi.Keys]::GetAsyncKeyState(0x5B) -lt 0), RWIN $([KaleoCi.Keys]::GetAsyncKeyState(0x5C) -lt 0)"
            throw "typing after the kill gave '$script:typed', not plain letters 'kaleo' (in front after typing: $afterName; Windows keys down: $win)"
        }
        Assert ((Get-Content (Join-Path (Split-Path $script:LogFile) 'watchdog.log') -Raw -ErrorAction SilentlyContinue) -match 'a Windows key was still down after the app ended; let go') 'the watchdog should log that it let a Windows key go'
    } finally {
        [KaleoCi.Keys]::keybd_event(0x5B, 0, 3, [UIntPtr]::Zero)
        if ($notepad) { Stop-Process -Id $notepad.Id -Force -ErrorAction SilentlyContinue }
    }
}

Record 'Killing the app tree (End process tree) restores the taskbar' {
    $run = Start-Dock $dock
    & taskkill /F /T /PID $run.Process.Id | Out-Null
    Assert-Restored
}

Record 'A killed watchdog is replaced' {
    $run = Start-Dock $dock
    Assert-Hidden
    $first = [int](Get-Watchers)[0].ProcessId
    Stop-Process -Id $first -Force
    Wait-Until -What 'new watchdog' -Condition { @(Get-Watchers | Where-Object ProcessId -ne $first).Count -ge 1 } | Out-Null
    Assert-Hidden
    Stop-Process -Id $run.Process.Id -Force
    Assert-Restored
}

Record 'Both processes killed: the sign-in safety net restores' {
    $run = Start-Dock $dock
    Assert-Hidden
    Assert (Test-RunOnceArmed) 'sign-in safety net should be armed while hidden'
    Get-WatchdogProcesses | Stop-Process -Force
    Stop-Process -Id $run.Process.Id -Force
    Start-Sleep -Seconds 1
    # This is what Windows runs at the next sign-in.
    Start-Process -FilePath $script:Watchdog -ArgumentList '--restore' -Wait -NoNewWindow
    Assert-Restored
}

# The trial (docs/app-kickoff.md item 14): once it is over with no key the
# dock doesn't start, the taskbar never hides, and only the license window
# shows. The trial's start is written as if it began days ago.
function Write-TrialStart([long]$AgoMs) {
    $started = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() - $AgoMs
    # Run alone (-Only), this can come before anything has made the folder.
    New-Item -ItemType Directory -Force -Path $script:DataDir | Out-Null
    Set-Content -Path (Join-Path $script:DataDir 'license.json') -Value "{`"trialStartedMs`": $started}"
}
function Get-LicenseWindow { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock license') }

# KD-034: the dock and its watchdog both killed (the taskbar left hidden),
# and by the next start the trial is over. That start shows no dock, so it
# must put the taskbar back itself before anything else.
Record 'Both killed, then the trial is over: the next start restores the taskbar' {
    try {
        $run = Start-Dock $dock
        Assert-Hidden
        Get-WatchdogProcesses | Stop-Process -Force
        Stop-Process -Id $run.Process.Id -Force
        Start-Sleep -Seconds 1
        $s = Get-TaskbarStatus $script:Watchdog
        Assert ($s.journal -eq 'present') "the taskbar should be left hidden for this case: $($s | ConvertTo-Json -Compress)"
        Write-TrialStart (8 * 86400000)
        $offset = Get-LogLength
        $proc = Start-Process -FilePath $dock -PassThru
        Wait-Until -TimeoutMs 30000 -What 'the restore at a start with no dock' -Condition {
            (Read-LogSince $offset) -match 'the taskbar a copy left hidden is restored'
        } | Out-Null
        $look = Wait-TaskbarSeen 10000
        Assert $look.Seen "a start with no dock left the taskbar off screen: $($look.Said)"
        Wait-Until -TimeoutMs 30000 -What 'the license window showing' -Condition {
            $w = Get-LicenseWindow
            $w -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($w)
        } | Out-Null
        Stop-Dock $dock $proc
        Assert-Restored
    } finally {
        Remove-Item (Join-Path $script:DataDir 'license.json') -ErrorAction SilentlyContinue
    }
}

Record 'A panic restores the taskbar' {
    $bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
    $run = Start-Dock $bench 'panic'
    & "$PSScriptRoot/crash-report.ps1" -Expect -ProcessId $run.Process.Id -Why 'A panic restores the taskbar'
    Wait-Until -TimeoutMs 20000 -What 'panic exit' -Condition { $run.Process.HasExited } | Out-Null
    Assert-Restored
    Assert ((Get-Content $script:LogFile -Raw) -match 'panic; taskbar restored') 'panic hook should log its restore'
}

# The early WebView2 environment (src-tauri/src/preload.rs) copies wry's
# options. The bench's preload-differs gives it one browser argument more:
# the dock must still draw, whether WebView2 refuses its first web view
# (the second try recovers) or not (no browser was running yet).
Record 'The early environment was made with other options: the dock still draws' {
    $bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
    $offset = Get-LogLength
    $run = Start-Dock $bench 'renderer-limit,preload-differs'
    Assert-Hidden
    $log = Read-LogSince $offset
    Assert ($log -match 'surfaces: web view built label="dock"') "the dock's web view should be built"
    $refused = $log -match 'the first web view was refused'
    Write-Host "  the first web view was refused: $refused"
    if ($refused) { Assert ($log -match 'the early browser process ended gone=true') 'the early browser process should have ended before the second try' }
    Stop-Dock $bench $run.Process
    Assert-Restored
}

# KD-065: a start whose dock never draws, WebView2 never answering, must not
# leave the taskbar hidden behind nothing. A killed copy left it hidden
# here, so nothing but the watchdog's 20 s limit brings it back: it ends the
# stuck copy, restores, and says so in a message of its own.
function Test-HungStart([string]$Exe, [string]$Bench, [string]$Why, [scriptblock]$Block = {}) {
    $run = Start-Dock $dock
    Assert-Hidden
    Get-WatchdogProcesses | Stop-Process -Force
    Stop-Process -Id $run.Process.Id -Force
    Start-Sleep -Seconds 1
    $s = Get-TaskbarStatus $script:Watchdog
    Assert ($s.journal -eq 'present') "the taskbar should be left hidden for this case: $($s | ConvertTo-Json -Compress)"
    & $Block
    $from = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
    Add-Content $AskedStalls "$from $($from + 90) $Why"
    $watchdogLog = Join-Path $script:DataDir 'logs\watchdog.log'
    $watchdogAt = if (Test-Path $watchdogLog) { (Get-Item $watchdogLog).Length } else { 0 }
    $offset = Get-LogLength
    $env:KALEO_BENCH = $Bench
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $proc = Start-Process -FilePath $Exe -PassThru
    Remove-Item Env:\KALEO_BENCH -ErrorAction SilentlyContinue
    try {
        $look = Wait-TaskbarSeen 30000
        Write-Host "  taskbar seen after $($clock.ElapsedMilliseconds) ms: $($look.Said)"
        Assert $look.Seen "the taskbar wasn't seen within 30 s of a start that hung: $($look.Said)"
        # Who ended the start: the watchdog at 20 s, or the app itself
        # once WebView2 refused it twice.
        $script:why = $null
        Wait-Until -TimeoutMs 30000 -What 'the start said why it ended' -Condition {
            $dogSaid = if (Test-Path $watchdogLog) { Read-FileFrom $watchdogLog $watchdogAt } else { '' }
            if ($dogSaid -match "the dock hadn't drawn 20 s after its start; ended it") { $script:why = 'watchdog'; return $true }
            if ((Read-LogSince $offset) -match 'the taskbar is restored and Kaleo ends') { $script:why = 'app'; return $true }
            return $false
        } | Out-Null
        Write-Host "  the start was ended by: $script:why"
        # Each says so in a plain Windows message that waits for OK; the
        # measurement build only logs it.
        $owner = if ($script:why -eq 'watchdog') { 'kaleo-watchdog' } else { [IO.Path]::GetFileNameWithoutExtension($Exe) }
        $showsBox = $script:why -eq 'watchdog' -or $Exe -eq $dock
        if ($showsBox) {
            Wait-Until -TimeoutMs 10000 -What "the message from $owner" -Condition {
                @(Get-Process -Name $owner -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowTitle -eq 'Kaleo Dock' }).Count -eq 1
            } | Out-Null
            Get-Process -Name $owner -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowTitle -eq 'Kaleo Dock' } | Stop-Process -Force
        }
        Wait-Until -TimeoutMs 15000 -What 'the stuck copy ended' -Condition { $proc.HasExited } | Out-Null
        Assert-Restored
    } finally {
        if (-not $proc.HasExited) { Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue }
    }
}

Record 'A start that hangs where the dock is built: the taskbar is back within 30 s' {
    Test-HungStart (Join-Path $BenchDir 'kaleo-dock-bench.exe') 'start-hang' 'start-hang: the dock never draws (KD-065)'
}

# The same with WebView2 itself blocked: its browser process is swapped for
# one that only waits (the runner is a throwaway VM with admin rights).
# Whether the start then hangs or gives up, the taskbar must be back.
Record 'WebView2 blocked at start: the taskbar is back within 30 s' {
    $ifeo = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\msedgewebview2.exe'
    try {
        Test-HungStart $dock '' 'WebView2 blocked at start (KD-065)' {
            New-Item -Force -Path $ifeo | Out-Null
            Set-ItemProperty -Path $ifeo -Name Debugger -Value "$env:WINDIR\System32\cmd.exe /c ping -n 600 127.0.0.1 >nul & rem"
            Get-Process msedgewebview2 -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
        }
    } finally {
        Remove-Item -Force -Path $ifeo -ErrorAction SilentlyContinue
        Get-Process ping -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    }
}

# The running dock's page processes: the renderers WebView2's browser
# process for our profile started.
function Get-PageProcesses {
    $all = @(Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe'")
    $browsers = @($all | Where-Object { $_.CommandLine -match 'KaleoDock' -and $_.CommandLine -notmatch '--type=' } | ForEach-Object ProcessId)
    return @($all | Where-Object { $_.ParentProcessId -in $browsers -and $_.CommandLine -match '--type=renderer' })
}

# Ends the dock's page processes (as a crash would) and waits for new ones.
function Stop-PageProcesses {
    $old = @(Get-PageProcesses | ForEach-Object ProcessId)
    Assert ($old.Count -ge 1) 'no page process of the dock was found'
    $old | ForEach-Object { Stop-Process -Id $_ -Force -ErrorAction SilentlyContinue }
    return $old
}

# A crashed page process must not leave an empty dock with the taskbar
# hidden: the pages load again in a new one (page_crash.rs).
Record 'The page process crashes: the dock draws again and the taskbar stays hidden' {
    $since = Get-LogLength
    $run = Start-Dock $dock
    Assert-Hidden
    Wait-Until -TimeoutMs 15000 -What 'dock glass' -Condition { $null -ne (Get-DockGlassRect) } | Out-Null
    $old = Stop-PageProcesses
    Wait-Until -TimeoutMs 10000 -What 'load-again log line' -Condition { (Read-LogSince $since) -match 'page process ended on its own; the page loads again' } | Out-Null
    Wait-Until -TimeoutMs 15000 -What 'a new page process' -Condition {
        $new = @(Get-PageProcesses | ForEach-Object ProcessId)
        $new.Count -ge 1 -and @($new | Where-Object { $_ -in $old }).Count -eq 0
    } | Out-Null
    Wait-Until -TimeoutMs 15000 -What 'dock drawn again' -Condition { $null -ne (Get-DockGlassRect) } | Out-Null
    Assert (-not $run.Process.HasExited) 'the dock should keep running after one crash'
    Assert-Hidden
    Stop-Dock $dock $run.Process
    Assert-Restored
}

# One page process crashes; later, a page process that was running all
# along (the dock's original) ends on its own. Counting passes the late
# one over (it was running at the counted crash), but its page must load
# again: never a blank dock with the taskbar hidden, never a quit. Then
# two whole crashes: had the late end counted, the second would quit.
#
# The shipped build puts every page in one renderer (docs/architecture.md,
# "One renderer for every web view"), so a second page process is there
# only when WebView2 keeps a spare, which holds no page: whether this
# could start was luck. The bench build leaves the shared-renderer
# switches out unless asked, so each surface has a page process of its
# own; its crash rules are the shipped ones (page_crash.rs).
Record 'A page process from before a crash ends later: its page loads again, uncounted' {
    $since = Get-LogLength
    $bench = Join-Path $BenchDir 'kaleo-dock-bench.exe'
    $run = Start-Dock $bench 'processes'
    try {
        Assert-Hidden
        Wait-Until -TimeoutMs 15000 -What 'dock glass' -Condition { $null -ne (Get-DockGlassRect) } | Out-Null
        # Every surface built first, so each has its page process.
        Wait-Until -TimeoutMs 20000 -What 'the popups built' -Condition { (Read-LogSince $since) -match 'popups ready' } | Out-Null
        Wait-Until -TimeoutMs 20000 -What 'two page processes (dock and another surface)' -Condition { @(Get-PageProcesses).Count -ge 2 } | Out-Null
        $original = @(Get-PageProcesses | Sort-Object CreationDate)
        # Every one but the oldest, the dock's: the newest alone can be
        # WebView2's spare process, which holds no page and is told to no
        # web view, or gone already.
        $crashed = @($original | Select-Object -Skip 1 | ForEach-Object ProcessId)
        Write-Host "  page processes at the start: $($original.Count); crashing all but the oldest"
        $crashed | ForEach-Object { Stop-Process -Id $_ -Force -ErrorAction SilentlyContinue }
        Wait-Until -TimeoutMs 10000 -What 'the crash counted' -Condition { (Read-LogSince $since) -match 'page process ended on its own; the page loads again.*counted=true' } | Out-Null
        Wait-Until -TimeoutMs 15000 -What 'dock glass after the crash' -Condition { $null -ne (Get-DockGlassRect) } | Out-Null
        Assert (-not $run.Process.HasExited) 'the dock should keep running after the first crash'
        Assert-Hidden

        # Later: every process from the start still running ends, the
        # dock's original among them.
        Start-Sleep -Seconds 30
        $late = @($original | Where-Object { $_.ProcessId -notin $crashed -and (Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue) } | ForEach-Object ProcessId)
        Assert ($late.Count -ge 1) 'a page process from the start should still be running'
        $mark = Get-LogLength
        $late | ForEach-Object { Stop-Process -Id $_ -Force -ErrorAction SilentlyContinue }
        Wait-Until -TimeoutMs 10000 -What 'the late end loading its page again' -Condition {
            (Read-LogSince $mark) -match 'page process ended (on its own|beside a recycle); the page loads again'
        } | Out-Null
        Start-Sleep -Milliseconds 2500
        $lines = (Read-LogSince $mark) -split "`n" | Where-Object { $_ -match 'page process' }
        $lines | ForEach-Object { Write-Host "  log | $($_.Trim())" }
        Assert (@($lines | Where-Object { $_ -match 'counted=true' }).Count -eq 0) 'the late end should not count (it was running at the counted crash)'
        Wait-Until -TimeoutMs 15000 -What 'the dock page back after the late end' -Condition { $null -ne (Get-DockGlassRect) } | Out-Null
        Assert (-not $run.Process.HasExited) 'the dock should keep running after the late end'
        Assert-Hidden

        # Two whole crashes: counts 2 and 3, so the dock keeps running.
        foreach ($crash in 2, 3) {
            Wait-Until -TimeoutMs 15000 -What "dock glass before crash $crash" -Condition { $null -ne (Get-DockGlassRect) } | Out-Null
            $old = Stop-PageProcesses
            Wait-Until -TimeoutMs 15000 -What "a new page process after crash $crash" -Condition {
                $new = @(Get-PageProcesses | ForEach-Object ProcessId)
                $new.Count -ge 1 -and @($new | Where-Object { $_ -in $old }).Count -eq 0
            } | Out-Null
            # Let every web view hear of this crash before the next one.
            Start-Sleep -Milliseconds 2500
            Assert (-not $run.Process.HasExited) "the dock should keep running after crash $crash (had the late end counted, this would quit)"
        }
        Wait-Until -TimeoutMs 15000 -What 'the dock page back' -Condition { $null -ne (Get-DockGlassRect) } | Out-Null
        Assert-Hidden
    } finally {
        if (-not $run.Process.HasExited) { Stop-Dock $bench $run.Process }
    }
    Assert-Restored
}

# More than 3 crashes in 10 minutes: the app quits through its usual exit,
# so the taskbar comes back.
Record 'The page process keeps crashing: the app quits and the taskbar comes back' {
    $since = Get-LogLength
    $run = Start-Dock $dock
    $null = $run.Process.Handle
    Assert-Hidden
    for ($crash = 1; $crash -le 3; $crash++) {
        Wait-Until -TimeoutMs 15000 -What "dock glass before crash $crash" -Condition { $null -ne (Get-DockGlassRect) } | Out-Null
        $old = Stop-PageProcesses
        Wait-Until -TimeoutMs 15000 -What "a new page process after crash $crash" -Condition {
            $new = @(Get-PageProcesses | ForEach-Object ProcessId)
            $new.Count -ge 1 -and @($new | Where-Object { $_ -in $old }).Count -eq 0
        } | Out-Null
        # Let every web view hear of this crash before the next one.
        Start-Sleep -Milliseconds 2500
        Assert (-not $run.Process.HasExited) "the dock should keep running after crash $crash"
    }
    Wait-Until -TimeoutMs 15000 -What 'dock glass before crash 4' -Condition { $null -ne (Get-DockGlassRect) } | Out-Null
    $null = Stop-PageProcesses
    Wait-Until -TimeoutMs 20000 -What 'dock exit after crash 4' -Condition { $run.Process.HasExited } | Out-Null
    Assert-Restored
    Assert ((Read-LogSince $since) -match 'page process keeps ending; quitting so the taskbar comes back') 'the quit should be logged'
    Assert ($run.Process.ExitCode -eq 0) ('the dock should end through its usual quit (0), not 0x{0:x8}' -f $run.Process.ExitCode)
}

Record 'Explorer restart: the dock hides the new taskbar again' {
    $run = Start-Dock $dock
    Assert-Hidden
    Get-Process explorer | Stop-Process -Force
    Start-Sleep -Seconds 3
    if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe }
    Wait-Until -TimeoutMs 30000 -What 'taskbar hidden again' -Condition {
        $s = Get-TaskbarStatus $script:Watchdog
        $s.shellRunning -and $s.primaryTaskbarVisible -eq $false
    } | Out-Null
    Assert (-not $run.Process.HasExited) 'the dock survives an Explorer restart'
    Stop-Dock $dock $run.Process
    Assert-Restored
}

# At sign-in the dock can start before Explorer has made the taskbar.
# Windows restarts a killed Explorer by itself; on this CI machine only,
# that is switched off for the test so the dock really starts without one.
Record 'Started while Explorer is down: the taskbar is hidden once it starts' {
    # A second Explorer kill within 30 s makes TranslucentTB stop with a
    # dialog ("Windows Explorer restarted twice"), which then flashes on the
    # taskbar. It sits this one out and starts again after it.
    if ($Alongside -eq 'TranslucentTB') { Stop-TranslucentTB; $script:TtbStopped = $true }
    $winlogon = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon'
    $autoRestart = (Get-ItemProperty $winlogon -Name AutoRestartShell -ErrorAction SilentlyContinue).AutoRestartShell
    Set-ItemProperty $winlogon -Name AutoRestartShell -Value 0 -Type DWord
    try {
        Get-Process explorer | Stop-Process -Force
        Wait-Until -What 'Explorer gone' -Condition { -not (Get-Process explorer -ErrorAction SilentlyContinue) } | Out-Null
        $offset = Get-LogLength
        $run = Start-Process -FilePath $dock -PassThru
        Wait-Until -TimeoutMs 30000 -What 'dock waiting for Explorer' -Condition {
            (Read-LogSince $offset) -match "Explorer isn't running yet"
        } | Out-Null
    } finally {
        if ($null -ne $autoRestart) { Set-ItemProperty $winlogon -Name AutoRestartShell -Value $autoRestart -Type DWord }
        if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe }
    }
    Wait-Until -TimeoutMs 30000 -What 'taskbar hidden once Explorer is back' -Condition {
        $s = Get-TaskbarStatus $script:Watchdog
        $s.shellRunning -and $s.primaryTaskbarVisible -eq $false -and $s.journal -eq 'present'
    } | Out-Null
    Stop-Dock $dock $run
    Assert-Restored
}

Record 'A second copy makes the first one answer, then exits at once' {
    $run = Start-Dock $dock
    Assert-Hidden
    $offset = Get-LogLength
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $second = [Diagnostics.Process]::Start($dock)
    Assert ($second.WaitForExit(10000)) 'second copy should exit'
    $exitMs = $sw.ElapsedMilliseconds
    Assert ($second.ExitCode -eq 0) "second copy exit code $($second.ExitCode)"
    $log = Read-LogSince $offset
    Assert ($log -match 'second launch; showing the dock') 'the running copy should pulse in answer'
    Assert ($log -match 'it showed itself and this copy exits') 'the second copy should hear the answer'
    Write-Host "KALEO_SECOND_LAUNCH exit_ms=$exitMs"
    # The old behaviour waited out the full 3 s for a lock that never came.
    Assert ($exitMs -lt 1500) "the second copy should exit as soon as the first answers, took $exitMs ms"
    Assert (-not $run.Process.HasExited) 'first copy still running'
    Assert-Hidden
    Stop-Dock $dock $run.Process
    Assert-Restored
}

Record 'Quit, then start again within 100 ms: the new copy runs and keeps the taskbar hidden' {
    $run = Start-Dock $dock
    Assert-Hidden
    $old = $run.Process
    $oldWatchers = @(Get-Watchers | ForEach-Object ProcessId)
    $offset = Get-LogLength
    # The quit is sent when this process sets the event and exits.
    $quit = [Diagnostics.Process]::Start($dock, '--quit')
    Assert ($quit.WaitForExit(5000)) '--quit should return'
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $next = [Diagnostics.Process]::Start($dock)
    $gapMs = $sw.ElapsedMilliseconds
    $oldAlive = -not $old.HasExited
    Assert ($gapMs -lt 100) "the new copy should start within 100 ms of the quit, took $gapMs ms"

    Wait-Until -TimeoutMs 30000 -What 'the new copy showing the dock' -Condition {
        (Read-LogSince $offset) -match 'dock_visible_ms=\d+'
    } | Out-Null
    $log = Read-LogSince $offset
    Assert (-not $next.HasExited) "the new copy should keep running (exit code $(if ($next.HasExited) { $next.ExitCode }))"
    Assert ($log -notmatch 'already running') 'the new copy must not take the exiting one for a running one'
    $waitedMs = if ($log -match 'waited_ms=(\d+)') { [int]$Matches[1] } else { 0 }
    # The lock used to stay held until the old process was gone (about 2 s).
    Assert ($waitedMs -lt 1000) "the new copy waited $waitedMs ms for the lock"
    Assert-Hidden

    # The old process, its web view and its watchdog end in their own time.
    # None of them may give the taskbar back under the new dock.
    Wait-Until -TimeoutMs 15000 -What 'the old copy exiting' -Condition { $old.HasExited } | Out-Null
    $oldExitMs = $sw.ElapsedMilliseconds
    Wait-Until -TimeoutMs 15000 -What 'the old watchdog exiting' -Condition {
        @(Get-Watchers | Where-Object { $oldWatchers -contains $_.ProcessId }).Count -eq 0
    } | Out-Null
    Start-Sleep -Milliseconds 500
    Assert-Hidden
    Assert ((Get-Watchers).Count -eq 1) "the new copy should have one watchdog, found $((Get-Watchers).Count)"
    Write-Host "KALEO_RELAUNCH gap_ms=$gapMs waited_ms=$waitedMs old_alive_at_start=$oldAlive old_exit_ms=$oldExitMs"
    Stop-Dock $dock $next
    Assert-Restored
}

# Samples where the primary taskbar is for $Ms: on screen means visible and
# inside its monitor, not slid off the edge by auto-hide. Returns when it
# first came on screen, its longest stretch on screen, and whether it is on
# screen at the end.
function Watch-TaskbarOnScreen([int]$Ms) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $first = $null
    $since = $null
    $longest = 0
    $on = $false
    $spans = @()
    while ($clock.ElapsedMilliseconds -lt $Ms) {
        $tray = [KaleoCi.Native]::FindWindowW('Shell_TrayWnd', [NullString]::Value)
        $on = $false
        if ($tray -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($tray)) {
            $r = Get-WindowRect $tray
            $m = Get-MonitorRect $tray
            $on = $r.Left -ge $m.Left -and $r.Top -ge $m.Top -and $r.Right -le $m.Right -and $r.Bottom -le $m.Bottom
        }
        $now = $clock.ElapsedMilliseconds
        if ($on -and $null -eq $since) {
            $since = $now
            if ($null -eq $first) { $first = $now }
        } elseif (-not $on -and $null -ne $since) {
            $spans += "$since-$now ms"
            $longest = [Math]::Max($longest, $now - $since)
            $since = $null
        }
        Start-Sleep -Milliseconds 50
    }
    if ($null -ne $since) {
        $spans += "$since ms-end"
        $longest = [Math]::Max($longest, $clock.ElapsedMilliseconds - $since)
    }
    $summary = if ($spans.Count -gt 0) { $spans -join ', ' } else { 'never' }
    return [pscustomobject]@{ First = $first; Longest = $longest; OnAtEnd = $on; Summary = $summary }
}

# A user who has auto-hide on must keep it, however the dock ends, and not
# just for a moment. The owner's PC: a menu Quit put it back, Windows turned
# it off again within half a minute, and the next start took "off" for the
# user's setting. Each way of ending gets two full rounds with a wait after
# each, and every start must see the user's "on".
#
# After an unexpected end (End task, a crash) the watchdog also shows the
# auto-hidden taskbar for about 3 s, so the user sees it is back.
function Test-AutoHideKept([string]$How, [scriptblock]$End, [bool]$ExpectPeek = $false) {
    Set-UserAutoHide $true
    try {
        foreach ($round in 1, 2) {
            $offset = Get-LogLength
            $run = Start-Dock $dock
            Assert-Hidden
            Assert ((Read-LogSince $offset) -match 'original_autohide=true') "round ${round}: the dock should start with the user's auto-hide on as the original"
            [void][KaleoCi.Native]::SetCursorPos(0, 0)
            & $End $run
            $peek = Watch-TaskbarOnScreen 7000
            Write-Host "Round ${round}, ${How}: taskbar on screen $($peek.Summary)"
            if ($ExpectPeek) {
                Assert ($null -ne $peek.First -and $peek.First -le 2500) "round ${round}: the taskbar should come on screen within 2.5 s of ${How} (on screen $($peek.Summary))"
                Assert ($peek.Longest -ge 2000 -and $peek.Longest -le 4500) "round ${round}: the taskbar should stay on screen about 3 s (on screen $($peek.Summary))"
                Assert (-not $peek.OnAtEnd) "round ${round}: auto-hide should take the taskbar away again (on screen $($peek.Summary))"
            }
            Assert-Restored -ExpectAutoHide $true
            Start-Sleep -Seconds 5
            $live = Get-TaskbarAutoHide
            $saved = Get-SavedAutoHide
            Write-Host "Round ${round}, ${How}: 5 s later auto-hide is $live, saved $saved"
            Assert $live "round ${round}: auto-hide should still be on 5 s after ${How}"
            Assert ($saved -ne $false) "round ${round}: auto-hide should still be saved on 5 s after ${How}"
        }
    } finally {
        $watchdogLog = Join-Path $script:DataDir 'logs\watchdog.log'
        if (Test-Path $watchdogLog) { Get-Content $watchdogLog -Tail 6 | ForEach-Object { Write-Host "  watchdog: $_" } }
        Set-UserAutoHide $false
    }
}

# The owner's ruling (23 Dec 2026): a taskbar on auto-hide at first start
# makes the dock hide itself and keep no room, so desktop icons don't move.
Record 'First start with auto-hide on: the dock hides itself and keeps no room' {
    $file = Join-Path $script:DataDir 'settings.json'
    $kept = if (Test-Path $file) { Get-Content $file -Raw } else { $null }
    Set-UserAutoHide $true
    try {
        Remove-Item $file -Force -ErrorAction SilentlyContinue
        $since = Get-LogLength
        $run = Start-Dock $dock
        Assert-Hidden
        Assert ((Read-LogSince $since) -match 'settings: the taskbar at first start auto_hides=Some\(true\)') "the dock should read the user's auto-hide at first start"
        $saved = Get-Content $file -Raw | ConvertFrom-Json
        Assert ($saved.dock.hide -eq 'always' -and $saved.dock.reserveSpace -eq $false) "first settings should hide the dock and keep no room ($($saved.dock | ConvertTo-Json -Compress))"
        $wa = Get-WorkArea
        Assert ($wa.Bottom -eq $wa.ScreenHeight) "no room should be kept (work area bottom $($wa.Bottom) of $($wa.ScreenHeight))"
        Stop-Dock $dock $run.Process
        Assert-Restored -ExpectAutoHide $true
    } finally {
        Set-UserAutoHide $false
        if ($null -ne $kept) {
            Set-Content -Path $file -Value $kept -Encoding utf8NoBOM -NoNewline
        } else {
            Remove-Item $file -Force -ErrorAction SilentlyContinue
        }
    }
}

Record 'Auto-hide on is kept: menu Quit, twice' {
    Test-AutoHideKept 'a menu Quit' {
        param($run)
        # The menu stays open past the moment the previews window is made
        # (a second after the dock shows): that once hung the dock.
        Invoke-DockMenuQuit -HoldMs 1500
        try {
            Wait-Until -What 'the dock quitting from its menu' -Condition { $run.Process.HasExited } | Out-Null
        } catch {
            Write-Host "  menu: $($script:menuItems -join ' | ')"
            (Read-LogSince $offset) -split "`n" | Select-Object -Last 8 | ForEach-Object { Write-Host "  log: $($_.Trim())" }
            throw
        }
        Assert ((Read-LogSince $offset) -match 'quit from the menu') 'the dock should have quit through its menu'
    }
}

# KD-080: another program (a backup, a scan) holding the journal at the
# moment of a Quit once made the restore call it damaged and switch the
# user's auto-hide off for good. Held with no sharing through the Quit and
# 3 s more: the taskbar must come back, auto-hide must stay on meanwhile,
# and once it is free the watchdog finishes the restore.
Record 'Auto-hide on is kept: the journal held at Quit, twice (KD-080)' {
    Test-AutoHideKept 'a Quit with the journal held' {
        param($run)
        $path = Join-Path $script:DataDir 'taskbar-journal.json'
        $held = [System.IO.File]::Open($path, 'Open', 'Read', 'None')
        try {
            $since = Get-LogLength
            Stop-Dock $dock $run.Process
            Assert (Wait-Until -TimeoutMs 5000 -What 'the taskbar back' -Condition { Test-TaskbarVisible }) 'the taskbar should come back with its journal held'
            Start-Sleep -Seconds 3
            Assert (Get-TaskbarAutoHide) 'auto-hide should stay on while the journal is held'
            Assert (Test-Path $path) 'the journal should stay while it is held'
            Assert ((Read-LogSince $since) -match "the restore journal is there but can't be read") 'the dock should say why it left auto-hide alone'
        } finally {
            $held.Dispose()
        }
    }
}

Record 'Auto-hide on is kept: the watchdog restores after a crash, twice' {
    Test-AutoHideKept 'a crash' {
        param($run)
        Stop-Process -Id $run.Process.Id -Force
    } -ExpectPeek $true
}

Record 'Auto-hide on is kept: End task, twice' {
    Test-AutoHideKept 'End task' {
        param($run)
        # Task Manager asks the app to close first, then ends it.
        & taskkill.exe /PID $run.Process.Id | Out-Null
        Start-Sleep -Seconds 1
        if (-not $run.Process.HasExited) { & taskkill.exe /F /PID $run.Process.Id | Out-Null }
    } -ExpectPeek $true
}

Record 'Auto-hide on is kept: the sign-in safety net restores, twice' {
    Test-AutoHideKept 'the sign-in safety net' {
        param($run)
        $command = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\RunOnce').KaleoDockTaskbarRestore
        Assert ($command -match '^"([^"]+)"\s+(.+)$') "unexpected RunOnce command: $command"
        $exe = $Matches[1]
        $arguments = $Matches[2]
        $ids = @(Get-Watchers | ForEach-Object ProcessId) + $run.Process.Id
        Stop-Process -Id $ids -Force
        Start-Sleep -Seconds 1
        # What Windows runs at the next sign-in.
        Start-Process -FilePath $exe -ArgumentList $arguments -Wait -NoNewWindow
    }
}

# The likely cause on the owner's PC: Explorer had auto-hide on, but its
# saved copy said off, and Explorer reloads the saved copy. The restore must
# save the user's setting, so it survives Explorer starting again.
Record 'Auto-hide on with a stale saved copy: kept after an Explorer restart' {
    Set-TaskbarAutoHide $true
    Set-SavedAutoHide $false
    try {
        $run = Start-Dock $dock
        Assert-Hidden
        Stop-Dock $dock $run.Process
        Assert-Restored -ExpectAutoHide $true
        $saved = Get-SavedAutoHide
        Write-Host "Saved after the restore: $saved"
        Assert ($saved -ne $false) 'the restore should save auto-hide on'
        Get-Process explorer | Stop-Process -Force
        Start-Sleep -Seconds 3
        if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe }
        Wait-Until -TimeoutMs 30000 -What 'the taskbar back after the Explorer restart' -Condition {
            (Get-TaskbarStatus $script:Watchdog).shellRunning
        } | Out-Null
        Start-Sleep -Seconds 2
        Assert (Get-TaskbarAutoHide) 'auto-hide should still be on after Explorer restarts'
    } finally {
        Set-UserAutoHide $false
    }
}

Record 'A corrupted settings file is set aside, the dock still starts' {
    Set-Content -Path (Join-Path $script:DataDir 'settings.json') -Value '{"version": 1, "taskb'
    $run = Start-Dock $dock
    Assert (@(Get-ChildItem $script:DataDir -Filter 'settings.corrupt-*.json').Count -ge 1) 'corrupt file kept for support'
    Stop-Dock $dock $run.Process
    Assert-Restored
}

# KD-077 to KD-079. A start that reads the whole file keeps a copy; a
# damaged file is replaced by it, and what widgets kept stays: here the
# games' times, which an ordinary start without a games widget deletes.
Record 'A damaged settings file costs neither the settings nor what widgets kept' {
    $file = Join-Path $script:DataDir 'settings.json'
    $good = Join-Path $script:DataDir 'settings.last-good.json'
    $games = Join-Path $script:DataDir 'games.json'
    $before = if (Test-Path $file) { [IO.File]::ReadAllBytes($file) } else { $null }
    try {
        # A field from another build, one it doesn't know, and a choice it
        # can't read: only the last is lost.
        $json = '{"version": 12, "dock": {"size": "s", "hide": "sometimes", "later": 5}, "later": {"n": 1}, "widgets": {"items": []}, "apps": {"pinned": [], "importedTaskbarPins": true}}'
        [IO.File]::WriteAllText($file, $json)
        $run = Start-Dock $dock
        Stop-Dock $dock $run.Process
        $saved = Get-Content $file -Raw | ConvertFrom-Json
        Assert ($saved.dock.size -eq 's' -and $saved.later.n -eq 1) 'an odd field costs only itself'

        [IO.File]::WriteAllText($file, $json.Replace('sometimes', 'never'))
        $run = Start-Dock $dock
        Stop-Dock $dock $run.Process
        Assert (Test-Path $good) 'a file read whole is copied'

        [IO.File]::WriteAllBytes($file, [byte[]]::new(700))
        [IO.File]::WriteAllText($games, '{}')
        foreach ($start in 'the start with the damaged file', 'the one after it') {
            $run = Start-Dock $dock
            Start-Sleep -Seconds 2
            Stop-Dock $dock $run.Process
            $saved = Get-Content $file -Raw | ConvertFrom-Json
            Assert ($saved.dock.size -eq 's') "the last good settings are used at $start"
            Assert ($saved.lostWidgets -gt 0) "the file says that widgets may be missing at $start"
            Assert (Test-Path $games) "what a widget kept is still there at $start"
        }
        Assert-Restored
    } finally {
        Remove-Item $good, $games -ErrorAction SilentlyContinue
        if ($before) { [IO.File]::WriteAllBytes($file, $before) }
    }
}

# "Hide the dock automatically" (dock.hide = "always"): the dock reserves
# nothing and, once it has taken over, slides away until the pointer rests
# at the screen edge. Hidden, its window keeps only a strip of at most
# 2 px along the edge. The Windows taskbar stays hidden throughout, and a
# quit from the dock's menu (revealed first) gives it back.
function Write-HidingSettings {
    $json = @{
        version = 10
        taskbar = @{ mode = 'full' }
        dock = @{ size = 'm'; reserveSpace = $true; clockSeconds = $false; trayOrder = @('battery', 'wifi', 'sound', 'clock'); hide = 'always' }
        apps = @{ pinned = @(); importedTaskbarPins = $true }
        trayIcons = @{}
        widgets = @{ items = @() }
        keepAwake = @{ minutes = 120; screenOn = $false; pluggedOnly = $true; stopOnLock = $false }
    }
    New-Item -ItemType Directory -Force -Path $script:DataDir | Out-Null
    Set-Content -Path (Join-Path $script:DataDir 'settings.json') -Value ($json | ConvertTo-Json -Depth 5) -Encoding utf8NoBOM
}

# The dock window's clip box (window pixels), or $null with no clip.
function Get-DockClipBox([IntPtr]$Hwnd) {
    $box = New-Object KaleoCi.Native+RECT
    if ([KaleoCi.Native]::GetWindowRgnBox($Hwnd, [ref]$box) -ge 2) { return $box }
    return $null
}

function Wait-DockHidden([long]$Since, [IntPtr]$Hwnd) {
    Wait-Until -TimeoutMs 10000 -What 'dock: hidden' -Condition { (Read-LogSince $Since) -match 'dock: hidden' } | Out-Null
    $box = Get-DockClipBox $Hwnd
    Assert ($null -ne $box -and ($box.Bottom - $box.Top) -le 2) "the hidden dock should keep only a strip at most 2 px deep (clip $(if ($box) { "$($box.Left),$($box.Top)-$($box.Right),$($box.Bottom)" } else { 'none' }))"
    $frame = Get-DockWindowFrame
    $screen = Get-MonitorRect $Hwnd
    Assert ($frame.Top + $box.Bottom -eq $screen.Bottom) "the strip should lie on the screen's bottom row (window $($frame.Top)-$($frame.Bottom), clip $($box.Top)-$($box.Bottom), screen bottom $($screen.Bottom))"
    Assert (-not [KaleoCi.Native]::IsWindowVisible((Get-ShadowWindow))) 'the shadow should be hidden with the dock'
    Assert (-not (Test-TaskbarVisible)) 'the Windows taskbar should stay hidden while the dock is'
}

function Show-DockAtEdge([IntPtr]$Hwnd) {
    $screen = Get-MonitorRect $Hwnd
    $since = Get-LogLength
    Move-Pointer ([int](($screen.Left + $screen.Right) / 2)) ($screen.Bottom - 1)
    Wait-Until -TimeoutMs 5000 -What 'dock: revealed (edge rest)' -Condition { (Read-LogSince $since) -match 'dock: revealed \(edge rest\)' } | Out-Null
    Wait-Until -TimeoutMs 3000 -What 'the dock clipped to its glass again' -Condition {
        $box = Get-DockClipBox $Hwnd
        $null -ne $box -and ($box.Bottom - $box.Top) -gt 2
    } | Out-Null
}

Record 'Hide the dock automatically: hides, comes back at the edge, quit restores the taskbar' {
    $settingsFile = Join-Path $script:DataDir 'settings.json'
    $saved = if (Test-Path $settingsFile) { Get-Content $settingsFile -Raw } else { $null }
    try {
        Write-HidingSettings
        $offset = Get-LogLength
        $run = Start-Dock $dock
        $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock')
        $screen = Get-MonitorRect $hwnd
        $screenMiddle = { Move-Pointer ([int](($screen.Left + $screen.Right) / 2)) ([int](($screen.Top + $screen.Bottom) / 2)) }
        & $screenMiddle
        Assert-Hidden
        Wait-DockHidden $offset $hwnd
        $work = (Get-WorkArea).Bottom
        Assert ($work -eq $screen.Bottom) "a dock that hides reserves nothing (work area bottom $work, screen bottom $($screen.Bottom))"

        Show-DockAtEdge $hwnd
        Assert (-not (Test-TaskbarVisible)) 'the Windows taskbar should stay hidden when the dock comes back'

        $since = Get-LogLength
        & $screenMiddle
        Wait-DockHidden $since $hwnd

        # A hidden dock has no menu to quit from: bring it back, then quit.
        Show-DockAtEdge $hwnd
        Wait-Until -TimeoutMs 3000 -What 'the glass back on screen' -Condition {
            $glass = Get-DockGlassRect
            $null -ne $glass -and $glass.Bottom -lt $screen.Bottom
        } | Out-Null
        Start-Sleep -Milliseconds 300
        $since = Get-LogLength
        Invoke-DockMenuQuit
        Wait-Until -What 'the dock quitting from its menu' -Condition { $run.Process.HasExited } | Out-Null
        Assert ((Read-LogSince $since) -match 'quit from the menu') 'the dock should have quit through its menu'
        Assert-Restored
    } finally {
        if ($null -ne $saved) { Set-Content -Path $settingsFile -Value $saved -NoNewline -Encoding utf8NoBOM }
        else { Remove-Item $settingsFile -Force -ErrorAction SilentlyContinue }
    }
}

# With another taskbar tool running: the taskbar stays hidden, apart from
# blinks the re-hide catches at once, and the dock never pauses its re-hide
# (it does after 10 re-shows in 5 s, for 30 s).
if ($Alongside -eq 'TranslucentTB') {
    function Assert-StaysHidden([int]$Ms, [long]$Since) {
        $seen = Watch-TaskbarOnScreen $Ms
        Write-Host "Taskbar on screen over $Ms ms: $($seen.Summary)"
        Assert (-not $seen.OnAtEnd) "the taskbar should be hidden at the end ($($seen.Summary))"
        Assert ($seen.Longest -le 500) "the taskbar showed for $($seen.Longest) ms at once ($($seen.Summary))"
        Assert ((Read-LogSince $Since) -notmatch 'keeps coming back') 'the dock should never have to pause its re-hide'
    }

    Record 'Alongside TranslucentTB: the taskbar stays hidden, quit restores it' {
        $since = Get-LogLength
        $run = Start-Dock $dock
        Assert-Hidden
        Assert-StaysHidden 20000 $since
        Write-ScreenShot 'translucenttb-with-dock'
        Stop-Dock $dock $run.Process
        Assert-Restored
        Write-ScreenShot 'translucenttb-after-quit'
    }

    Record 'Alongside TranslucentTB: it restarts while the dock runs' {
        $since = Get-LogLength
        $run = Start-Dock $dock
        Assert-Hidden
        Stop-TranslucentTB
        Assert-StaysHidden 5000 $since
        Start-TranslucentTB $ttb
        Assert-StaysHidden 10000 $since
        Stop-Process -Id $run.Process.Id -Force
        Assert-Restored
    }
}

# Every scale the owner asked for, every size, the setting on and off. The
# dock runs throughout: scale changes reach it live (WM_DPICHANGED) and the
# settings reach it live too (it watches settings.json). A real maximised
# window must end exactly at the dock's top whenever windows are kept clear:
# at the glass the page draws, not at the top of the room the window keeps
# above it for magnified icons.
$bands = [System.Collections.Generic.List[object]]::new()
$glassMisses = [System.Collections.Generic.List[string]]::new()
Record 'Maximised windows end at the dock top: S, M, L at 100, 125, 150 and 175%' {
    $original = Get-DisplayResolution
    $resolution = Set-DisplayResolution 1920 1080
    Write-Host "Resolution $($original.Width)x$($original.Height) -> 1920x1080: result $resolution"
    # The desktop with no dock and no window over it, where the dock will
    # be (above the taskbar's rows): what shows through wherever the dock
    # draws nothing. The wallpaper is laid out in physical pixels, the same
    # at every display scale.
    Start-Sleep -Milliseconds 500
    $bare = Get-ScreenBitmap 0 880 1920 152
    Write-DockSettings 'm' $true
    $run = Start-Dock $dock
    $dockHwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock')
    $notepad = Start-Process notepad.exe -PassThru
    Wait-Until -What 'Notepad window' -Condition { $notepad.Refresh(); $notepad.MainWindowHandle -ne [IntPtr]::Zero } | Out-Null
    [void][KaleoCi.Native]::ShowWindow($notepad.MainWindowHandle, 3) # SW_MAXIMIZE
    try {
        foreach ($percent in 100, 125, 150, 175) {
            Set-DisplayScale $percent
            $dpi = [int]($percent * 96 / 100)
            Wait-Until -TimeoutMs 15000 -What "display scale $percent%" -Condition {
                [KaleoCi.Native]::GetDpiForWindow($dockHwnd) -eq $dpi
            } | Out-Null
            $scale = $percent / 100.0
            foreach ($size in 's', 'm', 'l') {
                foreach ($reserve in $true, $false) {
                    Write-DockSettings $size $reserve
                    $height = PxAt $dockHeights[$size] $scale
                    $gap = PxAt $(if ($reserve) { $gapReserved } else { $gapFloating }) $scale
                    $screen = Get-MonitorRect $dockHwnd
                    $wantTop = $screen.Bottom - $gap - $height
                    $wantBottom = if ($reserve) { $screen.Bottom } else { $screen.Bottom - $gap }
                    $wantWork = if ($reserve) { $wantTop } else { $screen.Bottom }
                    $script:seen = $null
                    $ok = $true
                    try {
                        Wait-Until -TimeoutMs 8000 -What "$size reserve=$reserve at $percent%" -Condition {
                            $win = Get-DockWindowRect
                            $max = Get-FrameBounds $notepad.MainWindowHandle
                            $script:seen = [pscustomobject]@{ Win = $win; Max = $max; Work = (Get-WorkArea).Bottom }
                            $win.Top -eq $wantTop -and $win.Bottom -eq $wantBottom -and $max.Bottom -eq $wantWork -and $script:seen.Work -eq $wantWork
                        } | Out-Null
                    } catch { $ok = $false }
                    $seen = $script:seen
                    # The page lays the glass out after the core moves the
                    # window: waited for too, then read off the screen as
                    # well (UI Automation reports the box the page laid
                    # out; the pixels show where it is drawn).
                    $script:glass = $null
                    try {
                        Wait-Until -TimeoutMs 4000 -What "the glass at $wantTop" -Condition {
                            $script:glass = Get-DockGlassRect
                            ($null -ne $script:glass) -and ([math]::Abs($script:glass.Top - $wantTop) -le 1)
                        } | Out-Null
                    } catch { }
                    $seen | Add-Member -NotePropertyName Glass -NotePropertyValue $script:glass
                    $mid = [int](($seen.Win.Left + $seen.Win.Right) / 2)
                    $column = Get-ScreenColumn $mid ($wantTop - 3) ($wantTop + 4)
                    $bareColumn = (($wantTop - 3)..($wantTop + 4) | ForEach-Object { Format-Colour $bare.GetPixel($mid, $_ - 880) }) -join ' '
                    Write-Host "  $size reserve=$reserve at $percent%: glass laid out from $(if ($script:glass) { $script:glass.Top } else { 'not found' }) (want $wantTop); screen at x $mid, rows $($wantTop - 3) to $($wantTop + 4): $column; with no dock: $bareColumn"
                    Write-Host "    windows: $(Get-WindowLayers $dockHwnd)"
                    # Kept clear, nothing but the dock is on the band's
                    # top row: if the glass is drawn there, that row is not
                    # the bare desktop. A glass drawn a pixel low leaves the
                    # desktop showing between it and a maximised window.
                    if ($reserve) {
                        $drawn = Get-ScreenPixel $mid $wantTop
                        $under = $bare.GetPixel($mid, $wantTop - 880)
                        $apart = Get-ColourDistance $drawn $under
                        # A drawn rim row is 40 or more from the bare desktop;
                        # a row the glass only grazes is under 10.
                        if ($apart -lt 20) {
                            $glassMisses.Add("$size at $percent%: row $wantTop is the bare desktop ($(Format-Colour $drawn), with no dock $(Format-Colour $under))")
                        }
                    }
                    $bands.Add([pscustomobject]@{
                        Scale = "$percent%"; Size = $size.ToUpper(); Keep = $reserve
                        Reserved = $screen.Bottom - $seen.Work; DockTop = $seen.Win.Top; GlassTop = $seen.Glass.Top; WindowTop = (Get-DockWindowFrame).Top; MaximisedBottom = $seen.Max.Bottom
                        Gap = $gap; Ok = $ok
                    })
                    $glassTop = if ($null -ne $seen.Glass) { $seen.Glass.Top } else { 'not found' }
                    Assert $ok "$size reserve=$reserve at $percent%: dock $($seen.Win.Top)-$($seen.Win.Bottom) (want $wantTop-$wantBottom), maximised bottom $($seen.Max.Bottom), work area $($seen.Work) (want $wantWork)"
                    Assert ($seen.Win.Left -eq (PxAt $dockInset $scale)) "dock window should start at the inset ($($seen.Win.Left))"
                    if ($reserve) {
                        Assert ($seen.Max.Bottom -eq $seen.Win.Top) "maximised window bottom $($seen.Max.Bottom) must equal the dock top $($seen.Win.Top)"
                    }
                    # The window is taller than what it reserves: it keeps
                    # room above the glass for magnified icons. The
                    # reservation is the glass and its gap only, so a
                    # maximised window ends at the glass as the page draws
                    # it, never at the room's top.
                    $glass = $seen.Glass
                    $frame = Get-DockWindowFrame
                    Assert ($frame.Top -lt $wantTop) "the dock's window keeps room above the glass ($($wantTop - $frame.Top) px)"
                    if ($reserve) {
                        Assert ($seen.Work -gt $frame.Top) "a maximised window ends at the glass ($($seen.Max.Bottom)), not at the room above it ($($frame.Top))"
                    }
                    # Clicks just outside the glass reach the app, through the shadow.
                    $x = $seen.Win.Left + 4
                    $hit = Get-WindowAtPoint $x ($seen.Win.Top - 4)
                    Assert ($hit -ne $dockHwnd -and $hit -ne (Get-ShadowWindow)) "a click above the dock should reach the app behind it"
                    if (-not $reserve) {
                        $hit = Get-WindowAtPoint $x ($seen.Win.Bottom + 4)
                        Assert ($hit -eq $notepad.MainWindowHandle) "a click in the gap under a floating dock should reach the maximised app"
                    }
                }
            }
        }
    } finally {
        Set-DisplayScale 100
        $back = Set-DisplayResolution $original.Width $original.Height
        Write-Host "Resolution back to $($original.Width)x$($original.Height): result $back"
        Stop-Process -Id $notepad.Id -Force -ErrorAction SilentlyContinue
        Stop-Dock $dock $run.Process
        Remove-Item (Join-Path $script:DataDir 'settings.json') -Force -ErrorAction SilentlyContinue
    }
    Assert-Restored
    $bare.Dispose()
    # Every case first, so one run shows them all.
    Assert ($glassMisses.Count -eq 0) "the glass is drawn from the dock top, against the maximised window, in every case ($($glassMisses -join '; '))"
}
if (-not $Smoke) {
$bands | Format-Table -AutoSize | Out-String | Write-Host
$bandRows = ($bands | ForEach-Object { "| $($_.Scale) | $($_.Size) | $($_.Keep) | $($_.Reserved) | $($_.Gap) | $($_.DockTop) | $($_.GlassTop) | $($_.WindowTop) | $($_.MaximisedBottom) | $(if ($_.Ok) { 'yes' } else { 'NO' }) |" }) -join "`n"
"### Reserved band and dock position (1920 x 1080)`n`n| Scale | Size | Keep windows clear | Reserved px | Gap px | Dock top | Glass top (page) | Window top (room) | Maximised window bottom | As expected |`n|---|---|---|---|---|---|---|---|---|---|`n$bandRows`n" | Out-File -Append -FilePath $env:GITHUB_STEP_SUMMARY
$bands | ConvertTo-Json | Out-File (Join-Path $env:RUNNER_TEMP "bands$Alongside.json")
}

function Test-UninstallWhileRunning([string]$Arguments, [scriptblock]$WhileItRuns = {}) {
    $run = Start-Dock $dock
    & $WhileItRuns
    $uninstaller = Join-Path $installDir 'uninstall.exe'
    # As if "Start with Windows" had been turned on.
    $runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
    # A fresh runner profile may not have the Run key yet; Windows' own
    # Settings creates it the same way when an app first asks to start.
    if (-not (Test-Path $runKey)) { New-Item -Path $runKey -Force | Out-Null }
    Set-ItemProperty -Path $runKey -Name 'Kaleo Dock' -Value 'ci'
    Start-Process -FilePath $uninstaller -ArgumentList $Arguments -Wait
    Wait-Until -TimeoutMs 30000 -What 'app gone' -Condition { $run.Process.HasExited } | Out-Null
    Wait-Until -TimeoutMs 30000 -What 'install folder removed' -Condition { -not (Test-Path $dock) } | Out-Null
    Wait-Until -What 'taskbar visible, auto-hide off' -Condition {
        (Test-TaskbarVisible) -and -not (Get-TaskbarAutoHide)
    } | Out-Null
    Assert (-not (Test-RunOnceArmed)) 'no RunOnce entry left behind'
    Wait-Until -What 'the installer note removed' -Condition { -not (Test-Path 'HKCU:\Software\Kaleo Dock') } | Out-Null
    Assert ($null -eq (Get-Item $runKey).GetValue('Kaleo Dock')) 'no "Start with Windows" entry left behind'
    $wa = Get-WorkArea
    Assert ($wa.Bottom -eq $fullWorkArea.Bottom) "work area restored ($($wa.Bottom))"
}

function Assert-TaskbarStaysOn([int]$Ms) {
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt $Ms) {
        $s = Get-TaskbarStatus $script:Watchdog
        # "restored" is a copy that just gave the taskbar back while its
        # watchdog checks that it held (the trial ending while the dock ran);
        # "present" would mean hidden.
        Assert ($s.primaryTaskbarVisible -eq $true -and $s.journal -in @('missing', 'restored')) "the taskbar should stay, never hidden: $($s | ConvertTo-Json -Compress)"
        Start-Sleep -Milliseconds 250
    }
    Wait-Until -TimeoutMs 15000 -What 'the watchdog verified the restore and removed its journal' -Condition {
        $s = Get-TaskbarStatus $script:Watchdog
        $s.primaryTaskbarVisible -eq $true -and $s.journal -eq 'missing'
    } | Out-Null
}
function Assert-OnlyLicenseWindow([long]$Since) {
    Wait-Until -TimeoutMs 30000 -What 'the trial-over log line' -Condition {
        (Read-LogSince $Since) -match 'the trial is over with no key; the taskbar stays'
    } | Out-Null
    Wait-Until -TimeoutMs 30000 -What 'the license window showing' -Condition {
        $w = Get-LicenseWindow
        $w -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($w)
    } | Out-Null
    Assert-TaskbarStaysOn 3000
    $dockWindow = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock')
    Assert ($dockWindow -eq [IntPtr]::Zero -or -not [KaleoCi.Native]::IsWindowVisible($dockWindow)) 'no dock while the trial is over'
    Write-ScreenShot 'trial-over-license-window'
}

Record 'Trial over with no key: the taskbar stays and only the license window shows' {
    try {
        Write-TrialStart (8 * 86400000)
        $offset = Get-LogLength
        $proc = Start-Process -FilePath $dock -PassThru
        Assert-OnlyLicenseWindow $offset
        Stop-Dock $dock $proc
        Assert-Restored
    } finally {
        Remove-Item (Join-Path $script:DataDir 'license.json') -ErrorAction SilentlyContinue
    }
}

Record 'The trial ends while the dock runs: the taskbar comes back, then the license window' {
    try {
        Write-TrialStart (7 * 86400000 - 25000)
        $run = Start-Dock $dock
        Assert-Hidden
        $offset = Get-LogLength
        Wait-Until -TimeoutMs 60000 -What 'the trial ending' -Condition {
            (Read-LogSince $offset) -match 'license: no usable license \(the trial is over, or the key couldn''t be checked\); the taskbar comes back'
        } | Out-Null
        Wait-Until -TimeoutMs 15000 -What 'the first copy ending' -Condition { $run.Process.HasExited } | Out-Null
        Assert ($run.Process.ExitCode -eq 0) ('the trial ending should quit cleanly, not 0x{0:x8}' -f $run.Process.ExitCode)
        Assert-OnlyLicenseWindow $offset
        $left = @(Get-Process kaleo-dock -ErrorAction SilentlyContinue)
        Assert ($left.Count -eq 1) "one copy should be left, with the license window ($($left.Count))"
        Stop-Dock $dock $left[0]
        Assert-Restored
    } finally {
        Remove-Item (Join-Path $script:DataDir 'license.json') -ErrorAction SilentlyContinue
    }
}

# The new copy is told which copy started it (--after) and waits for that
# one to finish quitting: the license window never shows while the old
# copy is still going, and the taskbar is back from the moment it is gone.
Record 'The trial ends while the dock runs: the old copy is gone before the license window shows' {
    try {
        Write-TrialStart (7 * 86400000 - 25000)
        $run = Start-Dock $dock
        Assert-Hidden
        $offset = Get-LogLength
        Wait-Until -TimeoutMs 60000 -What 'the trial ending' -Condition {
            (Read-LogSince $offset) -match 'license: no usable license \(the trial is over, or the key couldn''t be checked\); the taskbar comes back'
        } | Out-Null
        # Every 50 ms until the license window shows: never while the old
        # copy runs, and the taskbar visible once it has gone.
        $sw = [Diagnostics.Stopwatch]::StartNew()
        $samples = 0
        while ($true) {
            Assert ($sw.ElapsedMilliseconds -lt 45000) 'the license window should show within 45 s of the trial ending'
            $gone = $run.Process.HasExited
            $w = Get-LicenseWindow
            if ($w -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($w)) {
                $run.Process.Refresh()
                Assert ($gone -or $run.Process.HasExited) 'the license window showed while the old copy was still quitting'
                break
            }
            if ($gone) {
                Assert (Test-TaskbarVisible) "the taskbar should be visible once the old copy is gone ($([math]::Round($sw.Elapsed.TotalSeconds, 2)) s after the end)"
                $samples++
            }
            Start-Sleep -Milliseconds 50
        }
        Write-Host "license window after $([math]::Round($sw.Elapsed.TotalSeconds, 2)) s; $samples samples with the old copy gone, the taskbar visible in each"
        Assert ($run.Process.ExitCode -eq 0) ('the old copy should quit cleanly, not 0x{0:x8}' -f $run.Process.ExitCode)
        Assert ((Read-LogSince $offset) -match 'the previous copy (has|had already) quit') 'the new copy should say it waited for the old one'
        Assert-TaskbarStaysOn 3000
        $left = @(Get-Process kaleo-dock -ErrorAction SilentlyContinue)
        Assert ($left.Count -eq 1) "one copy should be left, with the license window ($($left.Count))"
        Assert ($left[0].Id -ne $run.Process.Id) 'the copy left is the new one'
        Stop-Dock $dock $left[0]
        Assert-Restored
    } finally {
        Remove-Item (Join-Path $script:DataDir 'license.json') -ErrorAction SilentlyContinue
    }
}

# A widget's connected account, as Windows Credential Manager holds it
# (docs/decisions.md: "KaleoDock/" names, deleted on uninstall, kept on an
# update). Written the way the app writes one (CredWriteW, generic, local
# machine), not with cmdkey: cmdkey /generic stores the name as
# "LegacyGeneric:target=...", which no app entry ever has. The test secret is
# a fixed dummy; names and secrets are never printed.
Add-Type -Namespace KaleoCi -Name Creds -MemberDefinition @'
[StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
public struct CREDENTIAL {
    public uint Flags; public uint Type; public string TargetName; public string Comment;
    public long LastWritten; public uint CredentialBlobSize; public IntPtr CredentialBlob;
    public uint Persist; public uint AttributeCount; public IntPtr Attributes;
    public string TargetAlias; public string UserName;
}
[DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
public static extern bool CredWriteW(ref CREDENTIAL credential, uint flags);
[DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
public static extern bool CredReadW(string target, uint type, uint flags, out IntPtr credential);
[DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
public static extern bool CredEnumerateW(string filter, uint flags, out uint count, out IntPtr credentials);
[DllImport("advapi32.dll")]
public static extern void CredFree(IntPtr buffer);
'@
$script:TestAccount = 'KaleoDock/ci/account'
function Set-TestAccount {
    $blob = [Text.Encoding]::Unicode.GetBytes('not-a-secret')
    $pin = [Runtime.InteropServices.GCHandle]::Alloc($blob, 'Pinned')
    try {
        $c = New-Object KaleoCi.Creds+CREDENTIAL
        $c.Type = 1 # CRED_TYPE_GENERIC
        $c.TargetName = $script:TestAccount
        $c.UserName = 'ci'
        $c.CredentialBlobSize = $blob.Length
        $c.CredentialBlob = $pin.AddrOfPinnedObject()
        $c.Persist = 2 # CRED_PERSIST_LOCAL_MACHINE
        Assert ([KaleoCi.Creds]::CredWriteW([ref]$c, 0)) "CredWriteW failed ($([Runtime.InteropServices.Marshal]::GetLastWin32Error()))"
    } finally { $pin.Free() }
    # What the uninstaller enumerates must find it.
    $count = 0; $list = [IntPtr]::Zero
    Assert ([KaleoCi.Creds]::CredEnumerateW('KaleoDock/*', 0, [ref]$count, [ref]$list)) 'CredEnumerateW("KaleoDock/*") should find the test account'
    [KaleoCi.Creds]::CredFree($list)
}
function Test-TestAccount {
    $found = [IntPtr]::Zero
    $ok = [KaleoCi.Creds]::CredReadW($script:TestAccount, 1, 0, [ref]$found)
    if ($ok) { [KaleoCi.Creds]::CredFree($found) }
    $ok
}

# Explorer hung when Quit is pressed: a call into Explorer is stuck on the
# dock's Explorer thread (a band request), and the quit's restore must not
# wait behind it. The dock is gone within the 5 s a quit has, and the
# taskbar is back once Explorer answers again.
Add-Type -Namespace KaleoCi -Name Suspend -MemberDefinition @'
[DllImport("ntdll.dll")] public static extern int NtSuspendProcess(System.IntPtr process);
[DllImport("ntdll.dll")] public static extern int NtResumeProcess(System.IntPtr process);
'@
Record 'Explorer hung when Quit is pressed: the dock quits in time, the taskbar comes back' {
    $since = Get-LogLength
    $run = Start-Dock $dock
    $explorers = @()
    try {
        Assert-Hidden
        $null = $run.Process.Handle
        $explorers = @(Get-Process -Name explorer)
        foreach ($e in $explorers) { [void][KaleoCi.Suspend]::NtSuspendProcess($e.Handle) }
        # A band request that Explorer, now hung, never answers.
        Write-DockSettings 'm' $false
        Wait-Until -TimeoutMs 5000 -What 'the dock asking Explorer for its band' -Condition {
            (Read-LogSince $since) -match 'dock settings changed'
        } | Out-Null
        Start-Sleep -Milliseconds 500
        $sw = [Diagnostics.Stopwatch]::StartNew()
        Start-Process -FilePath $dock -ArgumentList '--quit' -NoNewWindow
        Wait-Until -TimeoutMs 8000 -What 'the dock quitting with Explorer hung' -Condition { $run.Process.HasExited } | Out-Null
        $quitMs = $sw.ElapsedMilliseconds
        Write-Host "Quit with Explorer hung: the dock was gone after $quitMs ms (exit code $($run.Process.ExitCode))"
        Assert ($quitMs -le 5000) "the dock should quit within 5 s with Explorer hung ($quitMs ms)"
        Assert ($run.Process.ExitCode -eq 0) ('Quit with Explorer hung ended with 0x{0:x8}, not 0' -f $run.Process.ExitCode)
        $log = Read-LogSince $since
        Assert ($log -match 'put the taskbar back') 'the quit should have asked for the taskbar back'
    } finally {
        foreach ($e in $explorers) { [void][KaleoCi.Suspend]::NtResumeProcess($e.Handle) }
        Write-DockSettings 'm' $true
    }
    Assert-Restored
}

Record 'Uninstall while running restores the taskbar and keeps settings' {
    Set-TestAccount
    Assert (Test-TestAccount) 'the test account should be in Credential Manager'
    # KD-296: the calendar's secret link goes with the accounts, also the copy
    # a save left on its way. The app times and the last songs stay. At its
    # start the dock deletes these two, with no widget here that shows them:
    # once it has, the files the uninstaller finds are written. (With damaged
    # settings from a case above it leaves them for good: no less right.)
    $kept = @{ 'usage.json' = '{"ci":"times"}'; 'played.json' = '{"ci":"songs"}' }
    $links = 'calendar.json', 'calendar.tmp'
    foreach ($name in $kept.Keys) { Set-Content -Path (Join-Path $script:DataDir $name) -Value '{}' -NoNewline }
    Test-UninstallWhileRunning '/S' {
        try {
            Wait-Until -TimeoutMs 10000 -What 'the dock deleting the lists no widget shows' -Condition {
                -not ($kept.Keys | Where-Object { Test-Path (Join-Path $script:DataDir $_) })
            } | Out-Null
        } catch { Write-Host 'The dock left usage.json and played.json where they were' }
        foreach ($name in $kept.Keys) { Set-Content -Path (Join-Path $script:DataDir $name) -Value $kept[$name] -NoNewline }
        foreach ($name in $links) { Set-Content -Path (Join-Path $script:DataDir $name) -Value '{"link":"https://calendar.invalid/made-up.ics"}' -NoNewline }
    }
    foreach ($name in $links + 'calendar.removed') { Assert (-not (Test-Path (Join-Path $script:DataDir $name))) "$name is gone after the uninstall" }
    foreach ($name in $kept.Keys) {
        Assert ((Get-Content (Join-Path $script:DataDir $name) -Raw -ErrorAction SilentlyContinue) -eq $kept[$name]) "$name is kept for a reinstall, as it was"
    }
    Assert (-not (Test-TestAccount)) 'uninstall should delete every KaleoDock/ entry in Credential Manager'
    # What the widgets hold is kept for a reinstall, and is all that is kept of
    # the web profile (license-uninstall.ps1 reinstalls and reads it again).
    $webProfile = Join-Path $script:DataDir 'WebView2'
    $script:leftOver = @()
    try {
        Wait-Until -What 'the logs and the rest of the web profile removed' -Condition {
            $script:leftOver = @(Get-ChildItem $webProfile, (Join-Path $script:DataDir 'logs') -Recurse -File -Force -ErrorAction SilentlyContinue |
                    Where-Object { -not $_.FullName.StartsWith((Join-Path $webProfile 'EBWebView\Default\Local Storage\')) })
            $script:leftOver.Count -eq 0 -and -not (Test-Path (Join-Path $script:DataDir 'logs'))
        } | Out-Null
    } catch {
        throw "$($_.Exception.Message); still there: $(($script:leftOver | Select-Object -First 5 | ForEach-Object FullName) -join ', ')"
    }
    Assert (Test-Path (Join-Path $script:DataDir 'settings.json')) 'settings are kept for a reinstall'
}

# The uninstaller's copy of itself: NSIS 3.11 and later (the build uses
# 3.13) write it as Un.exe, 3.08 as Un_A.exe, in a ~nsu* folder under the
# temp folder. Matched by that path, so the name NSIS picks can't hide it.
function Get-UninstallerCopies {
    # Not compared with the temp folder's own path: a runner's can be the
    # short 8.3 form while a process's path is the long one.
    @(Get-Process -ErrorAction SilentlyContinue | Where-Object {
            $path = $_.Path
            $path -and (Split-Path -Leaf (Split-Path -Parent $path)) -like '~nsu*' -and
            (Split-Path -Leaf $path) -match '^Un(_[A-Z])?\.exe$'
        })
}

# KD-032: uninstalled while Explorer can't answer for 15 s. The restore
# can't see the taskbar meanwhile, so the uninstaller must keep the sign-in
# safety net and the watchdog it runs until it is seen: never take a
# restore still under way for a running dock.
Record 'Uninstall with Explorer frozen for 15 s: the safety net and its program stay until the taskbar is seen' {
    $null = Install-Dock $Installer
    Assert ((Find-InstalledDock) -eq $dock) 'reinstalled in the same place'
    $run = Start-Dock $dock
    Assert-Hidden
    $watchdogExe = Join-Path $installDir 'kaleo-watchdog.exe'
    $tray = [KaleoCi.Native]::FindWindowW('Shell_TrayWnd', [NullString]::Value)
    $explorerPid = 0
    [void][KaleoCi.Freeze]::GetWindowThreadProcessId($tray, [ref]$explorerPid)
    $explorer = [KaleoCi.Freeze]::OpenProcess(0x0800, $false, $explorerPid) # PROCESS_SUSPEND_RESUME
    Assert ($explorer -ne [IntPtr]::Zero) 'could open Explorer to freeze it'
    $gone = @()
    $copies = @()
    $uninstall = $null
    try {
        [void][KaleoCi.Freeze]::NtSuspendProcess($explorer)
        $clock = [Diagnostics.Stopwatch]::StartNew()
        # Not through the shell: Start-Process asks the shell to start it,
        # and on Windows 10's kind of shell that waits for Explorer, which
        # wakes only after this line. The case then never ended (both
        # safety parts of CI run 51508815439 stood here for 49 minutes).
        $start = New-Object Diagnostics.ProcessStartInfo (Join-Path $installDir 'uninstall.exe'), '/S'
        $start.UseShellExecute = $false
        $uninstall = [Diagnostics.Process]::Start($start)
        while ($clock.ElapsedMilliseconds -lt 15000) {
            # uninstall.exe copies itself to the temp folder (Un.exe) and
            # its first process ends at once: the copy is the uninstaller.
            $copies += @(Get-UninstallerCopies | Where-Object { $_.Id -notin $copies.Id })
            if (-not (Test-RunOnceArmed)) { $gone += "safety net at $($clock.ElapsedMilliseconds) ms" }
            if (-not (Test-Path $watchdogExe)) { $gone += "kaleo-watchdog.exe at $($clock.ElapsedMilliseconds) ms" }
            if ($gone.Count) { break }
            Start-Sleep -Milliseconds 250
        }
    } finally {
        [void][KaleoCi.Freeze]::NtResumeProcess($explorer)
        [void][KaleoCi.Freeze]::CloseHandle($explorer)
    }
    Assert ($gone.Count -eq 0) "the uninstaller took the restore for done while the taskbar was not on screen: $($gone -join ', ') gone"
    Assert ($copies.Count -gt 0) 'the uninstaller''s copy (Un.exe or Un_*.exe under the temp folder''s ~nsu*) was never seen running'
    Write-Host "Explorer woke at $($clock.ElapsedMilliseconds) ms; the uninstaller's copy is still running: $(@($copies | Where-Object { -not $_.HasExited }).Count -gt 0)"
    Wait-Until -TimeoutMs 300000 -What 'the uninstaller''s copy ended' -Condition {
        $uninstall.HasExited -and -not ($copies | Where-Object { -not $_.HasExited })
    } | Out-Null
    $look = Wait-TaskbarSeen 10000
    Assert $look.Seen "the taskbar is not on screen after the uninstall: $($look.Said)"
    # Explorer woke while the uninstaller still waited, so it must have seen
    # the taskbar and taken its safety net away itself.
    Assert (-not (Test-RunOnceArmed)) 'the uninstaller ended with Explorer awake but left the safety net'
    Wait-Until -TimeoutMs 30000 -What 'install folder removed' -Condition { -not (Test-Path $dock) } | Out-Null
}

Record 'Uninstall with "Also remove my settings" removes everything' {
    $null = Install-Dock $Installer
    Assert ((Find-InstalledDock) -eq $dock) 'reinstalled in the same place'
    # Installing over an installed copy is an update: accounts are kept.
    Set-TestAccount
    $null = Install-Dock $Installer
    Assert (Test-TestAccount) 'installing over the top should keep KaleoDock/ entries in Credential Manager'
    Test-UninstallWhileRunning '/S /DELETEAPPDATA'
    Assert (-not (Test-TestAccount)) 'uninstall should delete every KaleoDock/ entry in Credential Manager'
    Wait-Until -What 'data folder removed' -Condition { -not (Test-Path $script:DataDir) } | Out-Null
}

$results | Format-Table -AutoSize | Out-String | Write-Host
$table = ($results | ForEach-Object { "| $($_.Test) | $($_.Result) | $($_.Detail) |" }) -join "`n"
$heading = if ($Alongside -and $script:TtbStyling) { "Taskbar safety alongside $Alongside (styling the taskbar)" }
elseif ($Alongside) { "Taskbar safety alongside $Alongside (running, welcome not accepted: not styling the taskbar)" }
elseif ($Smoke) { 'Taskbar smoke test' }
else { 'Taskbar safety' }
"### $heading`n`n| Test | Result | Detail |`n|---|---|---|`n$table`n" | Out-File -Append -FilePath $env:GITHUB_STEP_SUMMARY
$results | ConvertTo-Json | Out-File (Join-Path $env:RUNNER_TEMP "safety$Alongside.json")
if ($Smoke -and $results.Count -ne $smokeTests.Count) { Write-Host "::error::the smoke test ran $($results.Count) of $($smokeTests.Count) tests"; exit 1 }
if ($results | Where-Object Result -ne 'pass') { exit 1 }
