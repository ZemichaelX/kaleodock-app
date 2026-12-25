# One whole update on a real Windows desktop, as a user has it: an older
# build finds this one on its own, downloads it, and "Restart to update" in
# Settings installs it. Then an update that doesn't start, picked in the
# dock's menu, which has to end with this build back.
#
# Both builds take their updates from https://localhost:8443 and trust a key
# made for this run (the job in ci.yml); the certificate is this script's
# own and goes when it ends. Nothing here is the owner's.
#   1. The first look comes by itself, two minutes after the start, and
#      asks for the list and the installer, saying nothing about the PC.
#   2. The Windows taskbar is back before the installer runs, the new
#      version puts its dock on screen, and every setting is as it was.
#   3. Another program that holds the hand-over's note (a virus scanner)
#      undoes nothing and never leaves the PC without a dock: held as the
#      new version comes up, and as the guard starts, briefly and for long.
#   4. An update that crashes is undone: this version is back with the
#      settings as they were, About says so, and it isn't offered again.
#   5. A program file that another program holds: the installer says so
#      before anything closes, and an update that meets it only then shows no
#      box and has the version before back within a minute (KD-283).
#   6. On a disk that is too small, over an older version: exit code 2, the
#      dock runs on. On one that fills up while files are copied: the older
#      version is back and its dock runs again (KD-284).
# A case that can't be judged says NOT JUDGED, and the last lines count them.
param(
    # The older build's installer and this one's, each signed (.sig).
    [Parameter(Mandatory)] [string]$Older,
    [Parameter(Mandatory)] [string]$OldVersion,
    [Parameter(Mandatory)] [string]$Newer,
    [Parameter(Mandatory)] [string]$Key,
    [Parameter(Mandatory)] [string]$KeyPassword,
    [Parameter(Mandatory)] [string]$OutDir
)
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

$script:failures = 0
function Assert([bool]$Condition, [string]$What) {
    if ($Condition) { Write-Host "  ok   $What" } else { Write-Host "  FAIL $What"; $script:failures++ }
}
$script:unjudged = @()
function Skip-Case([string]$Name, [string]$Why) { Write-Host "  NOT JUDGED $Name`: $Why"; $script:unjudged += $Name }
function Get-VersionOf([string]$Installer) {
    if ((Split-Path $Installer -Leaf) -notmatch '_(\d+\.\d+\.\d+)_') { throw "no version in $Installer" }
    return $Matches[1]
}

# Rehearsal: the file from the site's link, whose name has no version.
$oldVersion = $OldVersion
$newVersion = Get-VersionOf $Newer
$badVersion = '1.0.2'
$settingsFile = Join-Path $script:DataDir 'settings.json'
$folder = Join-Path $env:RUNNER_TEMP "update-$([guid]::NewGuid().ToString('N'))"
$served = Join-Path $folder 'served'
$requests = Join-Path $served 'requests.jsonl'
New-Item -ItemType Directory -Path $served | Out-Null

