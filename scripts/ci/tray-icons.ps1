# Other apps' tray icons, mirrored in the dock (docs/tray-research.md,
# option b), on a real Windows desktop. A test app adds a tray icon; the
# script turns it on in Windows the way a person does in Settings > Taskbar
# > Other system tray icons (IsPromoted on the icon's record, put back
# after), then checks that the dock shows it with a picture and its
# tooltip as its name, forwards a left and a right click to the app,
# follows a tooltip change, hides it in Kaleo's own Hidden icons flyout
# with a real drag (onto the chevron, then into the flyout), finds it
# there again after Explorer restarts, drags it back onto the dock, drops
# it when the app ends, and puts the taskbar back on quit. Logs the
# dock's memory with the icon showing. Screenshots go to $OutDir and into
# the log as KALEO_SHOT lines.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$OutDir
)
. $PSScriptRoot/Kaleo.ps1
. $PSScriptRoot/Win32.ps1
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$script:failures = 0
$script:oks = 0
$script:unjudged = 0
function Assert([bool]$Condition, [string]$What) {
    if ($Condition) { Write-Host "  ok   $What"; $script:oks++ } else { Write-Host "  FAIL $What"; $script:failures++ }
}
# A check that could not be judged here is no pass: it is counted, and the
# last line says how many there were.
function Skip-Check([string]$What) {
    Write-Host "  NOT JUDGED: $What"
    $script:unjudged++
}

$Uia = [Windows.Automation.AutomationElement]
$Tree = [Windows.Automation.TreeScope]
$Tip = 'Kaleo test icon'
$Renamed = 'Kaleo test icon renamed'
$appLog = Join-Path $OutDir 'tray-test-app.log'
$settingsKey = 'HKCU:\Control Panel\NotifyIconSettings'

function Get-DockHwnd { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock') }

function Find-DockButton([string]$Name) {
    $hwnd = Get-DockHwnd
    if ($hwnd -eq [IntPtr]::Zero) { return $null }
    $condition = New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, $Name)
    return $Uia::FromHandle($hwnd).FindFirst($Tree::Descendants, $condition)
}

function Wait-DockButton([string]$Name, [string]$What, [int]$TimeoutMs = 15000) {
    $script:button = $null
    try {
        Wait-Until -TimeoutMs $TimeoutMs -What $What -Condition {
            $script:button = Find-DockButton $Name
            $null -ne $script:button
        } | Out-Null
    } catch { Write-Host "  ($($_.Exception.Message))" }
    return $script:button
}

# The names of the dock's mirrored icons, to say what it shows when a
# check misses (the test icon's tooltips only, nothing of the user's).
function Get-MirrorNames {
    $hwnd = Get-DockHwnd
    if ($hwnd -eq [IntPtr]::Zero) { return 'no dock' }
    $condition = New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, "Other apps' icons")
    $group = $Uia::FromHandle($hwnd).FindFirst($Tree::Descendants, $condition)
    if ($null -eq $group) { return 'none' }
    $buttons = $group.FindAll($Tree::Children, [Windows.Automation.Condition]::TrueCondition)
    # Characters outside plain ASCII as \uXXXX, so hidden ones show.
    return (@($buttons | ForEach-Object {
        $shown = -join ($_.Current.Name.ToCharArray() | ForEach-Object {
            if ([int]$_ -lt 0x20 -or [int]$_ -gt 0x7e) { '\u{0:x4}' -f [int]$_ } else { [string]$_ }
        })
        "'$shown'"
    }) -join ', ')
}

# A mirrored icon by its exact name, from the group's own list of
# buttons: only other apps' icons, never a tile or app of the same name.
function Find-MirrorButton([string]$Name) {
    $hwnd = Get-DockHwnd
    if ($hwnd -eq [IntPtr]::Zero) { return $null }
    $condition = New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, "Other apps' icons")
    $group = $Uia::FromHandle($hwnd).FindFirst($Tree::Descendants, $condition)
    if ($null -eq $group) { return $null }
    foreach ($button in $group.FindAll($Tree::Children, [Windows.Automation.Condition]::TrueCondition)) {
        if ($button.Current.Name -ceq $Name) { return $button }
    }
    return $null
}

function Get-Centre($Element) {
    $r = $Element.Current.BoundingRectangle
    return [pscustomobject]@{ X = [int]($r.X + $r.Width / 2); Y = [int]($r.Y + $r.Height / 2) }
}

function Get-AppLog { if (Test-Path $appLog) { @(Get-Content $appLog) } else { @() } }

function Save-Region([int]$Left, [int]$Top, [int]$Right, [int]$Bottom, [string]$Name) {
    $bitmap = New-Object Drawing.Bitmap ($Right - $Left), ($Bottom - $Top)
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    $graphics.CopyFromScreen($Left, $Top, 0, 0, $bitmap.Size)
    $graphics.Dispose()
    $bitmap.Save((Join-Path $OutDir "$Name.png"), [Drawing.Imaging.ImageFormat]::Png)
    $bitmap.Dispose()
    Write-Host "  shot $Name ($($Right - $Left) x $($Bottom - $Top))"
}

function Write-Shots {
    Get-ChildItem $OutDir -Filter '*.png' | Sort-Object Name | ForEach-Object {
        $data = [Convert]::ToBase64String([IO.File]::ReadAllBytes($_.FullName))
        $size = 12000
        $count = [Math]::Ceiling($data.Length / $size)
        for ($i = 0; $i -lt $count; $i++) {
            $chunk = $data.Substring($i * $size, [Math]::Min($size, $data.Length - $i * $size))
            Write-Host "KALEO_SHOT $($_.BaseName) $($i + 1)/$count $chunk"
        }
    }
}

# The tray end of the dock: the last 480 px of its window.
function Save-TrayEnd([string]$Name, [int]$Above = 8) {
    $r = Get-DockWindowRect
    Save-Region ([Math]::Max($r.Left, $r.Right - 480)) ($r.Top - $Above) $r.Right $r.Bottom $Name
}

# The Hidden icons flyout: the popups' window while it holds the flyout.
function Get-HiddenHwnd { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock hidden icons') }
function Test-HiddenShown { Test-PanelShown (Get-HiddenHwnd) }

# An icon in the flyout by its exact name, from the "Hidden icons" group's
# own buttons (not its title, which has the same name).
function Find-HiddenButton([string]$Name) {
    $hwnd = Get-HiddenHwnd
    if ($hwnd -eq [IntPtr]::Zero) { return $null }
    $condition = New-Object Windows.Automation.AndCondition(
        (New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, 'Hidden icons')),
        (New-Object Windows.Automation.PropertyCondition($Uia::ControlTypeProperty, [Windows.Automation.ControlType]::Group)))
    $group = $Uia::FromHandle($hwnd).FindFirst($Tree::Descendants, $condition)
    if ($null -eq $group) { return $null }
    foreach ($button in $group.FindAll($Tree::Children, [Windows.Automation.Condition]::TrueCondition)) {
        if ($button.Current.Name -ceq $Name) { return $button }
    }
    return $null
}

