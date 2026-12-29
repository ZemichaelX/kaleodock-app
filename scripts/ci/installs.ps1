# Installs, checks and uninstalls one installer many times on one machine.
# Two silent installs of 24 Dec 2026 ended within seconds and left no
# program, among some sixty that worked: this is to catch that, and to show
# that it is gone.
#
# Each time the machine is as clean as it can be made, and the installer is
# run from a folder with a name of another length: what lies where in a
# program's memory follows such things.
#
# Then the same installer once more with Windows' page heap on for it alone:
# every block of memory then ends where readable memory ends, so code that
# reads past a block ends the program each time and not once in thirty. It
# installs over a running dock, too, as an update does.
param(
    [Parameter(Mandatory)][string]$Installer,
    [int]$Times = 60
)
. "$PSScriptRoot\Kaleo.ps1"
$failed = [Collections.Generic.List[string]]::new()
$notJudged = [Collections.Generic.List[string]]::new()
$took = [Collections.Generic.List[double]]::new()
$programs = 'kaleo-dock.exe', 'kaleo-watchdog.exe', 'uninstall.exe'
$uninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Kaleo Dock'
$installDir = Join-Path $env:LOCALAPPDATA 'Kaleo Dock'
$room = Join-Path ([IO.Path]::GetTempPath()) 'kaleo-installs'
$sizes = $null

function Get-Sizes {
    foreach ($file in $programs) {
        $path = Join-Path $installDir $file
        if (Test-Path $path) { "$file $((Get-Item $path).Length)" } else { "$file missing" }
    }
}

# Removes what is there and waits until it is gone: the uninstaller works on
# from a copy of itself.
function Remove-Dock {
    $uninstaller = Join-Path $installDir 'uninstall.exe'
    if (Test-Path $uninstaller) {
        Start-Process -FilePath $uninstaller -ArgumentList '/S' -Wait
        Wait-Until -TimeoutMs 60000 -What 'the program to be gone after the uninstall' -Condition {
            -not (Test-Path (Join-Path $installDir 'kaleo-dock.exe')) -and -not (Test-Path $uninstallKey)
        } | Out-Null
    }
    # A copy that is still ending can hold a file for a moment.
    Wait-Until -TimeoutMs 30000 -What 'the folders to be gone' -Condition {
        foreach ($left in $installDir, $script:DataDir) { if (Test-Path $left) { Remove-Item $left -Recurse -Force -ErrorAction SilentlyContinue } }
        -not (Test-Path $installDir) -and -not (Test-Path $script:DataDir)
    } | Out-Null
}

for ($i = 1; $i -le $Times; $i++) {
    $folder = Join-Path $room ('n' * (1 + ($i * 7) % 60))
    New-Item -ItemType Directory -Force $folder | Out-Null
    $copy = Join-Path $folder (Split-Path -Leaf $Installer)
    try {
        Copy-Item $Installer $copy -Force
        $clock = [Diagnostics.Stopwatch]::StartNew()
        $null = Install-Dock $copy
        $took.Add($clock.Elapsed.TotalSeconds)
        $has = @(Get-Sizes) -join ', '
        if (-not $sizes) { $sizes = $has; Write-Host "installed: $has" }
        if ($has -ne $sizes) { throw "other files than the first time: $has" }
        if (-not (Test-Path $uninstallKey)) { throw 'Windows'' list of installed apps does not have it' }
    } catch {
        $failed.Add("install $i of $Times`: $($_.Exception.Message)")
        Write-Host "::error::FAIL install $i of $Times`: $($_.Exception.Message)"
    }
    try { Remove-Dock } catch {
        $failed.Add("uninstall $i of $Times`: $($_.Exception.Message)")
        Write-Host "::error::FAIL uninstall $i of $Times`: $($_.Exception.Message)"
    }
    Remove-Item $folder -Recurse -Force -ErrorAction SilentlyContinue
}
if ($took.Count) {
    $sorted = @($took | Sort-Object)
    Write-Host ('KALEO_INSTALLS {0} of {1} installs worked; {2:N1} s at the least, {3:N1} s in the middle, {4:N1} s at the most' -f $took.Count, $Times, $sorted[0], $sorted[[math]::Floor($sorted.Count / 2)], $sorted[-1])
}

# A name of its own, so nothing else on the machine gets the page heap.
$probe = 'kaleo-page-heap.exe'
$options = "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\$probe"
New-Item -ItemType Directory -Force $room | Out-Null
$copy = Join-Path $room $probe
Copy-Item $Installer $copy -Force
try {
    New-Item $options -Force | Out-Null
    New-ItemProperty $options -Name GlobalFlag -Value '0x02000000' -PropertyType String -Force | Out-Null
    New-ItemProperty $options -Name PageHeapFlags -Value '0x3' -PropertyType String -Force | Out-Null
    foreach ($case in 'on a clean machine', 'over a running dock') {
        $name = "with the page heap on, $case"
        try {
            if ($case -eq 'over a running dock') {
                # Installed without it, so this case stands on its own.
                $null = Start-Dock (Install-Dock $Installer)
            }
            $began = Get-Date
            $clock = [Diagnostics.Stopwatch]::StartNew()
            $setup = Start-Process -FilePath $copy -ArgumentList '/S' -PassThru
            $null = $setup.Handle
            $guarded = $false
            while (-not $setup.HasExited -and $clock.Elapsed.TotalMinutes -lt 4) {
                # Windows brings the page heap in with this file.
                if (-not $guarded) { $guarded = @(Get-Process -Id $setup.Id -Module -ErrorAction SilentlyContinue | Where-Object ModuleName -eq 'verifier.dll').Count -gt 0 }
                Start-Sleep -Milliseconds 20
            }
            if (-not $setup.HasExited) { $setup | Stop-Process -Force; throw 'the installer had not ended after 4 minutes' }
            $null = Confirm-Install $setup $copy $began $clock.ElapsedMilliseconds
            if ($guarded) { Write-Host "PASS $name" }
            else { $notJudged.Add($name); Write-Host "NOT JUDGED $name`: the page heap was not seen in the installer" }
        } catch {
            $failed.Add("$name`: $($_.Exception.Message)")
            Write-Host "::error::FAIL $name`: $($_.Exception.Message)"
        }
        try { Stop-LeftDocks; Remove-Dock } catch { Write-Host "clearing up: $($_.Exception.Message)" }
    }
} finally {
    Remove-Item $options -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item $room -Recurse -Force -ErrorAction SilentlyContinue
}

$last = "$($failed.Count) failed; $($notJudged.Count) judged nothing$(if ($notJudged.Count) { ": $($notJudged -join '; ')" })"
if ($env:GITHUB_STEP_SUMMARY) { Add-Content $env:GITHUB_STEP_SUMMARY "$($took.Count) of $Times installs worked. $last" }
if ($failed.Count) { $failed | ForEach-Object { Write-Host "- $_" }; throw $last }
if ($notJudged.Count) { throw "Not all was judged. $last" }
Write-Host $last
