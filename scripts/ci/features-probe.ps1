# Research probe for docs/research-system-features.md. Three questions:
#  1. Can a user-level app switch Windows' Do Not Disturb, and read it?
#  2. Can it switch night light, or tint the screen in a way that ends with it?
#  3. Can an unsigned install give the app package identity (for the
#     notification listener) without admin rights?
# Runs in Windows PowerShell 5.1 (the Appx cmdlets). The runner's account is
# an administrator, so the switches are also tried with a non-admin token of
# the same user (runas /trustlevel:0x20000, admin group deny-only), and
# package registration as a separate standard user. Every switch is put back
# before the script ends. Screenshots are printed as PNG64 lines.
param([string]$Root = 'C:\kdprobe')

$ErrorActionPreference = 'Continue'
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type -Namespace KaleoProbe -Name Keys -MemberDefinition @'
[DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, System.UIntPtr extra);
'@
New-Item -ItemType Directory -Force $Root, "$Root\out", "$Root\pkg" | Out-Null

function Section($t) { Write-Host ''; Write-Host "=== $t ===" }

function Run-Exe([string]$Exe, [string]$Arguments, [int]$TimeoutSec = 60) {
    $psi = New-Object System.Diagnostics.ProcessStartInfo $Exe, $Arguments
    $psi.UseShellExecute = $false
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    try { $p = [System.Diagnostics.Process]::Start($psi) } catch { Write-Host "  [$Arguments] could not start: $($_.Exception.InnerException.Message)"; return }
    $out = $p.StandardOutput.ReadToEndAsync()
    $err = $p.StandardError.ReadToEndAsync()
    if (-not $p.WaitForExit($TimeoutSec * 1000)) { $p.Kill(); Write-Host "  [$Arguments] timed out"; return }
    foreach ($l in ($out.Result + $err.Result) -split "`r?`n") { if ($l) { Write-Host "  $l" } }
    Write-Host "  [$Arguments] exit=$($p.ExitCode)"
}