# The chevron before the mirrored icons that opens the flyout.
function Find-Chevron { Find-DockButton 'Show hidden icons' }

# Opens or closes the flyout with a click on the chevron.
function Set-HiddenOpen([bool]$Open) {
    if ((Test-HiddenShown) -eq $Open) { return $true }
    $chevron = Find-Chevron
    if ($null -eq $chevron) { return $false }
    $c = Get-Centre $chevron
    Send-Click $c.X $c.Y
    try {
        Wait-Until -TimeoutMs 5000 -What "the flyout $(if ($Open) { 'open' } else { 'closed' })" -Condition { (Test-HiddenShown) -eq $Open } | Out-Null
        return $true
    } catch { return $false }
}

# Kaleo's own list of hidden icons in settings.json, by program.
function Get-SavedHidden {
    $file = Join-Path $script:DataDir 'settings.json'
    if (-not (Test-Path $file)) { return @() }
    return @((Get-Content $file -Raw | ConvertFrom-Json).trayIcons.hidden)
}
function Test-TestIconSaved { @(Get-SavedHidden | Where-Object { $_ -match 'pwsh\.exe$|^tooltip:Kaleo test' }).Count -eq 1 }

# A real drag with the left button: press at $From, then absolute moves in
# steps to each point in $Path, as design.ps1 drags apps. The button stays
# down; Send-Release lets go.
function Send-Press($From) {
    Move-Pointer $From.X $From.Y
    Send-PointerTo $From.X $From.Y
    Start-Sleep -Milliseconds 100
    [KaleoCi.Native]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
    $script:pointer = $From
}
function Send-DragTo($To, [int]$Steps = 12) {
    $from = $script:pointer
    for ($i = 1; $i -le $Steps; $i++) {
        Send-PointerTo ([int]($from.X + ($To.X - $from.X) * $i / $Steps)) ([int]($from.Y + ($To.Y - $from.Y) * $i / $Steps))
        Start-Sleep -Milliseconds 16
    }
    $script:pointer = $To
}
function Send-Release {
    Start-Sleep -Milliseconds 50
    [KaleoCi.Native]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
}

# Windows' caption over the flyout: once the flyout took the keyboard,
# Windows drew a classic title bar across its top on CI's basic display.
# The flyout's top padding (16 DIP above the title) is plain glass; a
# caption there is a light grey-blue band. Returns how much of a strip
# in that padding looks like one (0 to 1).
function Get-CaptionShare {
    $r = Get-WindowRect (Get-HiddenHwnd)
    $inset = [int](24 * (Get-DisplayScale))
    $w = ($r.Right - $r.Left) - 2 * $inset
    $h = [int](8 * (Get-DisplayScale))
    if ($w -le 0) { return 0 }
    $bitmap = New-Object Drawing.Bitmap $w, $h
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    $graphics.CopyFromScreen($r.Left + $inset, $r.Top + [int](4 * (Get-DisplayScale)), 0, 0, $bitmap.Size)
    $graphics.Dispose()
    $like = 0
    for ($x = 0; $x -lt $w; $x += 2) {
        for ($y = 0; $y -lt $h; $y += 2) {
            $c = $bitmap.GetPixel($x, $y)
            if ($c.R -gt 110 -and $c.G -gt 110 -and $c.B -gt 130 -and ($c.B - $c.R) -gt 15) { $like++ }
        }
    }
    $bitmap.Dispose()
    return $like / ([math]::Ceiling($w / 2) * [math]::Ceiling($h / 2))
}

# The flyout and the tray end of the dock under it, in one shot.
function Save-HiddenShot([string]$Name) {
    $d = Get-DockWindowRect
    $left = [Math]::Max($d.Left, $d.Right - 480)
    $top = $d.Top - 8
    if (Test-HiddenShown) {
        $h = Get-WindowRect (Get-HiddenHwnd)
        $left = [Math]::Min($left, $h.Left - 16)
        $top = $h.Top - 16
    }
    Save-Region $left $top $d.Right $d.Bottom $Name
}

# Windows' record of the test icon, once Windows has seen it.
function Get-TestRecords {
    @(Get-ChildItem $settingsKey -ErrorAction SilentlyContinue | Where-Object {
        $p = Get-ItemProperty $_.PSPath
        $p.InitialTooltip -eq $Tip -or ($p.ExecutablePath -match 'pwsh\.exe$' -and $p.InitialTooltip -match '^Kaleo test')
    })
}

