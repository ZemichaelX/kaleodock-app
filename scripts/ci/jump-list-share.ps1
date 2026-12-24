# KD-281: a right-click on an app whose jump list has a file on a network
# share that no longer answers. Windows reads that list, and it can wait on
# the share for as long as it likes; the dock read it on the thread that
# also takes every click, so the menu never opened and the other icons
# stopped answering too.
#
# The stage is a real one: this PC shares a folder and gets a second
# address of its own, a text file is opened through that address (so
# Windows itself puts it in the Recent list of the app that opens .txt),
# and then the address is taken away, so the share stays silent. A twin
# address, set up and taken away the same way and never touched by the
# dock, is asked afterwards to show how long a silent share takes here.
#
# Judged: the menu opens within a second of the right-click, it has its
# own rows, and a click on another app's icon is answered within a second
# while Windows may still be waiting. A case that could not be staged says
# NOT JUDGED and is never counted as passed.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$OutDir
)
. $PSScriptRoot/Kaleo.ps1
. $PSScriptRoot/Win32.ps1
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$script:passed = 0
$script:failed = 0
$script:unjudged = @()
function Pass([string]$What) { Write-Host "  PASS $What"; $script:passed++ }
function Fail([string]$What) { Write-Host "  FAIL $What"; $script:failed++ }
function Skip-Case([string]$What, [string]$Why) { Write-Host "  NOT JUDGED $What`: $Why"; $script:unjudged += $What }
function Check([bool]$Condition, [string]$What) { if ($Condition) { Pass $What } else { Fail $What } }
function Note([string]$What) { Write-Host "  note $What" }

$Uia = [Windows.Automation.AutomationElement]
$Tree = [Windows.Automation.TreeScope]
$IsButton = New-Object Windows.Automation.PropertyCondition($Uia::ControlTypeProperty, [Windows.Automation.ControlType]::Button)

function Get-DockHwnd { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock') }
function Get-DockButtons {
    $hwnd = Get-DockHwnd
    if ($hwnd -eq [IntPtr]::Zero) { return @() }
    return @($Uia::FromHandle($hwnd).FindAll($Tree::Descendants, $IsButton) | Where-Object { $_.Current.Name -ne '' })
}
function Wait-AppButton([string]$Pattern, [int]$TimeoutMs = 15000) {
    $script:found = $null
    try {
        Wait-Until -TimeoutMs $TimeoutMs -What "a dock button like $Pattern" -Condition {
            $script:found = Get-DockButtons | Where-Object { $_.Current.Name -match $Pattern } | Select-Object -First 1
            $null -ne $script:found
        } | Out-Null
    } catch {
        Note "dock buttons now: $((Get-DockButtons | ForEach-Object { $_.Current.Name }) -join ' | ')"
    }
    return $script:found
}
function Get-Centre($Element) {
    $r = $Element.Current.BoundingRectangle
    return [pscustomobject]@{ X = [int]($r.X + $r.Width / 2); Y = [int]($r.Y + $r.Height / 2) }
}
function Close-Menu {
    Send-Click 2 2
    try { Wait-Until -TimeoutMs 3000 -What 'the menu closed' -Condition { -not (Test-MenuShown) } | Out-Null } catch { }
    Move-Pointer 0 0
}
# How long a question to a path takes, in ms, in a process of its own so
# a silent share can't hold this script.
function Measure-Path([string]$Path) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $asked = Start-Job -ScriptBlock { param($p) [IO.Directory]::Exists($p) } -ArgumentList $Path
    [void](Wait-Job $asked -Timeout 60)
    $ms = [int]$clock.ElapsedMilliseconds
    $said = if ($asked.State -eq 'Completed') { "$(Receive-Job $asked)" } else { 'no answer in 60 s' }
    Remove-Job $asked -Force -ErrorAction SilentlyContinue
    return [pscustomobject]@{ Ms = $ms; Said = $said }
}

$Share = 'kaleojump'
$Near = '10.123.45.67'   # the Recent entry goes through this address
$Twin = '10.123.45.68'   # the same share, never asked by the dock

