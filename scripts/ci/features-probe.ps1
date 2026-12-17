# Research probe for docs/research-system-features.md. Three questions:
#  1. Can a user-level app switch Windows' Do Not Disturb, and read it?
#  2. Can it switch night light, or tint the screen in a way that ends with it?
#  3. Can an unsigned install give the app package identity (for the
#     notification listener) without admin rights?
# Runs in Windows PowerShell 5.1 (the Appx cmdlets). The runner's account is
# an administrator with UAC off, so each try is repeated with a standard-user
# token of the same user (see Run-Medium), and package registration also as a
# separate standard user. Every switch is put back
# before the script ends. Screenshots are printed as PNG64 lines.
param([string]$Root = 'C:\kdprobe')

$ErrorActionPreference = 'Continue'
$ProgressPreference = 'SilentlyContinue'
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

# Same user, standard-user token: the probe's "medium" command starts a
# command line with a restricted copy of this token (Administrators
# deny-only, no admin privileges, medium integrity), as a normal app runs.
# Output goes to a file. Command lines here never contain double quotes.
$script:mediumN = 0
function Run-Medium([string]$CommandLine, [int]$TimeoutSec = 120) {
    $script:mediumN++
    $file = "$Root\out\medium-$($script:mediumN).txt"
    Remove-Item $file -ErrorAction SilentlyContinue
    Run-Exe $probe "medium cmd /v:on /c $CommandLine > $file 2>&1 & echo [exit=!errorlevel!] >> $file" $TimeoutSec | Out-Null
    if (Test-Path $file) { Get-Content $file | ForEach-Object { if ($_) { Write-Host "  (standard token) $_" } } } else { Write-Host '  (standard token) no output' }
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

function Post-Toast([string]$Text) {
    try {
        [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null
        [Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime] | Out-Null
        $xml = New-Object Windows.Data.Xml.Dom.XmlDocument
        $xml.LoadXml("<toast><visual><binding template=`"ToastGeneric`"><text>Kaleo probe</text><text>$Text</text></binding></visual></toast>")
        $toast = New-Object Windows.UI.Notifications.ToastNotification $xml
        [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe').Show($toast)
        Write-Host "  test notification posted: $Text"
    } catch { Write-Host "  test notification: failed $($_.Exception.Message)" }
}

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

Section 'Standard token check (Administrators deny-only, Medium label)'
Run-Exe $probe 'token'
Run-Medium "$probe token"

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

Section '1. Do Not Disturb: the same switch from a standard-user token'
Run-Medium "$probe dnd-set Microsoft.QuietHoursProfile.PriorityOnly"
Start-Sleep -Seconds 2
Run-Medium "$probe state"
Shot-NotificationCentre 'dnd-3-standard-priority'
Run-Medium "$probe dnd-set Microsoft.QuietHoursProfile.Unrestricted"
Start-Sleep -Seconds 2
Run-Exe $probe 'state'

Section '1. Focus session (documented FocusSessionManager)'
Run-Exe $probe 'focus-start'
Run-Medium "$probe focus-start"

# ---------------------------------------------------------------- Night light
Section '2. Night light: stored state'
Run-Exe $probe 'night-read'

Section '2. SetDeviceGammaRamp (admin, then standard token)'
Run-Exe $probe 'gamma'
Run-Medium "$probe gamma"

Section '2. Magnifier colour effect from a standard-user token, then the process is killed'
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
$holder = Start-Process $probe -ArgumentList 'medium', $probe, 'mag-hold', '60' -PassThru -WindowStyle Hidden
Start-Sleep -Seconds 4
Write-Host "pixel-with-effect: $(Pixel $cx $cy)"
Shot 'mag-1-on-standard' ($cx - 300) ($cy - 160) 600 320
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
    # The listener's consent, as Windows stores it. A user gives it through
    # RequestAccessAsync's prompt or Settings > Privacy > Notifications; the
    # probe writes the same values to see whether the API then works for a
    # package registered this way.
    $consent = 'Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\userNotificationListener'
    foreach ($hive in 'HKLM', 'HKCU') {
        $k = Get-ItemProperty "${hive}:\$consent" -ErrorAction SilentlyContinue
        Write-Host "  consent ${hive}: Value=$($k.Value)"
    }
    $hklmBefore = (Get-ItemProperty "HKLM:\$consent" -ErrorAction SilentlyContinue).Value
    $hkcuBefore = (Get-ItemProperty "HKCU:\$consent" -ErrorAction SilentlyContinue).Value
    try {
        New-Item -Force "HKCU:\$consent\$($pkg.PackageFamilyName)" | Out-Null
        Set-ItemProperty "HKCU:\$consent\$($pkg.PackageFamilyName)" Value 'Allow'
        Set-ItemProperty "HKCU:\$consent" Value 'Allow'
        Set-ItemProperty "HKLM:\$consent" Value 'Allow'
        Post-Toast 'A test notification'
        Start-Sleep -Seconds 2
        Remove-Item "$Root\out\identity-args.txt" -ErrorAction SilentlyContinue
        Run-Exe $probe "activate $aumid identity-file $Root\out\identity-args.txt"
        Start-Sleep -Seconds 5
        Show-Report 'consent-allowed by-aumid' "$Root\out\identity-args.txt"
        Write-Host '  change event with identity:'
        Remove-Item "$Root\out\listen-identity.txt" -ErrorAction SilentlyContinue
        Run-Exe $probe "activate $aumid tofile $Root\out\listen-identity.txt listen 12"
        Start-Sleep -Seconds 4
        Post-Toast 'Posted while listening with identity'
        Start-Sleep -Seconds 12
        Show-Report 'listener (identity)' "$Root\out\listen-identity.txt"
        Write-Host '  the same, started without identity:'
        Run-Exe $probe 'identity'
    } finally {
        Remove-Item "HKCU:\$consent\$($pkg.PackageFamilyName)" -Recurse -Force -ErrorAction SilentlyContinue
        if ($null -eq $hkcuBefore) { Remove-ItemProperty "HKCU:\$consent" Value -ErrorAction SilentlyContinue } else { Set-ItemProperty "HKCU:\$consent" Value $hkcuBefore }
        if ($null -eq $hklmBefore) { Remove-ItemProperty "HKLM:\$consent" Value -ErrorAction SilentlyContinue } else { Set-ItemProperty "HKLM:\$consent" Value $hklmBefore }
    }
    Write-Host '  consent values put back'
    Write-Host '  started directly from the external location:'
    Run-Exe "$Root\unsigned\app\FeatureProbe.exe" 'identity'
    $pkg | Remove-AppxPackage
    Write-Host '  removed'
} catch { Write-Host "  register: failed $($_.Exception.Message)" }

Section '3. Listener without package identity, standard-user token'
$consent = 'Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\userNotificationListener'
$hkcuBefore = (Get-ItemProperty "HKCU:\$consent" -ErrorAction SilentlyContinue).Value
Write-Host "  consent HKCU before: Value=$hkcuBefore"
foreach ($value in 'Deny', 'Allow') {
    # What Settings > Privacy & security > Notifications writes for this user.
    Set-ItemProperty "HKCU:\$consent" Value $value
    Write-Host "  consent HKCU now: Value=$value"
    $file = "$Root\out\listen-$value.txt"
    $listener = Start-Process $probe -PassThru -WindowStyle Hidden -ArgumentList 'medium', 'cmd', '/c', "$probe listen 12 > $file 2>&1"
    Start-Sleep -Seconds 4
    Post-Toast "Posted while listening ($value)"
    $listener.WaitForExit(30000) | Out-Null
    Show-Report "listener ($value)" $file
}
Write-Host '  consent keys Windows keeps for this user:'
Get-ChildItem "HKCU:\$consent" -Recurse -ErrorAction SilentlyContinue | ForEach-Object {
    $props = Get-ItemProperty $_.PSPath
    Write-Host "    $($_.PSChildName) Value=$($props.Value) LastUsedTimeStart=$($props.LastUsedTimeStart)"
}
if ($null -eq $hkcuBefore) { Remove-ItemProperty "HKCU:\$consent" Value -ErrorAction SilentlyContinue } else { Set-ItemProperty "HKCU:\$consent" Value $hkcuBefore }
Write-Host '  consent value put back'

$reg = "powershell -NoProfile -Command `$ProgressPreference='SilentlyContinue'; Add-AppxPackage -Path $Root\pkg\unsigned.msix -ExternalLocation $Root\unsigned\app -AllowUnsigned; if (`$?) { 'register: ok' }"
Section '3. Identity: unsigned package registered from a standard-user token (same user), developer mode on'
Run-Medium $reg 120
$pkg = Get-AppxPackage KaleoDock.IdentityProbe
if ($pkg) {
    Run-Medium "$probe activate $($pkg.PackageFamilyName)!Probe identity-file $Root\out\identity-standard.txt"
    Start-Sleep -Seconds 4
    Show-Report 'standard by-aumid' "$Root\out\identity-standard.txt"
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
Write-Host '  standard-user token, same user:'
Run-Medium $reg 120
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