function Start-TestApp {
    Remove-Item "$appLog*" -ErrorAction SilentlyContinue
    $pwsh = (Get-Process -Id $PID).Path
    # Start-Process joins the arguments with spaces and quotes none, so each
    # one with a space (the tooltip) is quoted here.
    $appScript = Join-Path $PSScriptRoot 'tray-test-app.ps1'
    $arguments = "-NoProfile -STA -File `"$appScript`" -Log `"$appLog`" -Tip `"$Tip`""
    $script:testApp = Start-Process -FilePath $pwsh -PassThru -WindowStyle Hidden -ArgumentList $arguments `
        -RedirectStandardError "$appLog.err" -RedirectStandardOutput "$appLog.out"
    try {
        Wait-Until -What 'the test app added its icon' -Condition { (Get-AppLog) -contains 'ready' } | Out-Null
    } catch {
        foreach ($file in "$appLog.err", "$appLog.out") {
            if (Test-Path $file) { Get-Content $file | ForEach-Object { Write-Host "  test app | $_" } }
        }
        throw
    }
}

$promoted = @{}
$null = Install-Dock $Installer
$dock = Find-InstalledDock
$logStart = Get-LogLength
$run = $null
try {
    Start-TestApp
    if (Test-Path $settingsKey) {
        Wait-Until -What "Windows' record of the test icon" -Condition { (Get-TestRecords).Count -gt 0 } | Out-Null
        foreach ($record in Get-TestRecords) {
            $promoted[$record.PSPath] = (Get-ItemProperty $record.PSPath).IsPromoted
            Set-ItemProperty $record.PSPath -Name IsPromoted -Value 1 -Type DWord
        }
        Write-Host "  turned on $($promoted.Count) record(s) of the test icon in Windows"
    } else {
        # Windows 10 keeps no record an icon and has nothing to turn on:
        # the dock mirrors its tray's toolbars, the overflow's too.
        Write-Host "  this Windows keeps no record an icon ($settingsKey is not there): nothing to turn on"
    }

    # Debug lines: each time Windows wakes the tray icons thread.
    $env:KALEO_LOG = 'debug'
    $run = Start-Dock $dock
    # Holding the handle keeps the exit code readable after the dock ends.
    $null = $run.Process.Handle
    Remove-Item Env:\KALEO_LOG -ErrorAction SilentlyContinue
    $icon = Wait-DockButton $Tip 'the test icon in the dock'
    Assert ($null -ne $icon) 'the dock mirrors the test icon, named by its tooltip'
    $log = Read-LogSince $logStart
    $log -split "`n" | Where-Object { $_ -match 'tray icons:' } | ForEach-Object { Write-Host "  log | $($_.Trim())" }
    Assert ($log -match 'tray icons: changed[^\n]*pictures=[1-9]|pictures=[1-9][^\n]*tray icons: changed') 'the icon has a picture'
    Assert ($log -notmatch [regex]::Escape($Tip)) 'the log never holds a tooltip'

    if ($icon) {
        $c = Get-Centre $icon
        Move-Pointer 0 0
        Start-Sleep -Milliseconds 400
        Save-TrayEnd 'm-mirrored'

        # The tooltip, after the same rest as an app.
        Move-Pointer $c.X $c.Y
        $tooltip = $true
        try { Wait-Until -TimeoutMs 3000 -What 'the icon tooltip' -Condition { Test-FlyoutShown } | Out-Null } catch { $tooltip = $false }
        Assert $tooltip 'resting on it shows its tooltip'
        if ($tooltip) {
            Start-Sleep -Milliseconds 300
            Save-TrayEnd 'm-mirrored-tooltip' 80
        }

        # A left click reaches the app as a click on its icon.
        Send-Click $c.X $c.Y
        $left = $true
        try { Wait-Until -TimeoutMs 5000 -What 'the left click in the app' -Condition { (Get-AppLog) -contains 'click Left' } | Out-Null } catch { $left = $false }
        Assert $left 'a click on it reaches the app'
        Move-Pointer 0 0

        # A right click reaches it as the right button (its menu).
        Send-Click $c.X $c.Y $true
        $right = $true
        try { Wait-Until -TimeoutMs 5000 -What 'the right click in the app' -Condition { (Get-AppLog) -contains 'click Right' } | Out-Null } catch { $right = $false }
        Assert $right 'a right click on it reaches the app'
        Move-Pointer 0 0
        Write-Host "  test app heard: $((Get-AppLog) -join ', ')"
        Assert (-not (Test-TaskbarVisible)) 'the taskbar stayed hidden through the clicks'
    }

    # Live tooltips: Windows' name event, not a reread on a timer.
    $renameLog = Get-LogLength
    Set-Content -Path "$appLog.rename" -Value $Renamed
    # Not $renamed: PowerShell's names ignore case, and that would replace
    # the tooltip $Renamed with the button.
    $renamedButton = Wait-DockButton $Renamed 'the renamed icon'
    Write-Host "  test app heard: $((Get-AppLog) -join ', ')"
    (Read-LogSince $renameLog) -split "`n" | Where-Object { $_ -match 'tray icons' } | ForEach-Object { Write-Host "  log | $($_.Trim())" }
    if (-not $renamedButton) { Write-Host "  the dock shows: $(Get-MirrorNames)" }
    Assert ($null -ne $renamedButton) 'a new tooltip shows in the dock'

    # The dock's memory with the icon on it.
    $dockProcess = Get-Process -Id $run.Process.Id -ErrorAction SilentlyContinue
    if ($dockProcess) {
        $mb = [math]::Round($dockProcess.PrivateMemorySize64 / 1MB, 1)
        Write-Host "  memory: kaleo-dock.exe private bytes with one mirrored icon: $mb MB"
    }

    # Hidden icons, Kaleo's own list: drag the icon from the dock onto the
    # chevron, rest there until the flyout opens, carry it in and let go.
    $name = if ($renamedButton) { $Renamed } else { $Tip }
    $hidLog = Get-LogLength
    $hidden = $null
    $mirror = Find-MirrorButton $name
    $chevron = Find-Chevron
    Assert ($null -ne $chevron) 'the chevron for hidden icons is on the dock'
    if ($mirror -and $chevron) {
        $held = $false
        try {
            Send-Press (Get-Centre $mirror)
            $held = $true
            Send-DragTo (Get-Centre $chevron)
            $opened = $true
            try { Wait-Until -TimeoutMs 3000 -What 'the flyout opened by resting on the chevron' -Condition { Test-HiddenShown } | Out-Null } catch { $opened = $false }
            Assert $opened 'resting on the chevron mid-drag opens Hidden icons'
            if ($opened) {
                $h = Get-WindowRect (Get-HiddenHwnd)
                Send-DragTo ([pscustomobject]@{ X = [int](($h.Left + $h.Right) / 2); Y = [int](($h.Top + $h.Bottom) / 2) })
                Start-Sleep -Milliseconds 400
                Save-HiddenShot 'm-hidden-drag-in'
            }
        } finally {
            if ($held) { Send-Release }
        }
        try {
            Wait-Until -TimeoutMs 5000 -What 'the icon in Hidden icons' -Condition { $null -ne (Find-HiddenButton $name) } | Out-Null
            $hidden = Find-HiddenButton $name
        } catch { Write-Host "  ($($_.Exception.Message))" }
        Assert ($null -ne $hidden) 'a drag from the dock into the flyout hides the icon there'
        # The flyout draws the drop at once; the dock waits for the core's
        # new list.
        $off = $true
        try { Wait-Until -TimeoutMs 5000 -What 'the icon gone from the dock' -Condition { $null -eq (Find-MirrorButton $name) } | Out-Null } catch { $off = $false }
        Assert $off 'and the dock no longer shows it'
        $saved = $true
        try { Wait-Until -TimeoutMs 5000 -What 'the hidden icon saved' -Condition { Test-TestIconSaved } | Out-Null } catch { $saved = $false }
        Assert $saved "settings.json keeps it in Kaleo's own hidden list, by program"
        $hideLines = @((Read-LogSince $hidLog) -split "`n" | Where-Object { $_ -match 'icon drag:|tray icons: moved' })
        $hideLines | ForEach-Object { Write-Host "  log | $($_.Trim())" }
        Assert (@($hideLines | Where-Object { $_ -match 'icon drag: dropped.*from=Dock.*over=Some\(Hidden\).*hidden=true' }).Count -eq 1) 'the core routed the drop from the dock to the flyout'
        Start-Sleep -Milliseconds 300
        Save-HiddenShot 'm-hidden-open'
        $caption = Get-CaptionShare
        Assert ($caption -lt 0.3) "no window caption over the flyout once it has the keyboard ($([math]::Round($caption * 100))% of its top padding looks like one)"
        $closeLog = Get-LogLength
        $closed = Set-HiddenOpen $false
        Assert $closed 'a click on the chevron closes the flyout'
        if (-not $closed) {
            Write-Host "  the flyout shown: $(Test-HiddenShown); the chevron found: $($null -ne (Find-Chevron))"
            (Read-LogSince $closeLog) -split "`n" | Where-Object { $_ -match 'panels|icon drag|popups|dock placed|hover' } | ForEach-Object { Write-Host "  log | $($_.Trim())" }
        }
        Save-TrayEnd 'm-hidden-closed'
    }

    # Explorer restarts: the dock finds its notification area again, and the
    # app's icon (re-added by the app) comes back.
    # Windows starts a new Explorer by itself, often within a second, so
    # this waits for the old processes to end, not for none to be left.
    $restartLog = Get-LogLength
    $old = @(Get-Process explorer -ErrorAction SilentlyContinue | ForEach-Object Id)
    $old | ForEach-Object { Stop-Process -Id $_ -Force -ErrorAction SilentlyContinue }
    Wait-Until -What 'the old Explorer gone' -Condition {
        @($old | Where-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue }).Count -eq 0
    } | Out-Null
    Start-Sleep -Seconds 3
    if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe }
    # The old Explorer's button (same name) can still be on the dock for a
    # moment, so look only once the dock has read icons from the new
    # Explorer, and afresh each time.
    try {
        Wait-Until -TimeoutMs 30000 -What "the dock reading the new Explorer's icons" -Condition {
            (Read-LogSince $restartLog) -match "(?s)tray icons: watching Explorer's notification area attempt.*tray icons: changed icons=[1-9]"
        } | Out-Null
    } catch { Write-Host "  ($($_.Exception.Message))" }
    # Hidden before the restart, so it comes back in the flyout; were the
    # drag in to have failed, it comes back on the dock.
    $back = $null
    if ($hidden) {
        Assert (Set-HiddenOpen $true) 'a click on the chevron opens Hidden icons'
        try {
            Wait-Until -TimeoutMs 30000 -What 'the icon after Explorer restarted, hidden, with its last tooltip' -Condition {
                $null -ne (Find-HiddenButton $name)
            } | Out-Null
            $back = Find-HiddenButton $name
        } catch { Write-Host "  ($($_.Exception.Message))" }
        if (-not $back) { Write-Host "  the dock shows: $(Get-MirrorNames)" }
        Assert ($null -ne $back) 'the icon comes back after Explorer restarts, still hidden, with the tooltip its app gave it last'
        Assert ($null -eq (Find-MirrorButton $name)) 'and still off the dock'
    } else {
        try {
            Wait-Until -TimeoutMs 30000 -What 'the icon after Explorer restarted, with its last tooltip' -Condition {
                $null -ne (Find-MirrorButton $name)
            } | Out-Null
            $back = Find-MirrorButton $name
        } catch { Write-Host "  ($($_.Exception.Message))" }
        if (-not $back) { Write-Host "  the dock shows: $(Get-MirrorNames)" }
        Assert ($null -ne $back) 'the icon comes back after Explorer restarts, with the tooltip its app gave it last'
    }

    # Out again: drag it from the flyout onto the dock, beside the chevron.
    if ($hidden -and $back) {
        $outLog = Get-LogLength
        $chevron = Find-Chevron
        $c = Get-Centre $chevron
        $held = $false
        try {
            Send-Press (Get-Centre $back)
            $held = $true
            Send-DragTo ([pscustomobject]@{ X = $c.X + [int]($chevron.Current.BoundingRectangle.Width); Y = $c.Y })
            Start-Sleep -Milliseconds 400
            Save-HiddenShot 'm-hidden-drag-out'
        } finally {
            if ($held) { Send-Release }
        }
        $out = $null
        try {
            Wait-Until -TimeoutMs 5000 -What 'the icon back on the dock' -Condition { $null -ne (Find-MirrorButton $name) } | Out-Null
            $out = Find-MirrorButton $name
        } catch { Write-Host "  ($($_.Exception.Message))" }
        if (-not $out) { Write-Host "  the dock shows: $(Get-MirrorNames)" }
        Assert ($null -ne $out) 'a drag from the flyout onto the dock shows the icon on the dock again'
        # The dock draws the drop at once; the flyout waits for the core's
        # new list.
        $cleared = $true
        try { Wait-Until -TimeoutMs 5000 -What 'the icon gone from the flyout' -Condition { $null -eq (Find-HiddenButton $name) } | Out-Null } catch { $cleared = $false }
        Assert $cleared 'and the flyout no longer holds it'
        $unsaved = $true
        try { Wait-Until -TimeoutMs 5000 -What 'the icon off the saved hidden list' -Condition { -not (Test-TestIconSaved) } | Out-Null } catch { $unsaved = $false }
        Assert $unsaved "settings.json takes it off Kaleo's hidden list"
        $outLines = @((Read-LogSince $outLog) -split "`n" | Where-Object { $_ -match 'icon drag:|tray icons: moved' })
        $outLines | ForEach-Object { Write-Host "  log | $($_.Trim())" }
        Assert (@($outLines | Where-Object { $_ -match 'icon drag: dropped.*from=Hidden.*over=Some\(Dock\).*hidden=false' }).Count -eq 1) 'the core routed the drop from the flyout to the dock'
        Save-HiddenShot 'm-hidden-empty'
        [void](Set-HiddenOpen $false)
    }

    # Nothing changes now: the thread sleeps. Its planned work after the
    # restart ends 20 s after it binds; then 10 s with no change should
    # wake it at most once or twice (another icon on the runner updating).
    Start-Sleep -Seconds 21
    $quiet = Get-LogLength
    Start-Sleep -Seconds 10
    $wakes = @((Read-LogSince $quiet) -split "`n" | Where-Object { $_ -match 'tray icons: (woke|changed)' })
    $wakes | ForEach-Object { Write-Host "  log | $($_.Trim())" }
    Assert ($wakes.Count -le 2) "the tray icons thread sleeps while nothing changes ($($wakes.Count) wake(s) in 10 s)"
    (Read-LogSince $restartLog) -split "`n" | Where-Object { $_ -match 'tray icons:|Explorer restarted' } | Select-Object -First 40 | ForEach-Object { Write-Host "  log | $($_.Trim())" }

    # The app gives its icon another picture, and the dock shows it. Only
    # where Windows tells of that: on Windows 10's kind of shell Explorer
    # itself hands the mirror each picture as it is. On Windows 11 the
    # mirror keeps the picture Windows took first.
    $live = -not (Test-Path $settingsKey)
    $shown = Find-MirrorButton $Renamed
    if ($null -eq $shown) { $shown = Find-MirrorButton $Tip }
    if ($live -and $shown) {
        Move-Pointer 0 0
        Start-Sleep -Milliseconds 600
        $r = $shown.Current.BoundingRectangle
        $before = Get-ScreenBitmap ([int]$r.X) ([int]$r.Y) ([int]$r.Width) ([int]$r.Height)
        Set-Content -Path "$appLog.picture" -Value ''
        Wait-Until -What 'the test app changed its picture' -Condition { (Get-AppLog) -contains 'repainted' } | Out-Null
        $script:differ = 0
        $repainted = $true
        try {
            Wait-Until -TimeoutMs 8000 -What 'another picture in the dock' -Condition {
                $now = Get-ScreenBitmap ([int]$r.X) ([int]$r.Y) ([int]$r.Width) ([int]$r.Height)
                $script:differ = 0
                for ($y = 0; $y -lt $now.Height; $y++) {
                    for ($x = 0; $x -lt $now.Width; $x++) {
                        $a = $before.GetPixel($x, $y); $b = $now.GetPixel($x, $y)
                        if ([Math]::Abs($a.R - $b.R) + [Math]::Abs($a.G - $b.G) + [Math]::Abs($a.B - $b.B) -gt 90) { $script:differ++ }
                    }
                }
                $now.Dispose()
                $script:differ -ge 20
            } | Out-Null
        } catch { $repainted = $false }
        $before.Dispose()
        Save-TrayEnd 'q-another-picture'
        Assert $repainted "a new picture of the icon shows in the dock ($script:differ pixel(s) of its tile changed)"
    } else {
        Skip-Check "a new picture of the icon. $(if ($live) { 'The icon is not on the dock.' } else { 'This Windows tells of no change of picture; the mirror keeps the first.' })"
    }

    # A white icon, as apps draw for Windows 10's dark taskbar. On a light
    # dock it could hardly be seen (CI run 51541323206: Windows' own Safely
    # Remove Hardware). The dock measures a one-ink picture against its
    # glass as it is there, and under 3:1 draws a neutral well behind it.
    $shown = Find-MirrorButton $Renamed
    if ($null -eq $shown) { $shown = Find-MirrorButton $Tip }
    $tones = [regex]::Matches((Read-LogSince $logStart), "glass: the dock's look look=Some\(TextLook \{ tone: (\w+)")
    $dockTone = if ($tones.Count) { $tones[$tones.Count - 1].Groups[1].Value } else { '' }
    if ($live -and $shown -and $dockTone -eq 'Light') {
        Move-Pointer 0 0
        # Windows' own Safely Remove Hardware may have a well already: the
        # test icon's is one more.
        $wellCount = { param($text) $all = [regex]::Matches($text, 'tray icons: [^\n]*wells=(\d+)'); if ($all.Count) { [int]$all[$all.Count - 1].Groups[1].Value } else { 0 } }
        $wellsBefore = & $wellCount (Read-LogSince $logStart)
        $wellLog = Get-LogLength
        Set-Content -Path "$appLog.white" -Value ''
        Wait-Until -What 'the test app turned its icon white' -Condition { (Get-AppLog) -contains 'whitened' } | Out-Null
        $welled = $true
        try {
            Wait-Until -TimeoutMs 8000 -What 'a well behind the white icon' -Condition {
                (& $wellCount (Read-LogSince $wellLog)) -gt $wellsBefore
            } | Out-Null
        } catch { $welled = $false }
        Start-Sleep -Milliseconds 800
        Save-TrayEnd 'q-white-icon'
        $wellsNow = & $wellCount (Read-LogSince $wellLog)
        Assert $welled "a white icon on the light dock gets a well behind it (the dock logs $wellsNow well(s), $wellsBefore before)"
        # Only that one: the icons in several colours beside it are left alone.
        Assert ($wellsNow -eq $wellsBefore + 1) "only the white icon gets a well: the icons in several colours beside it get none ($wellsNow well(s), $wellsBefore before)"
        # On screen: the well's dark neutral is where the icon is.
        $r = $shown.Current.BoundingRectangle
        $now = Get-ScreenBitmap ([int]$r.X) ([int]$r.Y) ([int]$r.Width) ([int]$r.Height)
        $dark = 0
        $white = 0
        for ($y = 0; $y -lt $now.Height; $y++) {
            for ($x = 0; $x -lt $now.Width; $x++) {
                $p = $now.GetPixel($x, $y)
                if ($p.R + $p.G + $p.B -lt 150) { $dark++ }
                if ($p.R -gt 250 -and $p.G -gt 250 -and $p.B -gt 250) { $white++ }
            }
        }
        $now.Dispose()
        Assert ($dark -ge 40) "the well's dark neutral shows behind the icon ($dark dark pixel(s) in its tile)"
        # Brighter than the dock's own glass, so only the icon counts.
        Assert ($white -ge 40) "the white icon itself shows on it ($white pixel(s) of its tile brighter than the dock)"

        # And in Hidden icons, where most tray icons live (KD-192): its
        # tile is almost the panel's tone, so the same icon was as faint
        # there (1.21:1). Dragged in as before, looked at, dragged out.
        # Before the scale changes below, not after: in runs 51578048716,
        # 51579934201 and 51582017615 the icon's place could not be read
        # once the scale had gone to 125% and back (its box came back
        # empty), so the press for the drag went nowhere.
        $name = if (Find-MirrorButton $Renamed) { $Renamed } else { $Tip }
        $inList = $null
        # What is judged here is the look of the list, not the drag
        # (which has its own checks above): the drag waits until the icon
        # has a place that can be read and stands still, and is tried up
        # to three times, each miss said.
        for ($try = 1; $try -le 3 -and -not $inList; $try++) {
            $script:stoodAt = ''
            try {
                Wait-Until -TimeoutMs 8000 -What 'the icon standing still on the dock' -Condition {
                    $now = Find-MirrorButton $name
                    if ($null -eq $now) { return $false }
                    $at = $now.Current.BoundingRectangle
                    # An element with no place on screen has an empty box.
                    if ($at.IsEmpty -or $at.Width -le 0) { $script:stoodAt = ''; return $false }
                    $place = "$($at.X),$($at.Y),$($at.Width)"
                    $still = $script:stoodAt -eq $place
                    $script:stoodAt = $place
                    if (-not $still) { Start-Sleep -Milliseconds 400 }
                    $still
                } | Out-Null
            } catch { Write-Host "  ($($_.Exception.Message))" }
            $mirror = Find-MirrorButton $name
            $chevron = Find-Chevron
            if (-not ($mirror -and $chevron)) { Write-Host "  try $try`: no icon or no chevron on the dock; it shows: $(Get-MirrorNames)"; break }
            if ($mirror.Current.BoundingRectangle.IsEmpty) {
                Write-Host "  try $try`: the icon is on the dock by name, but its place can't be read (an empty box); nothing is pressed"
                Start-Sleep -Milliseconds 1000
                continue
            }
            $dragLog = Get-LogLength
            $from = Get-Centre $mirror
            $over = Get-Centre $chevron
            $into = $null
            $held = $false
            try {
                Send-Press $from
                $held = $true
                Send-DragTo $over
                Wait-Until -TimeoutMs 3000 -What 'the flyout opened by resting on the chevron' -Condition { Test-HiddenShown } | Out-Null
                $h = Get-WindowRect (Get-HiddenHwnd)
                $into = [pscustomobject]@{ X = [int](($h.Left + $h.Right) / 2); Y = [int](($h.Top + $h.Bottom) / 2) }
                Send-DragTo $into
                Start-Sleep -Milliseconds 400
            } catch { Write-Host "  ($($_.Exception.Message))" } finally {
                if ($held) { Send-Release }
            }
            try {
                Wait-Until -TimeoutMs 5000 -What 'the white icon in Hidden icons' -Condition { $null -ne (Find-HiddenButton $name) } | Out-Null
                $inList = Find-HiddenButton $name
            } catch {
                Write-Host "  try $try`: the drag into the list dropped nothing there ($($_.Exception.Message)); the dock shows: $(Get-MirrorNames)"
                # Where the pointer went, and what the dock made of it.
                $r = $mirror.Current.BoundingRectangle
                $d = Get-WindowRect (Get-DockHwnd)
                Write-Host ("    pressed at {0},{1} (the icon's box: {2}; the dock's window {3},{4}-{5},{6}), over the chevron at {7},{8}, let go at {9}" -f $from.X, $from.Y, "$r", $d.Left, $d.Top, $d.Right, $d.Bottom, $over.X, $over.Y, $(if ($into) { "$($into.X),$($into.Y)" } else { 'no place: the list did not open' }))
                (Read-LogSince $dragLog) -split "`n" | Where-Object { $_ -match 'icon drag|tray icons: moved|scale|dock placed|WARN|ERROR' } | Select-Object -Last 12 | ForEach-Object { Write-Host "    log | $($_.Trim())" }
                if (Test-HiddenShown) { [void](Set-HiddenOpen $false) }
                Start-Sleep -Milliseconds 1000
            }
        }
        if ($inList) {
            if (-not (Test-HiddenShown)) { [void](Set-HiddenOpen $true) }
            Move-Pointer 0 0
            Start-Sleep -Milliseconds 800
            Save-HiddenShot 'q-white-icon-hidden'
            $inList = Find-HiddenButton $name
            $r = $inList.Current.BoundingRectangle
            $now = Get-ScreenBitmap ([int]$r.X) ([int]$r.Y) ([int]$r.Width) ([int]$r.Height)
            # The tile's own tone, at its edge away from the picture.
            $edge = $now.GetPixel(3, [int]($now.Height / 2))
            $dark = 0
            for ($y = 0; $y -lt $now.Height; $y++) {
                for ($x = 0; $x -lt $now.Width; $x++) {
                    $p = $now.GetPixel($x, $y)
                    if ($p.R + $p.G + $p.B -lt 150) { $dark++ }
                }
            }
            $now.Dispose()
            if ($edge.R + $edge.G + $edge.B -gt 450) {
                Assert ($dark -ge 40) "in Hidden icons the white icon has its dark backing too ($dark dark pixel(s) in its light tile)"
            } else {
                Skip-Check "the white icon in Hidden icons. The list is dark here ($($edge.R),$($edge.G),$($edge.B)), where a white icon is seen as it is."
            }
            # Out again: the cases after this one want it on the dock. The
            # list may have closed while its pixels were counted (it was
            # opened by the drag, and run 51575391689 then pressed where it
            # had been), so it is opened by its chevron first, as a person
            # would.
            if (-not (Test-HiddenShown)) { [void](Set-HiddenOpen $true) }
            Start-Sleep -Milliseconds 400
            $inList = Find-HiddenButton $name
            if ($null -eq $inList) { Write-Host "  the list shows no '$name' to drag out; the dock shows: $(Get-MirrorNames)" }
            $chevron = Find-Chevron
            $c = Get-Centre $chevron
            $held = $false
            try {
                Send-Press (Get-Centre $inList)
                $held = $true
                Send-DragTo ([pscustomobject]@{ X = $c.X + [int]($chevron.Current.BoundingRectangle.Width); Y = $c.Y })
                Start-Sleep -Milliseconds 400
            } finally {
                if ($held) { Send-Release }
            }
            $out = $true
            try { Wait-Until -TimeoutMs 5000 -What 'the white icon back on the dock' -Condition { $null -ne (Find-MirrorButton $name) } | Out-Null } catch { $out = $false }
            Assert $out 'the white icon is dragged back onto the dock'
            if (Test-HiddenShown) { [void](Set-HiddenOpen $false) }
        } else {
            Skip-Check 'the white icon in Hidden icons. The drag into the list did not put it there.'
        }

        # The same at 125%: the well and the icon keep their box at a
        # scale that is no whole number.
        try {
            Set-DisplayScale 125
            Start-Sleep -Seconds 4
            Move-Pointer 0 0
            Save-TrayEnd 'q-white-icon-125'
            $at125 = Find-MirrorButton $Renamed
            if ($null -eq $at125) { $at125 = Find-MirrorButton $Tip }
            if ($at125) {
                $r = $at125.Current.BoundingRectangle
                $now = Get-ScreenBitmap ([int]$r.X) ([int]$r.Y) ([int]$r.Width) ([int]$r.Height)
                $dark = 0
                for ($y = 0; $y -lt $now.Height; $y++) {
                    for ($x = 0; $x -lt $now.Width; $x++) {
                        $p = $now.GetPixel($x, $y)
                        if ($p.R + $p.G + $p.B -lt 150) { $dark++ }
                    }
                }
                $now.Dispose()
                Assert ($dark -ge 60) "at 125% the well's dark neutral shows behind the icon ($dark dark pixel(s) in its tile)"
            } else {
                Skip-Check 'the white icon at 125%. The dock does not show it after the scale change.'
            }
        } finally {
            Set-DisplayScale 100
            Start-Sleep -Seconds 4
        }
    } else {
        Skip-Check "a white icon's well. $(if (-not $live) { 'This Windows tells of no change of picture.' } elseif (-not $shown) { 'The icon is not on the dock.' } else { "The dock's tone is '$dockTone' here, where a white icon is seen as it is." })"
    }

    # The app ends: its icon goes.
    $stopLog = Get-LogLength
    Set-Content -Path "$appLog.stop" -Value ''
    Wait-Until -What 'the test app ended' -Condition { $script:testApp.HasExited } | Out-Null
    $gone = $true
    try {
        Wait-Until -TimeoutMs 10000 -What 'the icon gone' -Condition {
            $null -eq (Find-MirrorButton $Renamed) -and $null -eq (Find-MirrorButton $Tip)
        } | Out-Null
    } catch { $gone = $false }
    if (-not $gone) {
        Write-Host "  the dock shows: $(Get-MirrorNames)"
        (Read-LogSince $stopLog) -split "`n" | Where-Object { $_ -match 'tray icons' } | ForEach-Object { Write-Host "  log | $($_.Trim())" }
    }
    Assert $gone 'the icon goes when its app ends'

    # An app that ends without taking its icon away (ended from Task
    # Manager, or crashed). Windows keeps such an icon until the pointer is
    # on it, which a hidden taskbar never has. On Windows 10's kind of
    # shell the mirror hears from Explorer that the app's window is gone
    # and leaves the icon out.
    if ($live) {
        Start-TestApp
        $again = Wait-DockButton $Tip 'the test icon in the dock again'
        Assert ($null -ne $again) 'the icon is mirrored again when its app starts again'
        $endLog = Get-LogLength
        $script:testApp | Stop-Process -Force
        $left = $true
        try {
            Wait-Until -TimeoutMs 10000 -What 'the ended app''s icon gone' -Condition { $null -eq (Find-MirrorButton $Tip) } | Out-Null
        } catch { $left = $false }
        if (-not $left) {
            Write-Host "  the dock shows: $(Get-MirrorNames)"
            (Read-LogSince $endLog) -split "`n" | Where-Object { $_ -match 'tray icons' } | ForEach-Object { Write-Host "  log | $($_.Trim())" }
        }
        Assert $left 'the icon goes when its app is ended without taking it away'
    } else {
        Skip-Check 'an app ended without taking its icon away. On this Windows the mirror has no word of it.'
    }
} catch {
    Write-Host "  FAIL $($_.Exception.Message)"
    $script:failures++
} finally {
    if ($script:testApp -and -not $script:testApp.HasExited) { $script:testApp | Stop-Process -Force }
    foreach ($path in $promoted.Keys) {
        if ($null -eq $promoted[$path]) { Remove-ItemProperty $path -Name IsPromoted -ErrorAction SilentlyContinue }
        else { Set-ItemProperty $path -Name IsPromoted -Value $promoted[$path] -Type DWord }
    }
    [void][KaleoCi.Native]::SetCursorPos(0, 0)
    if ($run) {
        Stop-Dock $dock $run.Process
        Start-Sleep -Seconds 2
        Assert (Test-TaskbarVisible) 'taskbar is back after quitting'
        # 0xc0000374 here was a heap the tooltip events had corrupted.
        $code = '0x{0:x8}' -f $run.Process.ExitCode
        Assert ($run.Process.ExitCode -eq 0) "the dock ran to the end and quit cleanly (exit code $code)"
    }
    (Read-LogSince $logStart) -split "`n" | Where-Object { $_ -match 'WARN|ERROR' } | ForEach-Object { Write-Host "  log | $($_.Trim())" }
    Write-Shots
}