# An address of this PC's own, on the loopback interface, until it is taken
# away again. Windows counts that interface as one that gets its addresses
# by DHCP and refuses to keep one for it ("Inconsistent parameters
# PolicyStore PersistentStore and Dhcp Enabled", the first run), so the
# address goes into the active store only: it is gone with a restart at the
# latest. netsh is the second way, for a Windows whose cmdlet still refuses.
$Loopback = 'Loopback Pseudo-Interface 1'
function Test-OwnAddress([string]$Address) {
    $null -ne (Get-NetIPAddress -IPAddress $Address -ErrorAction SilentlyContinue)
}
function Add-OwnAddress([string]$Address) {
    if (Test-OwnAddress $Address) { return }
    $said = ''
    try {
        New-NetIPAddress -InterfaceAlias $Loopback -IPAddress $Address -PrefixLength 32 -PolicyStore ActiveStore -SkipAsSource $true -ErrorAction Stop | Out-Null
    } catch {
        $said = $_.Exception.Message
        $netsh = (& netsh interface ipv4 add address $Loopback "$Address/32" store=active skipassource=true 2>&1 | Out-String).Trim()
        $said = "$said; netsh: $netsh"
    }
    if (-not (Test-OwnAddress $Address)) { throw "the address $Address could not be added ($said)" }
}
function Remove-OwnAddress([string]$Address) {
    Remove-NetIPAddress -IPAddress $Address -Confirm:$false -ErrorAction SilentlyContinue
    if (Test-OwnAddress $Address) {
        $null = & netsh interface ipv4 delete address $Loopback $Address store=active 2>&1
    }
}
$folder = Join-Path ([IO.Path]::GetTempPath()) 'kaleo-jump-share'
$file = 'Far note.txt'
$dock = $null
$run = $null
$staged = $false
try {
    Start-Process -FilePath $Installer -ArgumentList '/S' -Wait
    $dock = Find-InstalledDock
    Get-Process notepad, charmap -ErrorAction SilentlyContinue | Stop-Process -Force
    $env:KALEO_LOG = 'debug'
    $run = Start-Dock $dock
    Remove-Item Env:\KALEO_LOG -ErrorAction SilentlyContinue
    Start-Sleep -Seconds 2

    Write-Host '== The stage: a text file opened from a share of this PC, by an address of its own'
    try {
        New-Item -ItemType Directory -Force -Path $folder | Out-Null
        Set-Content -Path (Join-Path $folder $file) -Value 'on a share'
        if (-not (Get-SmbShare -Name $Share -ErrorAction SilentlyContinue)) {
            New-SmbShare -Name $Share -Path $folder -FullAccess 'Everyone' -ErrorAction Stop | Out-Null
        }
        foreach ($address in $Near, $Twin) {
            Add-OwnAddress $address
        }
        Wait-Until -TimeoutMs 20000 -What 'the share by its own address' -Condition { Test-Path "\\$Near\$Share\$file" } | Out-Null
        Wait-Until -TimeoutMs 20000 -What 'the share by its twin address' -Condition { Test-Path "\\$Twin\$Share" } | Out-Null
        $staged = $true
        Note "the share answers at \\$Near\$Share and \\$Twin\$Share"
    } catch {
        Skip-Case 'the whole check' "this machine can't share a folder at an address of its own: $($_.Exception.Message)"
    }

    if ($staged) {
        # The document itself is started, as a double-click does: Windows
        # then puts it in the Recent list of the app that opens it.
        Start-Process "\\$Near\$Share\$file"
        $notepad = Wait-AppButton '^Notepad, 1 window'
        if ($null -eq $notepad) {
            Skip-Case 'the whole check' 'the .txt file did not open in Notepad, or Notepad never showed in the dock'
            $staged = $false
        }
    }

    if ($staged) {
        Start-Sleep -Seconds 2
        $icon = Get-Centre $notepad
        $rows = @()
        try { $rows = @(Open-ContextMenu $icon.X $icon.Y) } catch { }
        Note "Notepad's menu while the share answers: $($rows -join ' | ')"
        $listed = @($rows | Where-Object { $_ -match 'Far note' }).Count -gt 0
        Close-Menu
        if (-not $listed) {
            Skip-Case 'the whole check' "Windows did not put the file in Notepad's Recent list, so there is nothing on a share to wait for"
            $staged = $false
        }
    }

    if ($staged) {
        # Another app, to click while Windows may still be waiting.
        Start-Process charmap
        $other = Wait-AppButton '^Character Map, 1 window'
        # Notepad lets the file go, and then the address goes: from here
        # the share is silent.
        Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
        Start-Process notepad
        $notepad = Wait-AppButton '^Notepad, 1 window'
        foreach ($address in $Near, $Twin) { Remove-OwnAddress $address }
        Start-Sleep -Seconds 2
        if ($null -eq $notepad -or $null -eq $other) {
            Skip-Case 'the whole check' 'Notepad or Character Map is not in the dock'
            $staged = $false
        }
    }

    if ($staged) {
        Write-Host "== A right-click on Notepad, whose Recent list has a file on a share that doesn't answer"
        $from = Get-LogLength
        $icon = Get-Centre $notepad
        # The clock starts as the click is sent (Send-Click rests first).
        Send-Click $icon.X $icon.Y $true
        $clock = [Diagnostics.Stopwatch]::StartNew()
        $opened = -1
        while ($clock.ElapsedMilliseconds -le 5000) {
            if (Test-MenuShown) { $opened = [int]$clock.ElapsedMilliseconds; break }
            Start-Sleep -Milliseconds 20
        }
        Check ($opened -ge 0 -and $opened -le 1000) "the menu opens within a second of the right-click$(if ($opened -ge 0) { " (after $opened ms)" } else { ': no menu in 5 s' })"
        $rows = @()
        if ($opened -ge 0) { try { $rows = @(Wait-Menu) } catch { } }
        Note "the menu's rows: $($rows -join ' | ')"
        Check (@($rows | Where-Object { $_ -match 'Close|Unpin from dock|Pin to dock' }).Count -gt 0) "the menu has the app's own rows"
        Close-Menu

        Write-Host '== A click on another icon right after it'
        $charmap = (Get-Process charmap -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne [IntPtr]::Zero } | Select-Object -First 1)
        if ($null -eq $charmap) {
            Skip-Case 'a click on another icon' 'Character Map has no window'
        } elseif ([KaleoCi.Native]::GetForegroundWindow() -eq $charmap.MainWindowHandle) {
            Skip-Case 'a click on another icon' 'Character Map was in front already, so a click would minimise it'
        } else {
            $at = Get-Centre $other
            Send-Click $at.X $at.Y
            $clock = [Diagnostics.Stopwatch]::StartNew()
            $front = -1
            while ($clock.ElapsedMilliseconds -le 5000) {
                if ([KaleoCi.Native]::GetForegroundWindow() -eq $charmap.MainWindowHandle) { $front = [int]$clock.ElapsedMilliseconds; break }
                Start-Sleep -Milliseconds 20
            }
            Check ($front -ge 0 -and $front -le 1000) "a click on Character Map's icon brings it forward within a second$(if ($front -ge 0) { " (after $front ms)" } else { ': not in front after 5 s' })"
        }
        Move-Pointer 0 0

        # What the dock said, and how long a silent share takes here.
        $log = Read-LogSince $from
        $log -split "`n" | Where-Object { $_ -match "apps: menu|the menu's jump list|opens without its jump list" } | ForEach-Object { Write-Host "    log | $($_.Trim())" }
        $without = [regex]::Matches($log, 'opens without its jump list').Count
        Note "the menu opened without its jump list $without time(s) in this case"
        Check (-not ($log -match 'Far note')) "the dock's log does not name the file"
        $twin = Measure-Path "\\$Twin\$Share"
        Note "the twin of the share, asked by this script: '$($twin.Said)' after $($twin.Ms) ms"
        if ($twin.Ms -lt 1500 -and $without -eq 0) {
            Skip-Case 'a share that does not answer' "the share's twin answered after $($twin.Ms) ms: on this machine a share whose address is gone fails at once, so nothing made Windows wait"
        }
    }
} catch {
    Fail $_.Exception.Message
} finally {
    Get-Process notepad, charmap -ErrorAction SilentlyContinue | Stop-Process -Force
    foreach ($address in $Near, $Twin) { Remove-OwnAddress $address }
    Remove-SmbShare -Name $Share -Force -ErrorAction SilentlyContinue
    Remove-Item $folder -Recurse -Force -ErrorAction SilentlyContinue
    # The Recent entry this made is not left behind.
    $recent = [Environment]::GetFolderPath('Recent')
    if ($recent) { Get-ChildItem $recent -Filter 'Far note*.lnk' -ErrorAction SilentlyContinue | Remove-Item -Force -ErrorAction SilentlyContinue }
    if ($run) { try { Stop-Dock $dock $run.Process } catch { Fail "quit: $($_.Exception.Message)" } }
    Check (Test-TaskbarVisible) 'the taskbar is back after quitting'
}

Write-Host "Jump list on a silent share: $script:passed check(s) passed, $script:failed failed, $($script:unjudged.Count) judged nothing$(if ($script:unjudged.Count) { ": $($script:unjudged -join '; ')" })"
if ($script:failed -gt 0) { throw "$script:failed jump list check(s) failed" }
if ($script:unjudged.Count -gt 0) { throw "$($script:unjudged.Count) jump list case(s) could not be judged: not a pass" }