# --- the host ---------------------------------------------------------------
$certificate = $null
$trusted = $null
$server = $null
function Start-Server {
    $script:certificate = New-SelfSignedCertificate -DnsName 'localhost' -CertStoreLocation 'Cert:\LocalMachine\My' -NotAfter (Get-Date).AddDays(1)
    $password = [guid]::NewGuid().ToString('N')
    $pfx = Join-Path $folder 'localhost.pfx'
    $cer = Join-Path $folder 'localhost.cer'
    Export-PfxCertificate -Cert $script:certificate -FilePath $pfx -Password (ConvertTo-SecureString $password -AsPlainText -Force) -CryptoAlgorithmOption AES256_SHA256 | Out-Null
    Export-Certificate -Cert $script:certificate -FilePath $cer | Out-Null
    $script:trusted = Import-Certificate -FilePath $cer -CertStoreLocation 'Cert:\LocalMachine\Root'
    $out = Join-Path $OutDir 'server.log'
    $script:server = Start-Process -FilePath 'node' -PassThru -NoNewWindow -RedirectStandardOutput $out -RedirectStandardError (Join-Path $OutDir 'server-errors.log') -ArgumentList @(
        "`"$PSScriptRoot\update-server.mjs`"", "`"$served`"", "`"$pfx`"", $password)
    Wait-Until -TimeoutMs 20000 -What 'the update host' -Condition { "$(Get-Content $out -Raw -ErrorAction SilentlyContinue)" -match 'ready' } | Out-Null
}
function Stop-Server {
    if ($script:server -and -not $script:server.HasExited) { $script:server.Kill() }
    foreach ($one in @($script:certificate, $script:trusted) | Where-Object { $_ }) {
        Remove-Item $one.PSPath -ErrorAction SilentlyContinue
    }
}
# Rehearsal: a release brings its own latest.json, and GitHub names what is
# uploaded: anything but letters, digits, dots, dashes and _ becomes a dot.
function Publish-Update([string]$Installer) {
    if (-not (Test-Path (Join-Path (Split-Path $Installer) 'latest.json'))) {
        Push-Location $root
        try {
            node scripts/release/update-manifest.mjs $Installer https://localhost:8443
            if ($LASTEXITCODE -ne 0) { throw "no update list for $Installer" }
        } finally { Pop-Location }
    }
    Copy-Item $Installer (Join-Path $served ((Split-Path $Installer -Leaf) -replace '[^A-Za-z0-9._-]+', '.'))
    # Last, as a release does it.
    Copy-Item (Join-Path (Split-Path $Installer) 'latest.json') $served -Force
}
function Get-Requests { if (Test-Path $requests) { @(Get-Content $requests | ConvertFrom-Json) } else { @() } }

# --- what is compared -------------------------------------------------------
# Every value of $Was that $Now doesn't have, by its place. What is new in
# $Now is fine: a newer version has more settings.
function Get-Lost($Was, $Now, [string]$At = '') {
    if ($Was -is [Collections.IDictionary]) {
        if ($Now -isnot [Collections.IDictionary]) { return @("$At (gone)") }
        # By its entries: `.Keys` would be the Scenes' setting of that name.
        return @(foreach ($one in $Was.GetEnumerator()) {
                $name = $one.Key
                if ($At -eq '' -and $name -eq 'version') { continue }
                if (-not $Now.Contains($name)) { "$At/$name (gone)" } else { Get-Lost $one.Value $Now[$name] "$At/$name" }
            })
    }
    if ($Was -is [Collections.IList]) {
        if ($Now -isnot [Collections.IList] -or $Now.Count -ne $Was.Count) { return @("$At (another number of entries)") }
        return @(for ($i = 0; $i -lt $Was.Count; $i++) { Get-Lost $Was[$i] $Now[$i] "$At/$i" })
    }
    if ("$Was" -cne "$Now") { return @("$At was $Was, is $Now") }
    return @()
}
function Read-Settings { Get-Content $settingsFile -Raw | ConvertFrom-Json -AsHashtable }
function Assert-Kept($Was, [string]$When) {
    $lost = @(Get-Lost $Was (Read-Settings))
    Assert ($lost.Count -eq 0) "$When`: every setting is as it was$(if ($lost.Count) { ' (' + ($lost -join '; ') + ')' })"
    Assert (@(Get-ChildItem $script:DataDir -Filter 'settings.corrupt-*').Count -eq 0) "$When`: no settings file was taken for damaged"
}
function Get-Docks { @(Get-Process -Name 'kaleo-dock' -ErrorAction SilentlyContinue) }
function Get-InstalledVersion { "$((Get-Item $script:dock).VersionInfo.ProductVersion)" }