# A click on a tray tile in the dock's first second. The popups' window
# comes about a second after the dock, and a click before then used to do
# nothing: a tile looked dead. The last such click is kept and opens its
# panel once the popups' page has loaded, only while the pointer is still
# on the dock. Each case starts the dock and clicks the network tile as
# soon as it is there. Whether that click was early is read from the log
# ("panels: not ready yet"); where the runner was so slow that the panels
# were ready first, the case says so and judges nothing.
function Send-EarlyClick([long]$Since, [bool]$Leave) {
    Wait-Until -TimeoutMs 15000 -What 'the network tile' -Condition {
        $hwnd = Get-DockHwnd
        if ($hwnd -eq [IntPtr]::Zero) { return $false }
        $buttons = $Uia::FromHandle($hwnd).FindAll($Tree::Descendants,
            (New-Object Windows.Automation.PropertyCondition($Uia::ControlTypeProperty, [Windows.Automation.ControlType]::Button)))
        $script:networkTile = @($buttons | Where-Object { $_.Current.Name -match '^(Ethernet|Wi-Fi)' }) | Select-Object -First 1
        $null -ne $script:networkTile
    } | Out-Null
    Send-Press (Get-Centre $script:networkTile)
    Send-Release
    if ($Leave) {
        # Off the dock at once, to the middle of the screen, before the
        # popups' page can have loaded.
        $x = [int]([KaleoCi.Native]::GetSystemMetrics(0) / 2)
        $y = [int]([KaleoCi.Native]::GetSystemMetrics(1) / 2)
        Send-PointerTo $x $y
        Move-Pointer $x $y
    }
    # The click reaches the dock a moment after it is sent.
    Start-Sleep -Milliseconds 300
    return ((Read-LogSince $Since) -match 'panels: not ready yet')
}

