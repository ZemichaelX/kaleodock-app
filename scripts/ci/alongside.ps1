# Other taskbar tools the safety tests run alongside. Dot-source after
# Kaleo.ps1 and Win32.ps1.
#
# TranslucentTB (github.com/TranslucentTB/TranslucentTB) restyles the
# Windows taskbar; the owner uses it. It is fetched from its latest GitHub
# release on the runner, started, and left running for every test. Its
# settings are never touched.

$script:TtbDir = Join-Path $env:RUNNER_TEMP 'translucenttb'

# Windows' own package commands. PowerShell 7 can't load them on Windows 10's
# kind of shell ("Operation is not supported on this platform", run
# 52206574830): there they run in Windows PowerShell, which hands back plain
# copies of the packages, so nothing here may count on more than their text.
function Import-Appx {
    try { Import-Module Appx -ErrorAction Stop }
    catch {
        Write-Host "The Appx commands run in Windows PowerShell here: $($_.Exception.Message)"
        Import-Module Appx -UseWindowsPowerShell -WarningAction SilentlyContinue -ErrorAction Stop
    }
}

function Write-ScreenShot([string]$Name) {
    Add-Type -AssemblyName System.Drawing
    Add-Type -AssemblyName System.Windows.Forms
    $b = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    $full = New-Object Drawing.Bitmap $b.Width, $b.Height
    $g = [Drawing.Graphics]::FromImage($full)
    $g.CopyFromScreen($b.Left, $b.Top, 0, 0, $full.Size)
    $g.Dispose()
    # Half size keeps the log short; enough to read a dialog.
    $half = New-Object Drawing.Bitmap $full, ([int]($b.Width / 2)), ([int]($b.Height / 2))
    $full.Dispose()
    $stream = New-Object IO.MemoryStream
    $half.Save($stream, [Drawing.Imaging.ImageFormat]::Png)
    $half.Dispose()
    $png = [Convert]::ToBase64String($stream.ToArray())
    $size = 12000
    $count = [Math]::Ceiling($png.Length / $size)
    for ($i = 0; $i -lt $count; $i++) {
        Write-Host "KALEO_SHOT $Name $($i + 1)/$count $($png.Substring($i * $size, [Math]::Min($size, $png.Length - $i * $size)))"
    }
}

function Get-TranslucentTB { @(Get-Process -Name 'TranslucentTB' -ErrorAction SilentlyContinue) }

# The Windows packages TranslucentTB runs on (VCLibs, WinUI), as its own
# .appinstaller lists them, for x64. Its portable build doesn't bring them
# and won't start without them ("cannot start in portable mode because
# Microsoft.VCLibs.140.00 ... is not installed"): runner images stopped
# carrying one between group 7's run and group 8's. Each that is missing,
# or older than listed, is installed from the address the list gives.
function Install-TranslucentTBDependencies($Release) {
    $asset = $Release.assets | Where-Object { $_.name -match '\.appinstaller$' } | Select-Object -First 1
    if (-not $asset) { throw 'TranslucentTB: no .appinstaller in the latest release to say what it runs on' }
    $headers = @{ 'User-Agent' = 'kaleo-dock-ci' }
    # To a file and read as XML from there: GitHub serves the list as bytes,
    # which PowerShell can't cast to XML (run 51596017160).
    $listFile = Join-Path $script:TtbDir $asset.name
    Invoke-WebRequest -Headers $headers -Uri $asset.browser_download_url -OutFile $listFile
    $list = New-Object Xml.XmlDocument
    $list.Load($listFile)
    $wanted = @($list.AppInstaller.Dependencies.Package | Where-Object { $_.ProcessorArchitecture -eq 'x64' })
    if (-not $wanted) { throw "TranslucentTB: its .appinstaller lists no x64 package it runs on" }
    foreach ($package in $wanted) {
        $have = @(Get-AppxPackage -Name $package.Name -ErrorAction SilentlyContinue |
            Where-Object { $_.PackageFullName -match '_x64_' -and [version]$_.Version -ge [version]$package.Version })
        if ($have) {
            Write-Host "TranslucentTB runs on $($package.Name) $($package.Version): here ($($have[0].Version))"
            continue
        }
        $file = Join-Path $script:TtbDir ([IO.Path]::GetFileName(([uri]$package.Uri).AbsolutePath))
        Invoke-WebRequest -Headers $headers -Uri $package.Uri -OutFile $file
        Add-AppxPackage -Path $file
        $now = @(Get-AppxPackage -Name $package.Name | Where-Object { [version]$_.Version -ge [version]$package.Version })
        if (-not $now) { throw "TranslucentTB: $($package.Name) $($package.Version) did not install" }
        Write-Host "TranslucentTB runs on $($package.Name) $($package.Version): installed ($($now[0].Version))"
    }
}

