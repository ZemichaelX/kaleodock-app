# The license path against a stand-in for the site (KD-017, KD-035 to
# KD-043): a paid key is never lost, never taken for "the trial ended", and
# never makes the app ask the site or restart without a pause. Runs the
# bench build, told to trust the stand-in's test key and to ask it, not
# kaleodock.com. The stand-in sends the site's Date with every reply.
#
# Each case starts from its own license.json; most are a paid key 31 days
# offline with the trial long over. What the build before these fixes
# (8aeb0f3) does in each:
#    1. the site answers: the dock starts, the new token is kept. Passes
#    2. offline, then online: starts by itself. Passes
#    3. not_activated by support: the key goes and the window asks for it
#       (KD-040). Fails: it activates again by itself
#   3b. not_activated alone, as after another Windows account of this PC
#       uninstalled (KD-161): the dock runs on and the spot is taken back.
#       The build before that fix fails: the key goes, the dock ends
#   3c. the same with every spot taken: the window says so. Fails as 3b
#    4. revoked: the key is off and stays here without its token, the window
#       says so and not that it was refunded, and the dock comes back by
#       itself once the site has turned the key on again. A new start doesn't
#       ask again the same day. Fails: the key is forgotten, "refunded"
#    5. the PC's clock 60 days ahead (KD-035). Fails: asks without a pause
#    6. the clock 5 hours ahead, then put right (KD-042). Fails: the next
#       try waits 5 hours
#    7. 503. Passes: the pause was already there for a refusal
#    8. device_limit (KD-039). Fails: "Connect once", no key field
#    9. license.json cut in half (KD-037). Fails: a new trial, no key
#   10. unreadable for one start (KD-037). Fails: written over
#   11. a save that fails (KD-036). Fails: restarts without end
#   12. an offline reinstall (KD-038). Can't fail: 8aeb0f3 has no uninstall
#       marker; the bug was in the uninstall change it is merged with
#   13. the token runs out while the dock runs, offline. Passes: KD-017
# Two more for files that stay unreadable (KD-060), as after a Windows
# password reset by an administrator. The build before (55762101) fails both:
#   14. the window asks for the key at every start; a typed key writes both
#       files anew. Fails: day 1 of a trial, and no window
#   15. the trial in memory ends after 7 days, with the window and not the
#       dock in the new copy. Fails: it runs on
# And a site that has lost the key (KD-137). The build before takes the key
# off the PC at the first such answer and says that the 7 days are up:
#   16. a paid PC, a token that is still good: the dock stays. Fails
#   17. the token has run out: the window can't confirm the key, sells
#       nothing, and the dock starts by itself once the site is right. Fails
param(
    [Parameter(Mandatory)] [string]$BenchDir,
    [Parameter(Mandatory)] [string]$Server,
    [Parameter(Mandatory)] [string]$OutDir
)
. (Join-Path $PSScriptRoot 'Kaleo.ps1')
. (Join-Path $PSScriptRoot 'Win32.ps1')
Add-Type -AssemblyName System.Drawing, System.Windows.Forms, UIAutomationClient, UIAutomationTypes
New-Item -ItemType Directory -Force $OutDir | Out-Null
$exe = Join-Path $BenchDir 'kaleo-dock-bench.exe'
$port = 48123
$answers = Join-Path $OutDir 'answer.txt'
$serverLog = Join-Path $OutDir 'server.log'
$license = Join-Path $script:DataDir 'license.json'
$copy = Join-Path $script:DataDir 'license.copy.json'
$guid = (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Cryptography').MachineGuid

$env:KALEO_BENCH_LICENSE_PUBLIC_KEY = (& $Server public-key).Trim()
$env:KALEO_BENCH_LICENSE_API = "http://127.0.0.1:$port/api/license/"

# The screen check from the safety job, when this branch has it.
$seenSource = Join-Path $PSScriptRoot 'TaskbarSeen.cs'
$seenExe = Join-Path $OutDir 'taskbar-seen.exe'
if (Test-Path $seenSource) {
    & (Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe') /nologo /target:exe "/out:$seenExe" $seenSource | Out-Host
}
function Assert-TaskbarSeen([string]$When) {
    if (-not (Test-Path $seenExe)) { Write-Host "taskbar-seen not built here; skipped ($When)"; return }
    $said = ''
    $clock = [Diagnostics.Stopwatch]::StartNew()
    do {
        $said = & $seenExe
        if ($LASTEXITCODE -eq 0) { Write-Host "taskbar $When : $said"; return }
        Start-Sleep -Milliseconds 250
    } while ($clock.ElapsedMilliseconds -lt 10000)
    throw "the taskbar is not on screen $When : $said"
}

$script:serverProc = $null
function Start-Site([string]$Answer) {
    Set-Content -Path $answers -Value $Answer -NoNewline
    if ($script:serverProc -and -not $script:serverProc.HasExited) { return }
    $script:serverProc = Start-Process -FilePath $Server -ArgumentList 'serve', $port, $answers `
        -RedirectStandardOutput $serverLog -RedirectStandardError (Join-Path $OutDir 'server.err') -PassThru -NoNewWindow
    Wait-Until -TimeoutMs 10000 -What 'the stand-in listening' -Condition {
        (Test-Path $serverLog) -and ((Get-Content $serverLog -Raw) -match 'listening')
    } | Out-Null
}
function Stop-Site {
    if ($script:serverProc -and -not $script:serverProc.HasExited) { Stop-Process -Id $script:serverProc.Id -Force }
    $script:serverProc = $null
}
function Get-SiteLog { if (Test-Path $serverLog) { Get-Content $serverLog -Raw } else { '' } }

function Get-Docks { @(Get-Process -Name 'kaleo-dock-bench' -ErrorAction SilentlyContinue) }
function Stop-All {
    if ((Get-Docks).Count -gt 0) {
        Start-Process -FilePath $exe -ArgumentList '--quit' -Wait -NoNewWindow
        try { Wait-Until -TimeoutMs 15000 -What 'every copy quit' -Condition { (Get-Docks).Count -eq 0 } | Out-Null }
        catch { Get-Docks | Stop-Process -Force }
    }
}
# license.json as `license_server state` writes it: a paid key 31 days
# offline unless $Options say otherwise.
function Write-State([string[]]$Options = @()) {
    Stop-All
    Remove-Item $license, $copy -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Force $script:DataDir | Out-Null
    & $Server state $guid $license @Options
    if ($LASTEXITCODE -ne 0) { throw 'license.json was not written' }
}
function Start-Bench {
    $script:offset = Get-LogLength
    Start-Process -FilePath $exe | Out-Null
}
function Get-Since { Read-LogSince $script:offset }
function Wait-Log([string]$Pattern, [int]$Seconds, [string]$What) {
    Wait-Until -TimeoutMs ($Seconds * 1000) -What $What -Condition { (Get-Since) -match $Pattern } | Out-Null
}
function Wait-Dock([int]$Seconds, [string]$What) { Wait-Log 'dock_visible_ms=' $Seconds $What }
function Get-Asked { @((Get-SiteLog) -split "`n" | Where-Object { $_ -match '^\w+ \w+' }) }

# The two lines the app logs when the dock starts after a key is checked
# or activated (license.rs). Not the first line of a gated start, "the
# site checks the key, then the dock starts", which says what will come.
$script:DockStarts = 'license: (the site confirmed the key|activated); the dock starts\r?\n'
function Get-Restarts([string]$Log) { [regex]::Matches($Log, $script:DockStarts).Count }

# Over 12 s the site is asked once (a second try is 30 s later), and no
# new copy of the app starts.
function Assert-Quiet {
    Start-Sleep -Seconds 12
    $asked = (Get-Asked).Count
    if ($asked -gt 2) { throw "the site was asked $asked times in 12 s" }
    $restarts = Get-Restarts (Get-Since)
    if ($restarts -gt 0) { throw "$restarts restarts in 12 s" }
    Write-Host "quiet for 12 s: asked $asked time(s), no restart"
}

# What the license window shows, read as a screen reader reads it.
function Assert-WindowSays([string]$Text) {
    $named = New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::NameProperty, $Text)
    Wait-Until -TimeoutMs 15000 -What "the license window saying: $Text" -Condition {
        $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock license')
        if ($hwnd -eq [IntPtr]::Zero -or -not [KaleoCi.Native]::IsWindowVisible($hwnd)) { return $false }
        $null -ne [Windows.Automation.AutomationElement]::FromHandle($hwnd).FindFirst([Windows.Automation.TreeScope]::Descendants, $named)
    } | Out-Null
    Write-Host "the window says: $Text"
}
function Assert-WindowSaysNot([string]$Text) {
    $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock license')
    if ($hwnd -eq [IntPtr]::Zero) { throw 'no license window' }
    $named = New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::NameProperty, $Text)
    $found = [Windows.Automation.AutomationElement]::FromHandle($hwnd).FindFirst([Windows.Automation.TreeScope]::Descendants, $named)
    if ($null -ne $found) { throw "the license window says: $Text" }
}
$q = [char]0x2019 # the page's apostrophe

# Whether everyone's right to read a file is taken away. It can still be
# replaced, as a file that is only unreadable for a moment can.
function Set-Readable([string[]]$Files, [bool]$Readable) {
    foreach ($file in $Files) {
        if ($Readable) { icacls $file /remove:d '*S-1-1-0' | Out-Null } else { icacls $file /deny '*S-1-1-0:(RD)' | Out-Null }
        if ($LASTEXITCODE -ne 0) { throw "icacls failed on $(Split-Path $file -Leaf)" }
    }
}
function Get-StateFiles { @($license, $copy | Where-Object { Test-Path $_ }) }

function Assert-NeverEnded {
    $log = Get-Since
    if ($log -match 'trial is over') { throw "the saved key was taken for the trial's end" }
}

$results = New-Object System.Collections.ArrayList
function Invoke-Case([string]$Name, [scriptblock]$Body) {
    Write-Host "== $Name"
    try {
        & $Body
        [void]$results.Add([pscustomobject]@{ Case = $Name; Result = 'PASS'; Detail = '' })
    } catch {
        [void]$results.Add([pscustomobject]@{ Case = $Name; Result = 'FAIL'; Detail = "$_" })
        Write-Host "::error::FAIL $Name : $_"
        Write-Host '-- app log since the case began --'
        Write-Host (Get-Since)
    } finally {
        Stop-All
        Stop-Site
        Write-Host '-- site requests --'
        Write-Host (Get-SiteLog)
        Remove-Item $serverLog -ErrorAction SilentlyContinue
        Assert-TaskbarSeen 'after the case'
    }
}

Invoke-Case '1. The site answers: the dock starts by itself, and the new token is kept' {
    Write-State
    Start-Site 'token'
    Start-Bench
    Wait-Until -TimeoutMs 45000 -What 'the dock started after the key checked out' -Condition { (Get-Since) -match 'dock_visible_ms=' } | Out-Null
    $log = Get-Since
    if ($log -notmatch "token can't be used") { throw 'the expired token was not noticed' }
    if ($log -notmatch 'site confirmed the key') { throw 'the dock started without the key being confirmed' }
    if ((Get-SiteLog) -notmatch 'validate token') { throw 'the site was not asked' }
    Assert-NeverEnded
    Stop-All
    Stop-Site
    Start-Bench
    Wait-Until -TimeoutMs 30000 -What 'the dock started on the kept token, the site gone' -Condition { (Get-Since) -match 'dock_visible_ms=' } | Out-Null
    if ((Get-Since) -match "token can't be used") { throw 'the new token was not kept' }
}

Invoke-Case '2. Offline: the dock stays off, the taskbar stays, and the dock starts once the site answers' {
    Write-State
    Start-Bench
    Wait-Until -TimeoutMs 30000 -What 'the expired token noticed' -Condition { (Get-Since) -match "token can't be used" } | Out-Null
    Start-Sleep -Seconds 8
    if ((Get-Since) -match 'dock_visible_ms=') { throw 'the dock started with no license confirmed' }
    Assert-TaskbarSeen 'while the key waits for the site'
    Assert-NeverEnded
    if (-not (Test-Path $license)) { throw 'the key was dropped while offline' }
    Start-Site 'token'
    Wait-Until -TimeoutMs 60000 -What 'the dock started once the site answered' -Condition { (Get-Since) -match 'dock_visible_ms=' } | Out-Null
    Assert-NeverEnded
}

Invoke-Case '3. Support took this PC off the key: the key goes, and only typing it brings it back' {
    Write-State
    # `support`: an activation would work, so it must not be tried.
    Start-Site 'support'
    Start-Bench
    Wait-Log 'support took this PC off the key' 30 'the key forgotten'
    Start-Sleep -Seconds 3
    if ((Get-Since) -match 'dock_visible_ms=') { throw 'the dock started with no key' }
    if ((Get-SiteLog) -match 'activate ') { throw "the key was activated again by itself: $(Get-SiteLog)" }
    Assert-WindowSays 'This PC was taken off your license'
    Assert-WindowSays 'Enter your license key to use Kaleo Dock here again.'
    Assert-WindowSaysNot 'Buy a license'
    Assert-TaskbarSeen 'after the key went'
}

Invoke-Case '3b. Another Windows account released this PC: the dock runs on and takes a spot again by itself' {
    # Licensed, and its daily check is due.
    Write-State 'token=1728000', "checked=$(25 * 3600)"
    Start-Site 'reactivate'
    Start-Bench
    Wait-Dock 30 'the dock started, licensed'
    Wait-Log 'it has one again' 60 'the spot taken back'
    Start-Sleep -Seconds 5
    if ((Get-Since) -match 'the taskbar comes back') { throw 'the dock went off' }
    if ((Get-SiteLog) -notmatch 'validate not_activated[\s\S]*activate token') { throw "not checked first, then activated: $(Get-SiteLog)" }
    Assert-NeverEnded
}

Invoke-Case '3c. The same with every spot taken: the window says so, the key stays, and a free spot brings the dock back' {
    Write-State 'token=1728000', "checked=$(25 * 3600)"
    Start-Site 'full'
    Start-Bench
    # Its daily check is due, and here the refusal can come before the dock
    # has drawn once: then the dock was never on screen, only licensed.
    Wait-Log 'license: active on this PC' 30 'the start, licensed'
    Wait-Log 'other PCs have every spot' 60 'the refusal'
    Assert-WindowSays 'Your key is on 3 other PCs'
    Assert-WindowSays 'Try again'
    Assert-WindowSaysNot 'Buy a license'
    Assert-TaskbarSeen 'with no spot left'
    # The copy that ran says one thing for both ("the trial is over, or the
    # key couldn't be checked") as it goes. The new copy says which: with the
    # key still here it waits for the site, without it the trial is over.
    Wait-Log "the saved key's token can't be used; the site checks the key" 30 'the key still here in the new copy'
    if ((Get-Since) -match 'the trial is over with no key') { throw "the saved key was taken for the trial's end" }
    $script:offset = Get-LogLength
    Start-Site 'reactivate'
    Wait-Dock 60 'the dock back once a spot was free'
}

Invoke-Case '4. Turned off: the dock stays off and the key stays here, then the dock comes back by itself' {
    Write-State
    Start-Site 'revoked'
    Start-Bench
    Wait-Until -TimeoutMs 30000 -What 'the key turned off' -Condition { (Get-Since) -match 'turned the key off' } | Out-Null
    Start-Sleep -Seconds 3
    if ((Get-Since) -match 'dock_visible_ms=') { throw 'the dock started on a revoked key' }
    Assert-WindowSays 'This key is no longer active'
    Assert-WindowSays 'support@kaleodock.com'
    Assert-WindowSaysNot 'Your license was refunded'
    Assert-WindowSaysNot 'Buy a license'
    Assert-TaskbarSeen 'after the key was turned off'
    # The same day, a new start says it without asking.
    Stop-All
    $asked = (Get-Asked).Count
    Start-Bench
    Assert-WindowSays 'This key is no longer active'
    Start-Sleep -Seconds 5
    if ((Get-Asked).Count -ne $asked) { throw "a new start asked again: $(Get-SiteLog)" }
    if ((Get-Since) -match 'dock_visible_ms=') { throw 'the dock started on a key that is off' }
    # The dispute is won, and it is the next day.
    Write-State 'token=none', 'off=yes', "checked=$(25 * 3600)"
    Start-Site 'token'
    Start-Bench
    Wait-Dock 45 'the dock started once the key was on again'
    if ((Get-Since) -notmatch 'turned the key on again') { throw 'the key was not turned on again' }
    if ((Get-SiteLog) -match 'activate ') { throw "the key was activated anew: $(Get-SiteLog)" }
    Assert-NeverEnded
}

Invoke-Case '4b. Refunded: only the sites own word for it says so' {
    Write-State
    Start-Site 'refunded'
    Start-Bench
    Wait-Log 'turned the key off' 30 'the key turned off'
    Assert-WindowSays 'Your license was refunded'
    Assert-WindowSaysNot 'Buy a license'
    if ((Get-Since) -match 'dock_visible_ms=') { throw 'the dock started on a refunded key' }
    Assert-TaskbarSeen 'after the refund'
}

Invoke-Case '5. The clock 60 days ahead: one ask in 30 s, the window says the clock is wrong, then it starts by itself' {
    Write-State
    # The site 60 days behind this PC is this PC 60 days ahead of it,
    # without moving the runner's own clock that far.
    Start-Site 'token -5184000'
    Start-Bench
    Wait-Log 'clock is wrong' 30 'the wrong clock noticed'
    Assert-Quiet
    Assert-WindowSays "This PC${q}s clock is wrong"
    Assert-WindowSays 'Set the date and time, then Kaleo Dock starts by itself.'
    Assert-NeverEnded
    Start-Site 'token'
    Wait-Dock 45 'the dock started once the clocks agree'
}

Invoke-Case '6. The clock 5 hours ahead, then put right: the next try is 30 s away, not 5 hours' {
    Write-State
    $time = Get-Service w32time -ErrorAction SilentlyContinue
    $ran = $time -and $time.Status -eq 'Running'
    if ($ran) { Stop-Service w32time -Force }
    $ahead = $false
    try {
        Set-Date -Adjust ([TimeSpan]::FromHours(5)) | Out-Null
        $ahead = $true
        Start-Bench
        Wait-Log "the site wasn't reached" 30 'the first try, with no site'
        Set-Date -Adjust ([TimeSpan]::FromHours(-5)) | Out-Null
        $ahead = $false
        Start-Site 'token'
        Wait-Dock 45 'the dock started after the clock was put right'
    } finally {
        if ($ahead) { Set-Date -Adjust ([TimeSpan]::FromHours(-5)) | Out-Null }
        if ($ran) { Start-Service w32time }
    }
}

Invoke-Case '7. The site is down (503): one ask in 30 s, the key stays, then it starts by itself' {
    Write-State
    Start-Site 'unavailable'
    Start-Bench
    Wait-Log "didn't confirm the key" 30 'the first answer'
    Assert-Quiet
    Assert-WindowSays 'Checking your license'
    Assert-NeverEnded
    Start-Site 'token'
    Wait-Dock 45 'the dock started once the site was back'
}

Invoke-Case '8. Reinstalled, and other PCs have every spot: the window says so, with the key field and Try again' {
    Write-State 'token=none', 'uninstalled=yes'
    Start-Site 'full'
    Start-Bench
    Wait-Log "didn't confirm the key" 30 'the refusal'
    Assert-Quiet
    Assert-WindowSays 'Your key is on 3 other PCs'
    Assert-WindowSays 'License key'
    Assert-WindowSays 'Try again'
    Assert-NeverEnded
    Start-Site 'token'
    Wait-Dock 45 'the dock started once a spot was free'
}

Invoke-Case '9. license.json cut in half: the second copy has the key' {
    Write-State 'token=1728000', 'checked=5'
    Start-Bench
    Wait-Dock 30 'the dock started, licensed'
    Stop-All
    $bytes = [IO.File]::ReadAllBytes($license)
    [IO.File]::WriteAllBytes($license, $bytes[0..([int]($bytes.Length / 2))])
    Start-Bench
    Wait-Dock 30 'the dock started again'
    if ((Get-Since) -notmatch 'active on this PC') { throw 'the half file was taken for a new install' }
}

Invoke-Case '10. The files unreadable for one start: nothing is written over them, and the next start is licensed' {
    Write-State 'token=1728000', 'checked=5'
    Start-Bench
    Wait-Dock 30 'the dock started, licensed'
    Stop-All
    $files = Get-StateFiles
    $before = ($files | ForEach-Object { (Get-FileHash $_).Hash }) -join ' '
    Set-Readable $files $false
    try {
        Start-Bench
        Wait-Dock 40 'the dock started without its files'
        Assert-WindowSays "Kaleo Dock can${q}t read your license on this PC"
        Start-Sleep -Seconds 5
        Stop-All
    } finally { Set-Readable $files $true }
    $after = ($files | ForEach-Object { (Get-FileHash $_).Hash }) -join ' '
    if ($before -ne $after) { throw 'the good files were written over' }
    Start-Bench
    Wait-Dock 30 'the dock started with its files back'
    if ((Get-Since) -notmatch 'active on this PC') { throw 'the key is gone' }
}

Invoke-Case '11. A save that fails: no restart until it works, and the site is asked once' {
    Write-State
    Start-Site 'token'
    # Open without letting others replace it: readable, not writable.
    $held = [IO.File]::Open($license, 'Open', 'Read', 'Read')
    try {
        Start-Bench
        Wait-Log 'not saved' 30 'the failed save'
        Assert-Quiet
        Assert-WindowSays "Kaleo Dock can${q}t save your license"
        Assert-WindowSays "Check that the disk isn${q}t full."
        $asked = (Get-Asked).Count
    } finally { $held.Dispose() }
    Wait-Dock 45 'the dock started once the license was saved'
    if ((Get-Asked).Count -ne $asked) { throw 'the site was asked again for a save that failed' }
}

Invoke-Case '12. Reinstalled offline: a key to check, never the end of the trial' {
    Write-State 'token=none', 'uninstalled=yes'
    Start-Bench
    Wait-Log "token can't be used" 40 'the saved key waiting for the site'
    Assert-NeverEnded
    Assert-WindowSays 'Connect once to check your license'
    Start-Site 'reactivate'
    Wait-Dock 45 'the dock started once the site answered'
    if ((Get-SiteLog) -notmatch 'activate token') { throw 'the spot was not taken back' }
}

Invoke-Case '13. The token runs out while the dock runs, offline: the taskbar comes back, then the dock' {
    Write-State 'token=40', 'checked=5'
    Start-Bench
    Wait-Dock 30 'the dock started, licensed'
    Wait-Log 'the taskbar comes back' 60 'the token running out'
    $script:offset = Get-LogLength
    Wait-Log "token can't be used" 30 'the new copy with the license window'
    Assert-TaskbarSeen 'after the token ran out'
    Assert-WindowSays 'Connect once to check your license'
    Start-Site 'token'
    Wait-Dock 45 'the dock back once the site answered'
}

# Both files as Windows leaves them when it can't unseal them any more:
# there, and nothing to be had from them.
function Break-StateFiles {
    foreach ($file in $license, $copy) { [IO.File]::WriteAllBytes($file, [byte[]](1..200)) }
}

Invoke-Case '14. Both files unreadable for good: every start asks for the key, and a typed key writes both anew' {
    Write-State 'token=1728000', 'checked=5'
    Break-StateFiles
    $before = (Get-FileHash $license).Hash + (Get-FileHash $copy).Hash
    foreach ($start in 1, 2) {
        Start-Bench
        Wait-Dock 40 "start $start without a license to read"
        Assert-WindowSays "Kaleo Dock can${q}t read your license on this PC"
        Assert-WindowSays 'Enter your license key to save it again.'
        # A license that can't be read may well be paid for: nothing is sold.
        Assert-WindowSays 'Contact support'
        Assert-WindowSaysNot 'Buy a license'
        if ($start -eq 1) { Stop-All }
    }
    if ($before -ne (Get-FileHash $license).Hash + (Get-FileHash $copy).Hash) { throw 'the files were written over before a key was typed' }
    Start-Site 'token'
    # The window opened with the cursor in the key field.
    Wait-Until -TimeoutMs 5000 -What 'the cursor in the key field' -Condition {
        $focus = [Windows.Automation.AutomationElement]::FocusedElement
        $null -ne $focus -and $focus.Current.Name -eq 'License key' -and $focus.Current.ControlType -eq [Windows.Automation.ControlType]::Edit
    } | Out-Null
    [Windows.Forms.SendKeys]::SendWait('KD7Q4M2XRT9HCPMW3B{ENTER}')
    Wait-Log 'activated on this PC' 30 'the typed key activated'
    Stop-All
    Stop-Site
    # Either file alone has the key now.
    foreach ($file in $license, $copy) {
        $kept = [IO.File]::ReadAllBytes($file)
        [IO.File]::WriteAllBytes($file, [byte[]](1..200))
        Start-Bench
        Wait-Dock 40 "the dock started without $(Split-Path $file -Leaf)"
        if ((Get-Since) -notmatch 'active on this PC') { throw "the typed key isn't in the other file than $(Split-Path $file -Leaf)" }
        Stop-All
        [IO.File]::WriteAllBytes($file, $kept)
    }
}

Invoke-Case '15. The trial in memory ends after 7 days: the taskbar comes back and stays, and the window asks for the key' {
    Write-State 'token=1728000', 'checked=5'
    Break-StateFiles
    $time = Get-Service w32time -ErrorAction SilentlyContinue
    $ran = $time -and $time.Status -eq 'Running'
    if ($ran) { Stop-Service w32time -Force }
    $ahead = $false
    $week = [TimeSpan]::FromMinutes(7 * 24 * 60 + 1)
    try {
        Start-Bench
        Wait-Dock 40 'the dock started without a license to read'
        Set-Date -Adjust $week | Out-Null
        $ahead = $true
        # With files to try again, the app looks at the time every minute.
        Wait-Log 'the taskbar comes back' 100 'the end of the 7 days'
        $script:offset = Get-LogLength
        Wait-Log 'the trial is over with no key' 40 'the new copy, told so'
        Start-Sleep -Seconds 5
        if ((Get-Since) -match 'dock_visible_ms=') { throw 'the dock started again on a new trial' }
        Assert-TaskbarSeen 'after the 7 days'
        Assert-WindowSays "Kaleo Dock can${q}t read your license on this PC"
    } finally {
        if ($ahead) { Set-Date -Adjust $week.Negate() | Out-Null }
        if ($ran) { Start-Service w32time }
    }
}

Invoke-Case '16. The site has lost the key, and the token is still good: the dock stays, and so does the key' {
    Write-State 'token=1728000', 'checked=172800'
    Start-Site 'invalid_key'
    Start-Bench
    Wait-Dock 40 'the dock started, licensed'
    Wait-Log "didn't confirm the key" 60 'the wrong answer to the daily check'
    Start-Sleep -Seconds 10
    if ((Get-Docks).Count -eq 0) { throw 'the dock went off' }
    if ((Get-Since) -match 'taskbar comes back') { throw 'one wrong answer ended the license' }
    Stop-All
    $script:offset = Get-LogLength
    Start-Bench
    Wait-Dock 40 'the dock started again'
    if ((Get-Since) -notmatch 'active on this PC') { throw 'the key is gone' }
}

Invoke-Case '17. The site has lost the key, and the token ran out: the window says so, sells nothing, and the dock comes back by itself' {
    Write-State
    Start-Site 'invalid_key'
    Start-Bench
    Wait-Log "didn't confirm the key" 30 'the wrong answer'
    Assert-Quiet
    Assert-WindowSays "We couldn${q}t confirm your key"
    Assert-WindowSays 'Try again'
    Assert-WindowSaysNot 'Buy a license'
    Assert-WindowSaysNot 'Your 7 days are up'
    Assert-NeverEnded
    Assert-TaskbarSeen 'while the key waits for the site'
    Start-Site 'token'
    Wait-Dock 45 'the dock started once the site knew the key again'
}

Remove-Item Env:\KALEO_BENCH_LICENSE_PUBLIC_KEY, Env:\KALEO_BENCH_LICENSE_API -ErrorAction SilentlyContinue
$table = ($results | ForEach-Object { "| $($_.Case) | $($_.Result) | $($_.Detail) |" }) -join "`n"
"### License path (stand-in site)`n`n| Case | Result | Detail |`n|---|---|---|`n$table`n" | Out-File -Append $env:GITHUB_STEP_SUMMARY
$results | Format-Table -AutoSize | Out-Host
if (@($results | Where-Object Result -ne 'PASS').Count -gt 0) { exit 1 }