# Same user, non-admin token: runas /trustlevel:0x20000 (Basic user). runas
# returns at once, so the command writes its output and a marker to a file.
# Command lines here never contain double quotes.
$script:basicN = 0
function Run-Basic([string]$CommandLine, [int]$TimeoutSec = 60) {
    $script:basicN++
    $file = "$Root\out\basic-$($script:basicN).txt"
    Remove-Item $file -ErrorAction SilentlyContinue
    & runas.exe /trustlevel:0x20000 "cmd /v:on /c $CommandLine > $file 2>&1 & echo [exit=!errorlevel!] >> $file" | Out-Host
    $deadline = (Get-Date).AddSeconds($TimeoutSec)
    while ((Get-Date) -lt $deadline) {
        if ((Test-Path $file) -and ((Get-Content $file -Raw) -match '\[exit=')) { break }
        Start-Sleep -Milliseconds 300
    }
    if (Test-Path $file) { Get-Content $file | ForEach-Object { if ($_) { Write-Host "  (non-admin) $_" } } } else { Write-Host '  (non-admin) no output' }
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

# Windows' notification centre (Win+N) shows its own Do Not Disturb button.
function Shot-NotificationCentre([string]$Name) {
    [KaleoProbe.Keys]::keybd_event(0x5B, 0, 0, [UIntPtr]::Zero)
    [KaleoProbe.Keys]::keybd_event(0x4E, 0, 0, [UIntPtr]::Zero)
    [KaleoProbe.Keys]::keybd_event(0x4E, 0, 2, [UIntPtr]::Zero)
    [KaleoProbe.Keys]::keybd_event(0x5B, 0, 2, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 1500
    Shot $Name ($screen.Width - 400) 0 400 ($screen.Height - 48)
    [KaleoProbe.Keys]::keybd_event(0x1B, 0, 0, [UIntPtr]::Zero)
    [KaleoProbe.Keys]::keybd_event(0x1B, 0, 2, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 600
}

Section 'Machine'
$os = Get-CimInstance Win32_OperatingSystem
Write-Host "os: $($os.Caption) $($os.Version)"
Write-Host "user: $([Security.Principal.WindowsIdentity]::GetCurrent().Name) admin=$(([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator))"
$unlock = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock'
$devBefore = (Get-ItemProperty $unlock -ErrorAction SilentlyContinue).AllowDevelopmentWithoutDevLicense
Write-Host "developer-mode: AllowDevelopmentWithoutDevLicense=$devBefore"

$proj = Join-Path $PSScriptRoot 'FeatureProbe'
$plain = "$Root\plain\app"
dotnet publish $proj -c Release -o $plain --nologo -v q | Out-Host
$probe = "$plain\FeatureProbe.exe"
if (-not (Test-Path $probe)) { Write-Host '::error::probe did not build'; exit 1 }
icacls $Root /grant "*S-1-5-32-545:(OI)(CI)M" /T /Q | Out-Null

Section 'Non-admin token check (admin group must show Deny only)'
Run-Basic 'whoami /groups /fo list | findstr /i /c:S-1-5-32-544 /c:Attributes /c:S-1-16-'

# ---------------------------------------------------------------- DND
Section '1. Do Not Disturb: state before'
Run-Exe $probe 'state'
Shot-NotificationCentre 'dnd-0-before'

foreach ($prof in 'Microsoft.QuietHoursProfile.PriorityOnly', 'Microsoft.QuietHoursProfile.AlarmsOnly') {
    Section "1. Do Not Disturb: undocumented COM set $prof (admin token)"
    Run-Exe $probe "dnd-set $prof"
    Start-Sleep -Seconds 2
    Run-Exe $probe 'state'
    Shot-NotificationCentre "dnd-1-$($prof.Split('.')[-1])"
}
Section '1. Do Not Disturb: put back (Unrestricted)'
Run-Exe $probe 'dnd-set Microsoft.QuietHoursProfile.Unrestricted'
Start-Sleep -Seconds 2
Run-Exe $probe 'state'
Shot-NotificationCentre 'dnd-2-restored'

Section '1. Do Not Disturb: the same switch from a non-admin token'
Run-Basic "$probe dnd-set Microsoft.QuietHoursProfile.PriorityOnly"
Start-Sleep -Seconds 2
Run-Basic "$probe state"
Shot-NotificationCentre 'dnd-3-nonadmin-priority'
Run-Basic "$probe dnd-set Microsoft.QuietHoursProfile.Unrestricted"
Start-Sleep -Seconds 2
Run-Exe $probe 'state'

Section '1. Focus session (documented FocusSessionManager)'
Run-Exe $probe 'focus-start'
Run-Basic "$probe focus-start"

# ---------------------------------------------------------------- Night light
Section '2. Night light: stored state'
Run-Exe $probe 'night-read'

Section '2. SetDeviceGammaRamp (admin, then non-admin)'
Run-Exe $probe 'gamma'
Run-Basic "$probe gamma"

Section '2. Magnifier colour effect from a non-admin token, then the process is killed'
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
& runas.exe /trustlevel:0x20000 "$probe mag-hold 60" | Out-Host
Start-Sleep -Seconds 4
Write-Host "pixel-with-effect: $(Pixel $cx $cy)"
Shot 'mag-1-on-nonadmin' ($cx - 300) ($cy - 160) 600 320
Get-Process FeatureProbe -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "  killing pid $($_.Id)"; Stop-Process -Id $_.Id -Force }
Start-Sleep -Seconds 2
Write-Host "pixel-after-kill: $(Pixel $cx $cy)"
Run-Exe $probe 'mag-get'
Stop-Process -Id $card.Id -Force -ErrorAction SilentlyContinue

# ---------------------------------------------------------------- Identity
$kits = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*" -Directory |
    Where-Object { Test-Path (Join-Path $_.FullName 'x64\makeappx.exe') } |
    Sort-Object { [version]$_.Name } | Select-Object -Last 1
$makeappx = Join-Path $kits.FullName 'x64\makeappx.exe'
$signtool = Join-Path $kits.FullName 'x64\signtool.exe'
Write-Host "sdk tools: $($kits.FullName)"

$oid = 'OID.2.25.311729368913984317654407730594956997722=1'
$variants = @(
    @{ Name = 'unsigned'; Publisher = "CN=Kaleo Dock Probe, $oid" },
    @{ Name = 'signed'; Publisher = 'CN=Kaleo Dock Probe' }
)
foreach ($v in $variants) {
    # The probe build without an msix element: identity comes from starting
    # it by its AUMID, not from the exe's own manifest.
    New-Item -ItemType Directory -Force "$Root\$($v.Name)" | Out-Null
    Copy-Item $plain "$Root\$($v.Name)\app" -Recurse -Force
    New-Item -ItemType Directory -Force "$Root\$($v.Name)\app\Assets" | Out-Null
    $logo = New-Object System.Drawing.Bitmap 50, 50
    $logo.Save("$Root\$($v.Name)\app\Assets\logo.png", [System.Drawing.Imaging.ImageFormat]::Png)
    $logo.Dispose()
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
    & $makeappx pack /o /d $dir /nv /p "$Root\pkg\$($v.Name).msix" | Select-Object -Last 1 | Out-Host
}
icacls $Root /grant "*S-1-5-32-545:(OI)(CI)M" /T /Q | Out-Null

function Show-Report([string]$Label, [string]$File) {
    if (Test-Path $File) { Get-Content $File | ForEach-Object { Write-Host "  $Label $_" } } else { Write-Host "  ${Label}: no report" }
}

Section '3. Identity: no package registered'
Run-Exe $probe 'identity'

Section '3. Identity: unsigned package, external location, admin, developer mode on'
try {
    Add-AppxPackage -Path "$Root\pkg\unsigned.msix" -ExternalLocation "$Root\unsigned\app" -AllowUnsigned -ErrorAction Stop
    $pkg = Get-AppxPackage KaleoDock.IdentityProbe
    Write-Host "  register: ok $($pkg.PackageFullName) signature=$($pkg.SignatureKind)"
    $aumid = "$($pkg.PackageFamilyName)!Probe"
    Run-Exe $probe "activate $aumid identity-file $Root\out\identity-args.txt"
    Start-Process explorer.exe "shell:AppsFolder\$aumid"
    Start-Sleep -Seconds 4
    Show-Report 'by-aumid' "$Root\out\identity-args.txt"
    Show-Report 'by-shell' "$Root\out\identity-noargs.txt"
    Write-Host '  started directly from the external location:'
    Run-Exe "$Root\unsigned\app\FeatureProbe.exe" 'identity'
    $pkg | Remove-AppxPackage
    Write-Host '  removed'
} catch { Write-Host "  register: failed $($_.Exception.Message)" }

$reg = "powershell -NoProfile -Command Add-AppxPackage -Path $Root\pkg\unsigned.msix -ExternalLocation $Root\unsigned\app -AllowUnsigned; if (`$?) { 'register: ok' }"
Section '3. Identity: unsigned package registered from a non-admin token (same user), developer mode on'
Run-Basic $reg 120
$pkg = Get-AppxPackage KaleoDock.IdentityProbe
if ($pkg) {
    Run-Basic "$probe activate $($pkg.PackageFamilyName)!Probe identity-file $Root\out\identity-nonadmin.txt"
    Start-Sleep -Seconds 4
    Show-Report 'non-admin by-aumid' "$Root\out\identity-nonadmin.txt"
    $pkg | Remove-AppxPackage
}

# A separate standard user: registration only (it has no desktop to start
# the app in).
$user = 'kdprobe'
$pw = 'Kd!' + [Guid]::NewGuid().ToString('N').Substring(0, 16) + 'a9Z'
net user $user $pw /add /y | Out-Null
$cred = New-Object System.Management.Automation.PSCredential $user, (ConvertTo-SecureString $pw -AsPlainText -Force)
$userScript = @'
param($Root, $Signtool, $Phase)
$log = "$Root\out\user-$Phase.log"
function Log($t) { Add-Content $log $t }
function Try-Register($label, $path, $ext, [switch]$Unsigned) {
    try {
        if ($Unsigned) { Add-AppxPackage -Path $path -ExternalLocation $ext -AllowUnsigned -ErrorAction Stop }
        else { Add-AppxPackage -Path $path -ExternalLocation $ext -ErrorAction Stop }
        Log "  ${label}: ok"
        Get-AppxPackage KaleoDock.IdentityProbe | Remove-AppxPackage
    } catch { Log "  ${label}: failed $(($_.Exception.Message -split "`r?`n")[0])" }
}
$p = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
Log "user: $([Security.Principal.WindowsIdentity]::GetCurrent().Name) admin=$($p.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) phase=$Phase"
switch ($Phase) {
    'unsigned' {
        Try-Register 'unsigned, external location' "$Root\pkg\unsigned.msix" "$Root\unsigned\app" -Unsigned
    }
    'cert-user' {
        $cert = New-SelfSignedCertificate -Type Custom -Subject 'CN=Kaleo Dock Probe' -KeyUsage DigitalSignature `
            -CertStoreLocation Cert:\CurrentUser\My -TextExtension @('2.5.29.37={text}1.3.6.1.5.5.7.3.3', '2.5.29.19={text}')
        Copy-Item "$Root\pkg\signed.msix" "$Root\out\signed.msix" -Force
        $s = & $Signtool sign /fd SHA256 /sha1 $cert.Thumbprint /s My "$Root\out\signed.msix" 2>&1
        foreach ($l in $s) { Log "  signtool: $l" }
        Try-Register 'self-signed, not trusted' "$Root\out\signed.msix" "$Root\signed\app"
        Export-Certificate -Cert $cert -FilePath "$Root\out\probe.cer" | Out-Null
        Import-Certificate -FilePath "$Root\out\probe.cer" -CertStoreLocation Cert:\CurrentUser\TrustedPeople | Out-Null
        Log '  certificate added to CurrentUser\TrustedPeople'
        Try-Register 'self-signed, trusted for this user only' "$Root\out\signed.msix" "$Root\signed\app"
    }
    'cert-machine' {
        Try-Register 'self-signed, trusted in LocalMachine\TrustedPeople' "$Root\out\signed.msix" "$Root\signed\app"
        Get-ChildItem Cert:\CurrentUser\TrustedPeople, Cert:\CurrentUser\My | Where-Object Subject -eq 'CN=Kaleo Dock Probe' | Remove-Item
        Log '  user certificates removed'
    }
}
'@
Set-Content "$Root\user-steps.ps1" $userScript -Encoding UTF8
function Run-User([string]$Phase) {
    try {
        $up = Start-Process powershell.exe -Credential $cred -LoadUserProfile -PassThru -WorkingDirectory $Root `
            -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$Root\user-steps.ps1`"", "`"$Root`"", "`"$signtool`"", $Phase -ErrorAction Stop
        if (-not $up.WaitForExit(240000)) { Write-Host '  standard user run timed out'; $up.Kill() }
    } catch { Write-Host "  could not start as the standard user: $($_.Exception.Message)" }
    if (Test-Path "$Root\out\user-$Phase.log") { Get-Content "$Root\out\user-$Phase.log" | ForEach-Object { Write-Host "  $_" } } else { Write-Host "  no log from phase $Phase" }
    Remove-Item "$Root\out\user-$Phase.log" -ErrorAction SilentlyContinue
}

Section '3. Identity: standard user, developer mode on'
Run-User 'unsigned'

Set-ItemProperty $unlock AllowDevelopmentWithoutDevLicense 0 -Type DWord
Section '3. Identity: developer mode off'
Write-Host "  developer-mode now: $((Get-ItemProperty $unlock).AllowDevelopmentWithoutDevLicense)"
Run-User 'unsigned'
Write-Host '  non-admin token, same user:'
Run-Basic $reg 120
Get-AppxPackage KaleoDock.IdentityProbe | Remove-AppxPackage
try {
    Add-AppxPackage -Path "$Root\pkg\unsigned.msix" -ExternalLocation "$Root\unsigned\app" -AllowUnsigned -ErrorAction Stop
    Write-Host '  admin, unsigned: ok'
    Get-AppxPackage KaleoDock.IdentityProbe | Remove-AppxPackage
} catch { Write-Host "  admin, unsigned: failed $(($_.Exception.Message -split "`r?`n")[0])" }

Section '3. Identity: self-signed certificate, developer mode off'
Run-User 'cert-user'
if (Test-Path "$Root\out\probe.cer") {
    Import-Certificate -FilePath "$Root\out\probe.cer" -CertStoreLocation Cert:\LocalMachine\TrustedPeople | Out-Null
    Write-Host '  admin added the certificate to LocalMachine\TrustedPeople'
    Run-User 'cert-machine'
    Get-ChildItem Cert:\LocalMachine\TrustedPeople | Where-Object Subject -eq 'CN=Kaleo Dock Probe' | Remove-Item
    Write-Host '  machine certificate removed'
}

if ($null -eq $devBefore) { Remove-ItemProperty $unlock AllowDevelopmentWithoutDevLicense } else { Set-ItemProperty $unlock AllowDevelopmentWithoutDevLicense $devBefore -Type DWord }
net user $user /delete | Out-Null

Section 'Event log: AppxDeployment errors (last 10 minutes)'
Get-WinEvent -FilterHashtable @{ LogName = 'Microsoft-Windows-AppXDeploymentServer/Operational'; Level = 2; StartTime = (Get-Date).AddMinutes(-10) } -MaxEvents 24 -ErrorAction SilentlyContinue |
    Where-Object { $_.Message -notmatch 'Microsoft.UI.Xaml|WindowsTerminal' } |
    ForEach-Object { Write-Host "  $($_.Id): $(($_.Message -split "`r?`n")[0])" }
Write-Host 'probe finished'