# --- the menu and the Settings window ---------------------------------------
function Select-FromDockMenu([string]$Name) {
    $at = Get-DockEmptyPoint
    [void](Open-ContextMenu $at.X $at.Y)
    Invoke-MenuItem $Name
}
function Get-InSettings([Windows.Automation.Condition]$Condition) {
    $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock settings')
    if ($hwnd -eq [IntPtr]::Zero) { return @() }
    return @([Windows.Automation.AutomationElement]::FromHandle($hwnd).FindAll([Windows.Automation.TreeScope]::Descendants, $Condition))
}
function Invoke-SettingsButton([string]$Name) {
    $wanted = New-Object Windows.Automation.AndCondition(
        (New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::NameProperty, $Name)),
        (New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button)))
    Wait-Until -TimeoutMs 15000 -What "the button '$Name' in Settings" -Condition {
        $script:button = @(Get-InSettings $wanted) | Where-Object { $_.Current.IsEnabled } | Select-Object -First 1
        $null -ne $script:button
    } | Out-Null
    $script:button.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
}
function Get-SettingsText {
    (Get-InSettings ([Windows.Automation.Condition]::TrueCondition) | ForEach-Object { try { $_.Current.Name } catch { } }) -join "`n"
}

# Picks "Restart to update to ..." in the dock's menu, or "Restart to
# update" in Settings, and waits for the guard to be done. Returns the log
# since, and whether the taskbar was seen before the installer ended.
# From Settings for the older build: its menu still lists every widget, is
# taller than the runner's screen and has that entry above its top edge
# (both put right in #110).
function Invoke-Update([string]$To, [switch]$FromSettings) {
    $since = Get-LogLength
    if ($FromSettings) {
        Select-FromDockMenu 'Settings'
        Invoke-SettingsButton 'About'
        Invoke-SettingsButton 'Restart to update'
    } else {
        Select-FromDockMenu "Restart to update to $To"
    }
    $script:taskbarSeen = $false
    Wait-Until -TimeoutMs 420000 -What "the guard of the update to $To" -Condition {
        $script:sofar = Read-LogSince $since
        if ($script:sofar -notmatch 'update: the installer ended' -and (Get-Docks).Count -eq 0 -and (Test-TaskbarVisible)) { $script:taskbarSeen = $true }
        $script:sofar -match 'update: the guard is done'
    } | Out-Null
    return [pscustomobject]@{ Log = $script:sofar; TaskbarSeen = $script:taskbarSeen; Since = $since }
}

# --- a note another program holds (KD-093) ------------------------------------
$updateDir = Join-Path $script:DataDir 'update'
$trying = Join-Path $updateDir 'trying.json'
function Open-Held([string]$Path) { [IO.File]::Open($Path, 'Open', 'Read', 'None') }
# The dock has quit for this version, once more, and its guard starts: all
# that the dock leaves for it (`Updates::prepare`), without a new download.
# With -Held the note is held before the guard runs; returns the guard, the
# log's length before it and that hold.
function Start-Guard([switch]$Held) {
    Start-Process -FilePath $script:dock -ArgumentList '--quit' -Wait -NoNewWindow
    Wait-Until -TimeoutMs 15000 -What 'the dock gone' -Condition { (Get-Docks).Count -eq 0 } | Out-Null
    $program = Split-Path $script:dock
    foreach ($name in 'ready', 'previous') { New-Item -ItemType Directory -Force -Path (Join-Path $updateDir $name) | Out-Null }
    Copy-Item $Newer (Join-Path $updateDir 'ready\setup.exe') -Force
    foreach ($name in 'kaleo-dock.exe', 'kaleo-watchdog.exe') { Copy-Item (Join-Path $program $name) (Join-Path $updateDir 'previous') -Force }
    $guard = Join-Path $updateDir 'kaleo-update-guard.exe'
    Copy-Item $script:dock $guard -Force
    Remove-Item (Join-Path $updateDir 'started.json') -Force -ErrorAction SilentlyContinue
    Set-Content -Path $trying -Value (@{ from = $newVersion; to = $newVersion } | ConvertTo-Json -Compress) -Encoding utf8NoBOM -NoNewline
    $since = Get-LogLength
    $hold = if ($Held) { Open-Held $trying } else { $null }
    $start = New-Object Diagnostics.ProcessStartInfo $guard
    $start.ArgumentList.Add('--update-guard')
    $start.ArgumentList.Add($program)
    $start.WorkingDirectory = $script:DataDir
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardInput = $true
    $process = [Diagnostics.Process]::Start($start)
    # Ends with the dock's process, which is gone.
    $process.StandardInput.Close()
    return [pscustomobject]@{ Process = $process; Since = $since; Hold = $hold }
}
function Wait-Guard($Guard, [string]$What) {
    Wait-Until -TimeoutMs 180000 -What "the guard, $What" -Condition { (Read-LogSince $Guard.Since) -match 'update: the guard is done' } | Out-Null
    return Read-LogSince $Guard.Since
}
function Assert-OneDock($Guard, [string]$When) {
    try { Wait-Until -TimeoutMs 60000 -What 'a dock on screen' -Condition { (Read-LogSince $Guard.Since) -match 'dock_visible_ms=' } | Out-Null } catch { }
    Assert ((Read-LogSince $Guard.Since) -match 'dock_visible_ms=' -and (Get-Docks).Count -eq 1) "$When`: one dock is on screen (running: $((Get-Docks).Count))"
    Assert (-not (Test-Path (Join-Path $updateDir 'failed.json'))) "$When`: the version isn't marked as one that didn't start"
}

