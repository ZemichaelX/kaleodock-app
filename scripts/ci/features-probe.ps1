# Research probe for docs/research-system-features.md. Three questions:
#  1. Can a user-level app switch Windows' Do Not Disturb, and read it?
#  2. Can it switch night light, or tint the screen in a way that ends with it?
#  3. Can an unsigned install give the app package identity (for the
#     notification listener) without admin rights?
# Runs in Windows PowerShell 5.1 (the Appx cmdlets). Every switch is put back
# before the script ends. Screenshots are printed as PNG64 lines.
param([string]$Root = 'C:\kdprobe')

$ErrorActionPreference = 'Continue'
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
New-Item -ItemType Directory -Force $Root, "$Root\out", "$Root\pkg" | Out-Null

function Section($t) { Write-Host ''; Write-Host "=== $t ===" }

function Run-Exe([string]$Exe, [string]$Arguments, [int]$TimeoutSec = 60) {
    $psi = New-Object System.Diagnostics.ProcessStartInfo $Exe, $Arguments
    $psi.UseShellExecute = $false
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $p = [System.Diagnostics.Process]::Start($psi)
    $out = $p.StandardOutput.ReadToEndAsync()
    $err = $p.StandardError.ReadToEndAsync()
    if (-not $p.WaitForExit($TimeoutSec * 1000)) { $p.Kill(); Write-Host "  [$Arguments] timed out" ; return }
    foreach ($l in ($out.Result + $err.Result) -split "`r?`n") { if ($l) { Write-Host "  $l" } }
    Write-Host "  [$Arguments] exit=$($p.ExitCode) (0x$('{0:X8}' -f $p.ExitCode))"
}

function Shot([string]$Name, [int]$X, [int]$Y, [int]$W, [int]$H) {
    $bmp = New-Object System.Drawing.Bitmap $W, $H
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($X, $Y, 0, 0, $bmp.Size)
    $g.Dispose()
    $ms = New-Object System.IO.MemoryStream
    $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    $b64 = [Convert]::ToBase64String($ms.ToArray())
    $chunk = 4000
    $n = [Math]::Ceiling($b64.Length / $chunk)
    for ($i = 0; $i -lt $n; $i++) {
        $len = [Math]::Min($chunk, $b64.Length - $i * $chunk)
        Write-Host "PNG64 $Name $($i + 1)/$n $($b64.Substring($i * $chunk, $len))"
    }
    $bmp.Dispose()
}

function Pixel([int]$X, [int]$Y) {
    $bmp = New-Object System.Drawing.Bitmap 1, 1
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($X, $Y, 0, 0, $bmp.Size)
    $c = $bmp.GetPixel(0, 0)
    $g.Dispose(); $bmp.Dispose()
    return "rgb($($c.R),$($c.G),$($c.B))"
}

$screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$trayShot = { param($name) Shot $name ($screen.Width - 520) ($screen.Height - 64) 520 64 }

Section 'Machine'
$os = Get-CimInstance Win32_OperatingSystem
Write-Host "os: $($os.Caption) $($os.Version) build $([Environment]::OSVersion.Version.Build)"
Write-Host "user: $([Security.Principal.WindowsIdentity]::GetCurrent().Name) admin=$(([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator))"
$dev = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock' -ErrorAction SilentlyContinue
Write-Host "developer-mode: AllowDevelopmentWithoutDevLicense=$($dev.AllowDevelopmentWithoutDevLicense) AllowAllTrustedApps=$($dev.AllowAllTrustedApps)"
Write-Host "screen: $($screen.Width)x$($screen.Height)"