# What a message box of TranslucentTB says, if one is open: the text of its
# dialog windows (class #32770), for a start that failed.
function Get-TranslucentTBMessages {
    $ids = @(Get-TranslucentTB | ForEach-Object Id)
    if (-not $ids) { return @() }
    $uia = [Windows.Automation.AutomationElement]
    $isDialog = New-Object Windows.Automation.PropertyCondition($uia::ClassNameProperty, '#32770')
    $texts = foreach ($window in $uia::RootElement.FindAll([Windows.Automation.TreeScope]::Children, $isDialog)) {
        if ($ids -notcontains $window.Current.ProcessId) { continue }
        foreach ($e in $window.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)) {
            if ($e.Current.ClassName -eq 'Static' -and $e.Current.Name) { $e.Current.Name }
        }
    }
    return @($texts)
}

# Whether TranslucentTB's portable build runs here. On Windows 10's kind of
# shell it says "Portable mode only works on Windows 11." and stops (job
# 161444554052); its package runs on both.
function Test-PortableRuns([version]$Windows = [Environment]::OSVersion.Version) { $Windows.Build -ge 22000 }

# The name Windows starts an installed package by: its family and the id its
# own manifest gives the app.
function Get-PackageApp([string]$Folder, [string]$Family) {
    $manifest = New-Object Xml.XmlDocument
    $manifest.Load((Join-Path $Folder 'AppxManifest.xml'))
    $id = @($manifest.GetElementsByTagName('Application') | ForEach-Object { $_.GetAttribute('Id') } | Where-Object { $_ })[0]
    if (-not $id) { throw "TranslucentTB: its package's manifest names no app" }
    "shell:AppsFolder\$Family!$id"
}

# Downloads the latest release once: the portable build if there is one that
# runs here, else the package. Returns how to start it.
function Install-TranslucentTB {
    $headers = @{ 'User-Agent' = 'kaleo-dock-ci' }
    if ($env:GH_TOKEN) { $headers.Authorization = "Bearer $env:GH_TOKEN" }
    $release = Invoke-RestMethod -Headers $headers 'https://api.github.com/repos/TranslucentTB/TranslucentTB/releases/latest'
    Write-Host "TranslucentTB $($release.tag_name), assets: $(($release.assets | ForEach-Object name) -join ', ')"
    New-Item -ItemType Directory -Force $script:TtbDir | Out-Null
    Import-Appx
    $portable = $release.assets | Where-Object { $_.name -match 'portable' -and $_.name -match 'x64' -and $_.name -match '\.zip$' } | Select-Object -First 1
    Install-TranslucentTBDependencies $release
    if ($portable -and (Test-PortableRuns)) {
        $zip = Join-Path $script:TtbDir $portable.name
        Invoke-WebRequest -Headers @{ 'User-Agent' = 'kaleo-dock-ci' } -Uri $portable.browser_download_url -OutFile $zip
        Expand-Archive -Path $zip -DestinationPath (Join-Path $script:TtbDir 'portable') -Force
        $exe = Get-ChildItem (Join-Path $script:TtbDir 'portable') -Recurse -Filter 'TranslucentTB.exe' | Select-Object -First 1
        if (-not $exe) { throw "no TranslucentTB.exe in $($portable.name)" }
        Write-Host "TranslucentTB portable: $($exe.FullName)"
        return [pscustomobject]@{ Kind = 'portable'; Exe = $exe.FullName }
    }
    $bundle = $release.assets | Where-Object { $_.name -match '\.(msixbundle|appxbundle)$' } | Select-Object -First 1
    if (-not $bundle) { throw 'TranslucentTB: no portable build that runs here and no package in the latest release' }
    $path = Join-Path $script:TtbDir $bundle.name
    Invoke-WebRequest -Headers @{ 'User-Agent' = 'kaleo-dock-ci' } -Uri $bundle.browser_download_url -OutFile $path
    Add-AppxPackage -Path $path
    $package = Get-AppxPackage -Name '*TranslucentTB*' | Select-Object -First 1
    if (-not $package) { throw 'TranslucentTB: the package did not install' }
    Write-Host "TranslucentTB package: $($package.PackageFullName)"
    return [pscustomobject]@{ Kind = 'package'; Exe = (Get-PackageApp $package.InstallLocation $package.PackageFamilyName) }
}