foreach ($case in @(
        @{ Name = 'a click on a tile before the panels are ready opens its panel once they are'; Leave = $false }
        @{ Name = 'a click before the panels are ready opens nothing once the pointer has left the dock'; Leave = $true }
    )) {
    Write-Host "##[group]$($case.Name)"
    $earlyRun = $null
    try {
        $since = Get-LogLength
        $env:KALEO_LOG = 'debug'
        $earlyRun = Start-Dock $dock
        $null = $earlyRun.Process.Handle
        Remove-Item Env:\KALEO_LOG -ErrorAction SilentlyContinue
        $wasEarly = Send-EarlyClick $since $case.Leave
        if (-not $wasEarly) {
            Skip-Check "the panels were ready before the click reached the dock"
        } elseif ($case.Leave) {
            Wait-Until -TimeoutMs 15000 -What 'panels ready' -Condition { (Read-LogSince $since) -match 'panels ready' } | Out-Null
            Start-Sleep -Seconds 3
            $log = Read-LogSince $since
            Assert ($log -match 'the click from before they were ready is dropped') 'the kept click is dropped: the pointer left the dock'
            Assert (-not (Test-PanelShown)) 'no panel opens behind the pointer''s back'
            Assert ($log -notmatch 'panels: opened') 'the log has no panel opened'
        } else {
            # The pointer stays on the tile, as after a real click.
            Wait-Until -TimeoutMs 15000 -What 'the Control Center, from the click before the panels were ready' -Condition { Test-PanelShown } | Out-Null
            $log = Read-LogSince $since
            Assert ($log -match 'the click from before they were ready opens it') 'the kept click opened the Control Center'
            Assert ($log -notmatch 'did not draw the panel in time') 'the panel was drawn before it showed'
            # Its shape is there a moment before Windows draws it: without the
            # wait the picture showed the bare desktop (jobs 159432629727 and
            # 161441437846).
            Start-Sleep -Milliseconds 400
            $shot = Get-WindowRect (Get-PanelHwnd)
            Save-Region $shot.Left $shot.Top $shot.Right $shot.Bottom 'early-click-control-center'
        }
    } catch {
        Write-Host "##[error]FAIL $($case.Name): $($_.Exception.Message)"
        (Read-LogSince $since) -split "`n" | Where-Object { $_ -match 'panels' } | ForEach-Object { Write-Host "  log | $($_.Trim())" }
        $script:failures++
    } finally {
        [void][KaleoCi.Native]::SetCursorPos(0, 0)
        if ($earlyRun) {
            try { Stop-Dock $dock $earlyRun.Process } catch { Write-Host "##[error]FAIL $($case.Name): $($_.Exception.Message)"; $script:failures++ }
            Start-Sleep -Seconds 2
            Assert (Test-TaskbarVisible) 'taskbar is back after quitting'
        }
        Write-Host '##[endgroup]'
    }
}