# Two builds of the probe: each embeds the publisher its identity package uses.
$proj = Join-Path $PSScriptRoot 'FeatureProbe'
$oid = 'OID.2.25.311729368913984317654407730594956997722=1'
$variants = @(
    @{ Name = 'unsigned'; Publisher = "CN=Kaleo Dock Probe, $oid" },
    @{ Name = 'signed'; Publisher = 'CN=Kaleo Dock Probe' }
)
$template = Get-Content "$proj\app.manifest" -Raw
# 'plain' has no msix element: it runs the Do Not Disturb and night light
# tries, so those don't depend on the identity manifest loading.
foreach ($v in @(@{ Name = 'plain'; Publisher = '' }) + $variants) {
    if ($v.Publisher) {
        $manifest = $template -replace 'publisher="[^"]*"', "publisher=`"$($v.Publisher)`""
    } else {
        $manifest = $template -replace '(?s)\s*<msix .*?/>', ''
    }
    [IO.File]::WriteAllText("$proj\app.manifest", $manifest, (New-Object Text.UTF8Encoding $false))
    $dest = "$Root\$($v.Name)\app"
    Remove-Item "$proj\bin", "$proj\obj" -Recurse -Force -ErrorAction SilentlyContinue
    dotnet publish $proj -c Release -o $dest --nologo -v q | Out-Host
    New-Item -ItemType Directory -Force "$dest\Assets" | Out-Null
    $logo = New-Object System.Drawing.Bitmap 50, 50
    $logo.Save("$dest\Assets\logo.png", [System.Drawing.Imaging.ImageFormat]::Png)
    $logo.Dispose()
}
$probe = "$Root\plain\app\FeatureProbe.exe"
if (-not (Test-Path $probe)) { Write-Host '::error::probe did not build'; exit 1 }
$idProbe = "$Root\unsigned\app\FeatureProbe.exe"
Write-Host 'identity manifest (unsigned build):'
[IO.File]::ReadAllText("$proj\app.manifest") -split "`r?`n" | ForEach-Object { Write-Host "  $_" }

# ---------------------------------------------------------------- DND
Section '1. Do Not Disturb: state before'
Run-Exe $probe 'state'
& $trayShot 'dnd-0-before'

foreach ($prof in 'Microsoft.QuietHoursProfile.PriorityOnly', 'Microsoft.QuietHoursProfile.AlarmsOnly') {
    Section "1. Do Not Disturb: undocumented COM set $prof"
    Run-Exe $probe "dnd-set $prof"
    Start-Sleep -Seconds 2
    Run-Exe $probe 'state'
    & $trayShot "dnd-1-$($prof.Split('.')[-1])"
}
Section '1. Do Not Disturb: put back (Unrestricted)'
Run-Exe $probe 'dnd-set Microsoft.QuietHoursProfile.Unrestricted'
Start-Sleep -Seconds 2
Run-Exe $probe 'state'
& $trayShot 'dnd-2-restored'

Section '1. Focus session (documented FocusSessionManager)'
Run-Exe $probe 'focus-start'
Start-Sleep -Seconds 2
Run-Exe $probe 'state'
& $trayShot 'dnd-3-focus-session'
Run-Exe $probe 'focus-stop'
Run-Exe $probe 'state'

# ---------------------------------------------------------------- Night light
Section '2. Night light: state'
Run-Exe $probe 'night-read'

Section '2. SetDeviceGammaRamp'
Run-Exe $probe 'gamma'

Section '2. Magnifier colour effect, then the process is killed'
# An off-white card in the middle of the screen, so the tint has something
# known to change.
$card = Start-Process powershell.exe -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-Command', @'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$f = New-Object Windows.Forms.Form
$f.FormBorderStyle = 'None'; $f.TopMost = $true; $f.StartPosition = 'CenterScreen'
$f.Size = New-Object Drawing.Size 400, 240
$f.BackColor = [Drawing.Color]::FromArgb(247, 245, 240)
[Windows.Forms.Application]::Run($f)
'@
Start-Sleep -Seconds 3
$cx = [int]($screen.Width / 2); $cy = [int]($screen.Height / 2)
Write-Host "pixel-before: $(Pixel $cx $cy)"
Shot 'mag-0-before' ($cx - 300) ($cy - 160) 600 320
$mag = Start-Process $probe -ArgumentList 'mag-hold', '60' -PassThru -NoNewWindow
Start-Sleep -Seconds 3
Write-Host "pixel-with-effect: $(Pixel $cx $cy)"
Shot 'mag-1-on' ($cx - 300) ($cy - 160) 600 320
Run-Exe $probe 'mag-get'
Stop-Process -Id $mag.Id -Force
Start-Sleep -Seconds 2
Write-Host "pixel-after-kill: $(Pixel $cx $cy)"
Shot 'mag-2-after-kill' ($cx - 300) ($cy - 160) 600 320
Run-Exe $probe 'mag-get'
Stop-Process -Id $card.Id -Force -ErrorAction SilentlyContinue

# ---------------------------------------------------------------- Identity
$kits = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*" -Directory |
    Where-Object { Test-Path (Join-Path $_.FullName 'x64\makeappx.exe') } |
    Sort-Object { [version]$_.Name } | Select-Object -Last 1
$makeappx = Join-Path $kits.FullName 'x64\makeappx.exe'
$signtool = Join-Path $kits.FullName 'x64\signtool.exe'
Write-Host "sdk tools: $($kits.FullName)"

foreach ($v in $variants) {
    $dir = "$Root\pkg\$($v.Name)"
    New-Item -ItemType Directory -Force $dir | Out-Null
    @"
<?xml version="1.0" encoding="utf-8"?>
<Package IgnorableNamespaces="uap uap3 uap10 rescap"
  xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"
  xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10"
  xmlns:uap3="http://schemas.microsoft.com/appx/manifest/uap/windows10/3"
  xmlns:uap10="http://schemas.microsoft.com/appx/manifest/uap/windows10/10"
  xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities">
  <Identity Name="KaleoDock.IdentityProbe" Publisher="$($v.Publisher)" Version="1.0.0.0" ProcessorArchitecture="neutral" />
  <Properties>
    <DisplayName>Kaleo Dock identity probe</DisplayName>
    <PublisherDisplayName>Kaleo Dock</PublisherDisplayName>
    <Logo>Assets\logo.png</Logo>
    <uap10:AllowExternalContent>true</uap10:AllowExternalContent>
  </Properties>
  <Resources><Resource Language="en-us" /></Resources>
  <Dependencies>
    <TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.19041.0" MaxVersionTested="10.0.26100.0" />
  </Dependencies>
  <Capabilities>
    <rescap:Capability Name="runFullTrust" />
    <rescap:Capability Name="unvirtualizedResources" />
    <uap3:Capability Name="userNotificationListener" />
  </Capabilities>
  <Applications>
    <Application Id="Probe" Executable="FeatureProbe.exe" uap10:TrustLevel="mediumIL" uap10:RuntimeBehavior="win32App">
      <uap:VisualElements AppListEntry="none" DisplayName="Kaleo Dock identity probe" Description="Identity probe"
        BackgroundColor="transparent" Square150x150Logo="Assets\logo.png" Square44x44Logo="Assets\logo.png" />
    </Application>
  </Applications>
</Package>
"@ | Set-Content "$dir\AppxManifest.xml" -Encoding UTF8
    & $makeappx pack /o /d $dir /nv /p "$Root\pkg\$($v.Name).msix" | Select-Object -Last 2 | Out-Host
}

Section '3. Identity: no package registered'
Run-Exe $probe 'identity'
Run-Exe $idProbe 'identity'
Run-Exe "$Root\signed\app\FeatureProbe.exe" 'identity'

Section '3. Identity: unsigned package, external location, as admin'
try {
    Add-AppxPackage -Path "$Root\pkg\unsigned.msix" -ExternalLocation "$Root\unsigned\app" -AllowUnsigned -ErrorAction Stop
    Write-Host '  register: ok'
    Get-AppxPackage KaleoDock.IdentityProbe | ForEach-Object { Write-Host "  registered: $($_.PackageFullName) signature=$($_.SignatureKind) dev=$($_.IsDevelopmentMode)" }
    Run-Exe $idProbe 'identity'
    Get-AppxPackage KaleoDock.IdentityProbe | Remove-AppxPackage
    Write-Host '  removed'
} catch {
    Write-Host "  register: failed $($_.Exception.HResult) $($_.Exception.Message)"
}

Section '3. Identity: as a standard user (not an administrator)'
$user = 'kdprobe'
$pw = 'Kd!' + [Guid]::NewGuid().ToString('N').Substring(0, 16) + 'a9Z'
net user $user $pw /add /y | Out-Null
icacls $Root /grant "${user}:(OI)(CI)M" /T /Q | Out-Null
$userScript = @'
param($Root, $Signtool)
$log = "$Root\out\user.log"
function Log($t) { Add-Content $log $t }
function Identity($exe) {
    $o = & $exe identity 2>&1
    foreach ($l in $o) { Log "  $l" }
}
$p = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
Log "user: $([Security.Principal.WindowsIdentity]::GetCurrent().Name) admin=$($p.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator))"
Log ("integrity: " + ((whoami /groups) -match 'Mandatory Label' -join ' '))
Log '-- unsigned package, external location'
try {
    Add-AppxPackage -Path "$Root\pkg\unsigned.msix" -ExternalLocation "$Root\unsigned\app" -AllowUnsigned -ErrorAction Stop
    Log '  register: ok'
    Identity "$Root\unsigned\app\FeatureProbe.exe"
    Get-AppxPackage KaleoDock.IdentityProbe | Remove-AppxPackage
} catch { Log "  register: failed $($_.Exception.HResult) $($_.Exception.Message)" }
Log '-- self-signed package, certificate trusted for this user only'
try {
    $cert = New-SelfSignedCertificate -Type Custom -Subject 'CN=Kaleo Dock Probe' -KeyUsage DigitalSignature `
        -CertStoreLocation Cert:\CurrentUser\My -TextExtension @('2.5.29.37={text}1.3.6.1.5.5.7.3.3', '2.5.29.19={text}') -ErrorAction Stop
    Copy-Item "$Root\pkg\signed.msix" "$Root\out\signed.msix" -Force
    $s = & $Signtool sign /fd SHA256 /sha1 $cert.Thumbprint /s My "$Root\out\signed.msix" 2>&1
    Log "  sign: $($s | Select-Object -Last 1)"
    try {
        Add-AppxPackage -Path "$Root\out\signed.msix" -ExternalLocation "$Root\signed\app" -ErrorAction Stop
        Log '  register before trusting: ok'
    } catch { Log "  register before trusting: failed $($_.Exception.HResult) $($_.Exception.Message.Split([Environment]::NewLine)[0])" }
    Export-Certificate -Cert $cert -FilePath "$Root\out\probe.cer" | Out-Null
    Import-Certificate -FilePath "$Root\out\probe.cer" -CertStoreLocation Cert:\CurrentUser\TrustedPeople -ErrorAction Stop | Out-Null
    Log '  trusted in CurrentUser\TrustedPeople: ok'
    try {
        Add-AppxPackage -Path "$Root\out\signed.msix" -ExternalLocation "$Root\signed\app" -ErrorAction Stop
        Log '  register after trusting: ok'
        Identity "$Root\signed\app\FeatureProbe.exe"
        Get-AppxPackage KaleoDock.IdentityProbe | Remove-AppxPackage
        Log '  removed'
    } catch { Log "  register after trusting: failed $($_.Exception.HResult) $($_.Exception.Message)" }
    Get-ChildItem Cert:\CurrentUser\TrustedPeople, Cert:\CurrentUser\My | Where-Object Thumbprint -eq $cert.Thumbprint | Remove-Item
    Log '  certificate removed'
} catch { Log "  self-signed: failed $($_.Exception.HResult) $($_.Exception.Message)" }
Log 'done'
'@
Set-Content "$Root\user-steps.ps1" $userScript -Encoding UTF8
$cred = New-Object System.Management.Automation.PSCredential $user, (ConvertTo-SecureString $pw -AsPlainText -Force)
try {
    $up = Start-Process powershell.exe -Credential $cred -LoadUserProfile -PassThru -WorkingDirectory $Root `
        -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$Root\user-steps.ps1`"", "`"$Root`"", "`"$signtool`"" -ErrorAction Stop
    if (-not $up.WaitForExit(240000)) { Write-Host '  standard user run timed out'; $up.Kill() }
} catch {
    Write-Host "  could not start as the standard user: $($_.Exception.Message)"
}
if (Test-Path "$Root\out\user.log") { Get-Content "$Root\out\user.log" | ForEach-Object { Write-Host "  $_" } } else { Write-Host '  no log from the standard user' }

Section 'Event log: side-by-side errors (last 15 minutes)'
Get-WinEvent -FilterHashtable @{ LogName = 'Application'; ProviderName = 'SideBySide'; StartTime = (Get-Date).AddMinutes(-15) } -MaxEvents 4 -ErrorAction SilentlyContinue |
    ForEach-Object { Write-Host "  $($_.Id): $($_.Message -replace '\s+', ' ')" }

Section 'Event log: AppxDeployment errors (last 10 minutes)'
Get-WinEvent -FilterHashtable @{ LogName = 'Microsoft-Windows-AppXDeploymentServer/Operational'; Level = 2; StartTime = (Get-Date).AddMinutes(-10) } -MaxEvents 12 -ErrorAction SilentlyContinue |
    ForEach-Object { Write-Host "  $($_.Id): $(($_.Message -split "`r?`n")[0])" }

net user $user /delete | Out-Null
Write-Host 'probe finished'