# TranslucentTB's own windows (its welcome, its message boxes) with a
# button named one of $Buttons.
function Find-TranslucentTBButtons([string[]]$Buttons) {
    $ids = @(Get-TranslucentTB | ForEach-Object Id)
    if (-not $ids) { return @() }
    $uia = [Windows.Automation.AutomationElement]
    $found = foreach ($window in $uia::RootElement.FindAll([Windows.Automation.TreeScope]::Children, [Windows.Automation.Condition]::TrueCondition)) {
        if ($ids -notcontains $window.Current.ProcessId) { continue }
        $isButton = New-Object Windows.Automation.PropertyCondition($uia::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
        foreach ($button in $window.FindAll([Windows.Automation.TreeScope]::Descendants, $isButton)) {
            # A XAML button may leave its name to the text inside it.
            $label = $button.Current.Name
            if (-not $label) {
                $text = $button.FindFirst([Windows.Automation.TreeScope]::Descendants,
                    (New-Object Windows.Automation.PropertyCondition($uia::ControlTypeProperty, [Windows.Automation.ControlType]::Text)))
                if ($text) { $label = $text.Current.Name }
            }
            if ($Buttons -contains $label) {
                [pscustomobject]@{ Window = $window.Current.Name; Button = $button; Label = $label }
            }
        }
    }
    return @($found)
}

# What UI Automation sees of TranslucentTB's windows, for the log.
function Write-TranslucentTBWindows {
    $ids = @(Get-TranslucentTB | ForEach-Object Id)
    Write-Host "TranslucentTB processes: $($ids -join ', ')"
    $uia = [Windows.Automation.AutomationElement]
    foreach ($window in $uia::RootElement.FindAll([Windows.Automation.TreeScope]::Children, [Windows.Automation.Condition]::TrueCondition)) {
        $c = $window.Current
        Write-Host "  top-level: '$($c.Name)' class=$($c.ClassName) pid=$($c.ProcessId) hwnd=$($c.NativeWindowHandle)"
        if ($ids -notcontains $c.ProcessId) { continue }
        $all = @($window.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition))
        foreach ($e in $all | Select-Object -First 40) {
            Write-Host "    $($e.Current.ControlType.ProgrammaticName) '$($e.Current.Name)' class=$($e.Current.ClassName)"
        }
    }
}

# Presses OK (or Continue) on any dialog TranslucentTB has open, as a user
# would. Returns what was closed, for the log.
function Close-TranslucentTBDialogs {
    $closed = foreach ($hit in Find-TranslucentTBButtons @('OK', 'Continue')) {
        try {
            $hit.Button.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
            "'$($hit.Window)' ($($hit.Label))"
        } catch { "'$($hit.Window)' (could not press $($hit.Label): $_)" }
    }
    return ($closed -join '; ')
}

# Starts it, accepts its first-run welcome ("Continue", after which it
# styles the taskbar), and waits until it has run for 5 s without ending.
function Start-TranslucentTB($Install) {
    if ($Install.Kind -eq 'portable') {
        Start-Process -FilePath $Install.Exe -WorkingDirectory (Split-Path $Install.Exe) | Out-Null
    } else {
        Start-Process explorer.exe $Install.Exe | Out-Null
    }
    Wait-Until -TimeoutMs 20000 -What 'TranslucentTB running' -Condition { (Get-TranslucentTB).Count -gt 0 } | Out-Null
    if (-not $script:TtbWelcomed) {
        $script:TtbWelcomed = $true
        try {
            Wait-Until -TimeoutMs 20000 -What "TranslucentTB's welcome" -Condition { (Find-TranslucentTBButtons @('Continue')).Count -gt 0 } | Out-Null
            $hit = (Find-TranslucentTBButtons @('Continue'))[0]
            $hit.Button.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
            Wait-Until -TimeoutMs 10000 -What "TranslucentTB's welcome closed" -Condition { (Find-TranslucentTBButtons @('Continue')).Count -eq 0 } | Out-Null
            Write-Host "TranslucentTB: welcome accepted ('$($hit.Window)')"
            $script:TtbStyling = $true
        } catch {
            # The tests still run with it running; it just doesn't style the
            # taskbar until its welcome is accepted. Say so, and show why.
            Write-TranslucentTBWindows
            Write-ScreenShot 'translucenttb-welcome-not-found'
            # A message box instead of the welcome is TranslucentTB saying it
            # can't run: nothing after this would be alongside it.
            $said = @(Get-TranslucentTBMessages)
            if ($said) { throw "TranslucentTB could not start, so nothing here runs alongside it: $($said -join ' ')" }
            Write-Host "::warning::TranslucentTB's welcome was not accepted ($_); it runs but does not style the taskbar"
        }
    }
    Start-Sleep -Seconds 5
    if ((Get-TranslucentTB).Count -eq 0) { throw 'TranslucentTB started, then ended within 5 s' }
}

function Stop-TranslucentTB {
    Get-TranslucentTB | Stop-Process -Force
    Wait-Until -TimeoutMs 10000 -What 'TranslucentTB ended' -Condition { (Get-TranslucentTB).Count -eq 0 } | Out-Null
}