# The same for a rest of the pointer: put on an app in the dock's first
# second and left there, it used to open no previews, also once they could
# open, until the pointer left and came back (KD-376). Whether the rest was
# early is read from the log; a start in which it came too late judges
# nothing and is made again, three starts at most.
function Test-PreviewsShown {
    $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock previews')
    $hwnd -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($hwnd)
}
$notepad = Start-Process notepad -PassThru
try { Wait-Until -TimeoutMs 10000 -What 'the Notepad window' -Condition { $notepad.Refresh(); $notepad.MainWindowHandle -ne [IntPtr]::Zero } | Out-Null } catch { Write-Host "  ($($_.Exception.Message))" }
foreach ($case in @(
        @{ Name = 'a rest on an app before the previews are ready opens them once they are'; Leave = $false }
        @{ Name = 'a rest before the previews are ready opens nothing once the pointer has left the dock'; Leave = $true }
    )) {
    Write-Host "##[group]$($case.Name)"
    $judged = $false
    for ($try = 1; $try -le 3 -and -not $judged; $try++) {
        $earlyRun = $null
        [void][KaleoCi.Native]::SetCursorPos(0, 0)
        $since = Get-LogLength
        try {
            $env:KALEO_LOG = 'debug'
            $earlyRun = Start-Dock $dock
            $null = $earlyRun.Process.Handle
            Remove-Item Env:\KALEO_LOG -ErrorAction SilentlyContinue
            Wait-Until -TimeoutMs 15000 -What 'Notepad in the dock' -Condition {
                $buttons = $Uia::FromHandle((Get-DockHwnd)).FindAll($Tree::Descendants,
                    (New-Object Windows.Automation.PropertyCondition($Uia::ControlTypeProperty, [Windows.Automation.ControlType]::Button)))
                $script:notepadIcon = @($buttons | Where-Object { $_.Current.Name -match '^Notepad, 1 window' }) | Select-Object -First 1
                $null -ne $script:notepadIcon
            } | Out-Null
            $c = Get-Centre $script:notepadIcon
            Move-Pointer $c.X $c.Y
            # Kept, or shown at once: the rest came to the dock either way.
            Wait-Until -TimeoutMs 8000 -What 'the rest on Notepad' -Condition { (Read-LogSince $since) -match "previews: (not ready yet, the pointer's rest is kept|shown)" } | Out-Null
            if ((Read-LogSince $since) -notmatch "previews: not ready yet, the pointer's rest is kept") {
                Write-Host "  start ${try}: the previews were ready before the pointer had rested, so it judges nothing"
                continue
            }
            $judged = $true
            if ($case.Leave) {
                $x = [int]([KaleoCi.Native]::GetSystemMetrics(0) / 2)
                $y = [int]([KaleoCi.Native]::GetSystemMetrics(1) / 2)
                Send-PointerTo $x $y
                Move-Pointer $x $y
                # Ready between the rest and the leaving: they opened for a
                # pointer that was still there, which is right.
                if ((Read-LogSince $since) -match 'window previews ready') {
                    Write-Host "  start ${try}: the previews were ready before the pointer had left, so it judges nothing"
                    $judged = $false
                    continue
                }
                Wait-Until -TimeoutMs 15000 -What 'the previews ready' -Condition { (Read-LogSince $since) -match 'window previews ready' } | Out-Null
                Start-Sleep -Seconds 3
                Assert ((Read-LogSince $since) -notmatch 'previews: (shown|asked for before they were ready, they open now)') 'the pointer left the dock: no previews open behind its back'
                Assert (-not (Test-PreviewsShown)) 'no previews on the screen'
            } else {
                # Not moved again: what opens now is the rest that was kept.
                Wait-Until -TimeoutMs 15000 -What 'the previews, from the rest before they were ready' -Condition { Test-PreviewsShown } | Out-Null
                Assert ((Read-LogSince $since) -match 'previews: asked for before they were ready, they open now') 'the kept rest opened the previews'
                Start-Sleep -Milliseconds 1000
                Assert (Test-PreviewsShown) 'they stay while the pointer rests on the app'
                $shot = Get-WindowRect ([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock previews'))
                Save-Region $shot.Left $shot.Top $shot.Right $shot.Bottom 'early-click-previews-by-a-rest'
            }
        } catch {
            $judged = $true
            Write-Host "##[error]FAIL $($case.Name): $($_.Exception.Message)"
            (Read-LogSince $since) -split "`n" | Where-Object { $_ -match 'previews|popups' } | Select-Object -Last 20 | ForEach-Object { Write-Host "  log | $($_.Trim())" }
            $script:failures++
        } finally {
            Remove-Item Env:\KALEO_LOG -ErrorAction SilentlyContinue
            [void][KaleoCi.Native]::SetCursorPos(0, 0)
            if ($earlyRun) {
                try { Stop-Dock $dock $earlyRun.Process } catch { Write-Host "##[error]FAIL $($case.Name): $($_.Exception.Message)"; $script:failures++ }
                Start-Sleep -Seconds 2
                Assert (Test-TaskbarVisible) 'taskbar is back after quitting'
            }
        }
    }
    if (-not $judged) { Skip-Check "$($case.Name): the previews were ready too soon in all three starts" }
    Write-Host '##[endgroup]'
}
$notepad | Stop-Process -Force -ErrorAction SilentlyContinue

# The pictures these cases take, into the log as the others are.
Get-ChildItem $OutDir -Filter 'early-click-*.png' | ForEach-Object {
    $data = [Convert]::ToBase64String([IO.File]::ReadAllBytes($_.FullName))
    $size = 12000
    $count = [Math]::Ceiling($data.Length / $size)
    for ($i = 0; $i -lt $count; $i++) {
        Write-Host "KALEO_SHOT $($_.BaseName) $($i + 1)/$count $($data.Substring($i * $size, [Math]::Min($size, $data.Length - $i * $size)))"
    }
}

Write-Host "Tray icons: $script:oks check(s) passed, $script:failures failed, $script:unjudged judged nothing"
if ($script:failures -gt 0) { throw "$script:failures tray icon check(s) failed" }