# Runs an installer without a word and gives its exit code. It never waits
# for longer than 4 minutes: one that shows a box would stand there for good.
function Invoke-Installer([string]$Installer, [string]$Arguments, [scriptblock]$Meanwhile = $null) {
    $process = Start-Process -FilePath $Installer -ArgumentList $Arguments -PassThru
    # Opened now, or the exit code is lost.
    $null = $process.Handle
    if ($Meanwhile) { & $Meanwhile $process }
    if (-not $process.WaitForExit(240000)) { $process.Kill($true); return 'still there after 4 minutes' }
    return $process.ExitCode
}

# --- a small disk (KD-284) ----------------------------------------------------
$diskFile = Join-Path $folder 'small.vhdx'
$diskLetter = 'K'
function Invoke-DiskPart([string[]]$Lines) {
    $script = Join-Path $folder 'diskpart.txt'
    Set-Content -Path $script -Value $Lines -Encoding ascii
    $said = diskpart /s $script
    if ($LASTEXITCODE -ne 0) { throw "diskpart: $($said -join ' ')" }
}
function New-SmallDisk([int]$Mb) {
    Invoke-DiskPart @("create vdisk file=`"$diskFile`" maximum=$Mb type=expandable", 'attach vdisk', 'create partition primary', 'format fs=ntfs quick label=small', "assign letter=$diskLetter")
    Wait-Until -What 'the small disk' -Condition { Test-Path "${diskLetter}:\" } | Out-Null
}
function Remove-SmallDisk {
    if (-not (Test-Path $diskFile)) { return }
    try { Invoke-DiskPart @("select vdisk file=`"$diskFile`"", 'detach vdisk') } catch { Write-Host "clean-up: $($_.Exception.Message)" }
    Remove-Item $diskFile -Force -ErrorAction SilentlyContinue
}
function Get-FolderMb([string]$Path) { [int][Math]::Ceiling((Get-ChildItem $Path -Recurse -File | Measure-Object Length -Sum).Sum / 1MB) }

# The older version on a new small disk with $FreeMb left beside it and its
# dock on screen. Returns the program and the log's length before that.
function Start-OnSmallDisk([int]$FreeMb) {
    # What NTFS keeps for itself, too.
    New-SmallDisk ($script:olderMb + $FreeMb + 20)
    $code = Invoke-Installer $Older "/S /D=${diskLetter}:\Kaleo"
    if ($code -ne 0) { throw "the older version doesn't install on the small disk (exit code $code)" }
    $program = "${diskLetter}:\Kaleo\kaleo-dock.exe"
    # The newer version's can't be read by an older one.
    Remove-Item $settingsFile -Force -ErrorAction SilentlyContinue
    [void](Invoke-WarmUpIfSkipped $program)
    [void](Start-Dock $program)
    return $program
}
function Assert-OlderIsWhole([string]$Program, $Was, [string]$When) {
    $now = Get-Fingerprints (Split-Path $Program)
    Assert (($now -join "`n") -eq ($Was -join "`n")) "$When`: every file of the older version is as it was"
}
function Get-Fingerprints([string]$Path) {
    @(Get-ChildItem $Path -Recurse -File | Where-Object Name -ne 'install.log' | Sort-Object FullName | ForEach-Object { "$($_.FullName) $((Get-FileHash $_.FullName).Hash)" })
}

$dockAt = Join-Path $script:DataDir 'update-test-dock.txt'
$began = Get-LogLength
try {
    Start-Server
    Write-Host "== $oldVersion is installed, with the user's own settings"
    Remove-Item $settingsFile, (Join-Path $script:DataDir 'update') -Recurse -Force -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Force -Path $script:DataDir | Out-Null
    # Version 12, as the older build writes it, with nothing at its default
    # that this script doesn't need.
    @'
{
  "version": 12,
  "taskbar": { "mode": "full" },
  "dock": { "size": "l", "reserveSpace": false, "clockSeconds": true, "trayOrder": ["clock", "sound", "wifi", "battery"], "hide": "never" },
  "apps": {
    "pinned": [
      { "name": "Notepad", "identity": { "exe": "C:\\Windows\\System32\\notepad.exe" }, "launch": { "kind": "exe", "path": "C:\\Windows\\System32\\notepad.exe" } },
      { "name": "File Explorer", "identity": { "aumid": "Microsoft.Windows.Explorer" }, "launch": { "kind": "appsFolder", "aumid": "Microsoft.Windows.Explorer" } }
    ],
    "importedTaskbarPins": true
  },
  "trayIcons": { "shown": [], "hidden": [] },
  "widgets": { "items": [ { "id": 3, "kind": "date", "size": "S", "x": 40, "y": 40 }, { "id": 7, "kind": "analogClock", "size": "S", "x": 40, "y": 260 } ], "dock": [7] },
  "keepAwake": { "minutes": 60, "screenOn": true, "pluggedOnly": false, "stopOnLock": true },
  "shortcuts": { "altTab": false },
  "updates": { "check": true }
}
'@ | Set-Content -Path $settingsFile -Encoding utf8NoBOM
    $null = Install-Dock $Older
    $script:dock = Find-InstalledDock
    Assert ((Get-InstalledVersion) -like "$oldVersion*") "installed: $(Get-InstalledVersion)"
    $script:olderMb = Get-FolderMb (Split-Path $script:dock)
    [void](Invoke-WarmUpIfSkipped $script:dock)
    Publish-Update $Newer
    $since = Get-LogLength
    $started = [Diagnostics.Stopwatch]::StartNew()
    [void](Start-Dock $script:dock)
    $was = Read-Settings
    Assert ($was.dock.size -eq 'l' -and $was.widgets.items.Count -eq 2) 'the older build uses them'

    Write-Host "== It finds $newVersion by itself"
    Wait-Until -TimeoutMs 240000 -What 'the update to be downloaded' -Condition { (Read-LogSince $since) -match 'update: downloaded, waits for a restart' } | Out-Null
    Assert ($started.Elapsed.TotalSeconds -ge 115) "the look came $([int]$started.Elapsed.TotalSeconds) s after the start (two minutes, not at once)"
    $asked = @(Get-Requests)
    Assert ($asked.Count -eq 2 -and $asked[0].url -eq '/latest.json') "it asked for the list and the installer (was: $(($asked | ForEach-Object url) -join ', '))"
    $named = @($asked | ForEach-Object { $_.headers.PSObject.Properties | ForEach-Object { "$($_.Name)=$($_.Value)" } })
    Assert (-not ($named -match [regex]::Escape($oldVersion)) -and -not ($named -match [regex]::Escape($env:COMPUTERNAME))) "neither request names the version or the PC ($(($named | Sort-Object -Unique) -join '; '))"
    Assert ((Get-InstalledVersion) -like "$oldVersion*") 'nothing is installed before the user picks it'

    Write-Host '== Restart to update'
    $was = Read-Settings
    $update = Invoke-Update $newVersion -FromSettings
    Assert ($update.Log -match 'update: the guard is done outcome=Updated') 'the guard saw the new version come up'
    Assert $update.TaskbarSeen 'the Windows taskbar was back before the installer ended'
    Assert ((Get-InstalledVersion) -like "$newVersion*") "installed: $(Get-InstalledVersion)"
    Assert ($update.Log -match 'dock_visible_ms=') 'its dock is on screen'
    Assert ((Get-Docks).Count -eq 1) "one dock runs (was: $((Get-Docks).Count))"
    # Explorer hides it a moment after the dock's line.
    try { Wait-Until -TimeoutMs 5000 -What 'the taskbar hidden' -Condition { -not (Test-TaskbarVisible) } | Out-Null } catch { }
    Assert (-not (Test-TaskbarVisible)) 'the taskbar is hidden again under the new dock'
    Assert-Kept $was 'after the update'
    Write-Host "  settings version $($was.version) -> $((Read-Settings).version)"

    Write-Host '== The note is held as the new version comes up'
    $was = Read-Settings
    $guard = Start-Guard
    $hold = $null
    try {
        # Closer than Wait-Until looks: the new dock takes the note as it shows.
        $clock = [Diagnostics.Stopwatch]::StartNew()
        while ((Read-LogSince $guard.Since) -notmatch 'update: the installer ended') {
            if ($clock.Elapsed.TotalMinutes -gt 3) { throw 'the installer never ended' }
            Start-Sleep -Milliseconds 20
        }
        $hold = Open-Held $trying
        Wait-Until -TimeoutMs 90000 -What 'the new dock' -Condition { (Read-LogSince $guard.Since) -match 'dock_visible_ms=' } | Out-Null
        # Longer than the new version tries to take the note away.
        Start-Sleep -Seconds 12
        $log = Wait-Guard $guard 'with the note held all along'
        Assert ($log -match 'update: the guard is done outcome=Updated') 'the guard heard of the new version all the same'
    } finally { if ($hold) { $hold.Dispose() } }
    Assert-OneDock $guard 'held as the new version came up'
    Assert-Kept $was 'after a held note'

    Write-Host '== The note is held as the guard starts, for 4 seconds'
    $guard = Start-Guard -Held
    try { Start-Sleep -Seconds 4 } finally { $guard.Hold.Dispose() }
    $log = Wait-Guard $guard 'with the note held for a moment'
    Assert ($log -match 'update: the guard is done outcome=Updated') 'the update went on'
    Assert-OneDock $guard 'held for a moment'
    try { Wait-Until -TimeoutMs 15000 -What 'the notes gone' -Condition { -not (Test-Path $trying) -and -not (Test-Path (Join-Path $updateDir 'started.json')) } | Out-Null } catch { }
    Assert (-not (Test-Path $trying) -and -not (Test-Path (Join-Path $updateDir 'started.json'))) 'and left no notes behind'

    Write-Host '== The note is held as the guard starts, and stays held'
    $guard = Start-Guard -Held
    try {
        $log = Wait-Guard $guard 'with the note held for good'
        Assert ($log -match 'update: the guard is done outcome=NothingDone' -and $log -notmatch 'update: the installer ended') 'nothing was installed'
        Assert-OneDock $guard 'held for good'
    } finally { $guard.Hold.Dispose() }
    Assert ((Get-InstalledVersion) -like "$newVersion*") "installed: $(Get-InstalledVersion)"

    # KD-283: held as a virus scanner may hold it, readable for everyone.
    Write-Host '== Another program holds a program file'
    $watchdog = Join-Path (Split-Path $script:dock) 'kaleo-watchdog.exe'
    # Never $dock: at this level that is $script:dock, the program's path.
    $running = @(Get-Docks)[0].Id
    $hold = [IO.File]::Open($watchdog, 'Open', 'Read', 'Read')
    try {
        $code = Invoke-Installer $Newer '/S /CHECK'
        Assert ($code -eq 2) "asked first, the installer says that it can't install (exit code $code)"
        Assert (@(Get-Docks).Count -eq 1 -and @(Get-Docks)[0].Id -eq $running) 'the dock runs on'
        $was = Read-Settings
        $guard = Start-Guard
        $clock = [Diagnostics.Stopwatch]::StartNew()
        try { Wait-Until -TimeoutMs 150000 -What 'the version before' -Condition { (Read-LogSince $guard.Since) -match 'dock_visible_ms=' } | Out-Null } catch { }
        $seconds = [int]$clock.Elapsed.TotalSeconds
        $log = Read-LogSince $guard.Since
        Assert ($log -match 'update: the installer ended installed=false') 'the update ended by itself, without a box'
        Assert ($log -match 'dock_visible_ms=' -and $seconds -le 60) "the version before is back within a minute (after $seconds s)"
        [void](Wait-Guard $guard 'with a program file held')
        Assert ((Get-Docks).Count -eq 1) "one dock runs (was: $((Get-Docks).Count))"
        Assert (@(Get-Process -Name 'setup' -ErrorAction SilentlyContinue).Count -eq 0) 'nothing of the installer is left'
        Assert (@(Get-ChildItem (Split-Path $script:dock) -Filter '*.old').Count -eq 0) 'no old file is left aside'
        Assert-Kept $was 'after a held program file'
    } finally { $hold.Dispose() }
    $code = Invoke-Installer $Newer '/S /CHECK'
    Assert ($code -eq 0) "let go, the installer could install (exit code $code)"
    # It only failed because of this script.
    Remove-Item (Join-Path $updateDir 'failed.json') -Force -ErrorAction SilentlyContinue
    $update = $guard

    Write-Host "== An update that doesn't start"
    Set-Content -Path $dockAt -Value $script:dock -NoNewline
    $bad = Join-Path $folder "KaleoDock_${badVersion}_x64-setup.exe"
    & "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:winexe "/out:$bad" "$PSScriptRoot\BadUpdate.cs"
    if ($LASTEXITCODE -ne 0) { throw 'the bad update could not be made' }
    Push-Location $root
    try {
        pnpm tauri signer sign -f $Key -p $KeyPassword $bad | Out-Null
        if ($LASTEXITCODE -ne 0) { throw 'the bad update could not be signed' }
    } finally { Pop-Location }
    Publish-Update $bad
    # The day's look is done, so this one is asked for.
    Wait-Until -What 'menus ready' -Condition { (Read-LogSince $update.Since) -match 'menus ready' } | Out-Null
    $since = Get-LogLength
    Select-FromDockMenu 'Settings'
    Invoke-SettingsButton 'About'
    Invoke-SettingsButton 'Check now'
    Wait-Until -TimeoutMs 60000 -What 'the bad update to be downloaded' -Condition { (Read-LogSince $since) -match 'update: downloaded, waits for a restart' } | Out-Null
    $was = Read-Settings
    $update = Invoke-Update $badVersion
    Assert ($update.Log -match 'update: the installer ended installed=true') 'its installer ran'
    Assert ($update.Log -match 'update: the guard is done outcome=RolledBack') 'the guard went back'
    Wait-Until -TimeoutMs 60000 -What 'the version before, on screen again' -Condition { (Read-LogSince $update.Since) -match 'dock_visible_ms=' } | Out-Null
    Assert ((Get-InstalledVersion) -like "$newVersion*") "installed: $(Get-InstalledVersion)"
    Assert ((Get-Docks).Count -eq 1) "one dock runs (was: $((Get-Docks).Count))"
    Assert-Kept $was 'after going back'

    $since = Get-LogLength
    Wait-Until -What 'menus ready' -Condition { (Read-LogSince $update.Since) -match 'menus ready' } | Out-Null
    Select-FromDockMenu 'Settings'
    Invoke-SettingsButton 'About'
    $said = "Version $([regex]::Escape($badVersion)) didn.t start, so $([regex]::Escape($newVersion)) is back"
    try { Wait-Until -What 'what About says' -Condition { (Get-SettingsText) -match $said } | Out-Null } catch { }
    Assert ((Get-SettingsText) -match $said) 'About says that it went back'
    Invoke-SettingsButton 'Check now'
    Wait-Until -TimeoutMs 60000 -What 'the look after it' -Condition { (Read-LogSince $since) -match "update: this one didn't start before; left alone|update: downloaded" } | Out-Null
    Assert ((Read-LogSince $since) -match 'left alone') "$badVersion isn't offered again"

    # Last: from here on this account's Kaleo is the one on the small disk.
    Write-Host '== Over an older version on a disk without room'
    $newerMb = Get-FolderMb (Split-Path $script:dock)
    Stop-LeftDocks
    Wait-Until -What 'the docks gone' -Condition { (Get-Docks).Count -eq 0 } | Out-Null
    $program = Start-OnSmallDisk 20
    $was = Get-Fingerprints (Split-Path $program)
    $running = @(Get-Docks)[0].Id
    $code = Invoke-Installer $Newer '/S /CHECK'
    Assert ($code -gt 1000000 -and $code -lt 1000000 + $newerMb + 60) "asked first, the installer says how many MB are missing (exit code $code, the new version has $newerMb MB)"
    $code = Invoke-Installer $Newer '/S'
    Assert ($code -eq 2) "it ends with exit code 2 (was: $code)"
    Assert (@(Get-Docks).Count -eq 1 -and @(Get-Docks)[0].Id -eq $running) 'the dock was never closed'
    Assert-OlderIsWhole $program $was 'without room'
    Stop-LeftDocks
    Wait-Until -What 'the docks gone' -Condition { (Get-Docks).Count -eq 0 } | Out-Null
    Remove-SmallDisk

    Write-Host '== The disk fills up while the files are copied'
    $program = Start-OnSmallDisk ($newerMb + 90)
    $was = Get-Fingerprints (Split-Path $program)
    $since = Get-LogLength
    $script:filled = $false
    $code = Invoke-Installer $Newer '/S' {
        param($Process)
        # The old files step aside right before the new ones are copied.
        while (-not $Process.HasExited -and -not (Test-Path "$program.old")) { Start-Sleep -Milliseconds 5 }
        if ($Process.HasExited) { return }
        $file = [IO.File]::Create("${diskLetter}:\filler")
        try {
            $file.SetLength([IO.DriveInfo]::new("$diskLetter").AvailableFreeSpace - 1MB)
            $script:filled = $true
        } catch { Write-Host "  the disk couldn't be filled: $($_.Exception.Message)" } finally { $file.Dispose() }
    }
    if (-not $script:filled -or $code -eq 0) {
        Skip-Case 'the disk fills up while the files are copied' "it was filled too late (filled: $($script:filled), exit code $code)"
    } else {
        Assert ($code -eq 2) "it ends with exit code 2 (was: $code)"
        Assert-OlderIsWhole $program $was 'after a copy that broke off'
        try { Wait-Until -TimeoutMs 60000 -What 'its dock' -Condition { (Read-LogSince $since) -match 'dock_visible_ms=' } | Out-Null } catch { }
        Assert ((Read-LogSince $since) -match 'dock_visible_ms=' -and (Get-Docks).Count -eq 1) "its dock runs again (running: $((Get-Docks).Count))"
    }
} catch {
    Assert $false $_.Exception.Message
} finally {
    if ($script:failures) { (Read-LogSince $began) -split "`n" | Where-Object { $_ -match 'update:|settings|menus: closed|dock_visible|exit:' } | Select-Object -Last 80 | ForEach-Object { Write-Host "    log | $($_.Trim())" } }
    if (Test-Path $requests) { Copy-Item $requests $OutDir }
    if (Test-Path $settingsFile) { Copy-Item $settingsFile $OutDir }
    Stop-LeftDocks
    Stop-Server
    Remove-SmallDisk
    Remove-Item $dockAt -ErrorAction SilentlyContinue
}
try { Wait-Until -What 'the taskbar after the last Quit' -Condition { Test-TaskbarVisible } | Out-Null } catch { }
Assert (Test-TaskbarVisible) 'the taskbar is back after Quit'
if ($script:unjudged) { Write-Host "$($script:unjudged.Count) case(s) NOT JUDGED: $($script:unjudged -join '; ')" }
if ($script:failures) { throw "$($script:failures) check(s) failed" }
