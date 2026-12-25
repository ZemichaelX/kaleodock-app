# Never merged. Why WebView2's entry goes right after Microsoft's installer
# wrote it (run 51764601051): Microsoft's small installer, and ours, on a PC
# without WebView2, one way on each fresh machine. Judges nothing, says what
# it saw.
#
#   limited-online          the check's own token without administrator rights,
#                           online from the start
#   standard-online         a real standard account, online from the start
#   standard-offline-first  the same, but its first try has no line
#   elevated-online         with administrator rights
#   standard-kaleo          our installer, silent, in a real standard account
#   limited-offline-first   the check's token, first without a line
#   admin-online            a real administrator's account that nobody said
#                           Yes in: Windows' account control gives its
#                           ordinary programs the lesser token
#   admin-kaleo             our installer there, silent, first without a line
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [ValidateSet('limited-online', 'standard-online', 'standard-offline-first', 'elevated-online', 'standard-kaleo', 'limited-offline-first', 'admin-online', 'admin-kaleo')] [string]$Way
)
. $PSScriptRoot/Kaleo.ps1
. $PSScriptRoot/Win32.ps1

# The parts of installer-pages.ps1 that this needs, as they are there.
$ast = [Management.Automation.Language.Parser]::ParseFile("$PSScriptRoot/installer-pages.ps1", [ref]$null, [ref]$null)
$types = $ast.FindAll({ param($n) $n -is [Management.Automation.Language.CommandAst] -and $n.GetCommandName() -eq 'Add-Type' -and $n.Extent.Text -match 'class Pages' }, $true)
. ([scriptblock]::Create($types[0].Extent.Text))
$ast.FindAll({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -in 'Get-WebView2', 'Remove-WebView2', 'Set-Online', 'Get-MicrosoftsPrograms' }, $true) |
    ForEach-Object { . ([scriptblock]::Create($_.Extent.Text)) }
$hostsFile = "$env:WINDIR\System32\drivers\etc\hosts"
$hostsBefore = Get-Content $hostsFile -Raw

$shared = New-Item -ItemType Directory -Force (Join-Path $env:PUBLIC 'webview2-ways')
icacls $shared /grant '*S-1-5-32-545:(OI)(CI)M' | Out-Null
& 7z e $Installer "-o$shared" 'MicrosoftEdgeWebview2Setup.exe' -r -y | Out-Null
$small = Join-Path $shared 'MicrosoftEdgeWebview2Setup.exe'
if (-not (Test-Path $small)) { throw "Microsoft's small installer isn't in ours" }
Write-Host "Microsoft's small installer: $((Get-Item $small).VersionInfo.FileVersion), $((Get-AuthenticodeSignature $small).Status)"
Copy-Item $Installer (Join-Path $shared 'setup.exe')
Write-Host "EnableLUA: $((Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System').EnableLUA)"
Write-Host "WebView2 before: $(Get-WebView2)"
Remove-WebView2

$sid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$profileFolder = $env:USERPROFILE
$credential = $null
if ($Way -like 'standard-*' -or $Way -like 'admin-*') {
    $name = 'kaleostandard'
    $secret = ConvertTo-SecureString "Kd!$([guid]::NewGuid().ToString('N').Substring(0, 20))" -AsPlainText -Force
    New-LocalUser -Name $name -Password $secret -AccountNeverExpires -PasswordNeverExpires | Out-Null
    Add-LocalGroupMember -SID 'S-1-5-32-545' -Member $name -ErrorAction SilentlyContinue
    if ($Way -like 'admin-*') { Add-LocalGroupMember -SID 'S-1-5-32-544' -Member $name }
    $credential = New-Object System.Management.Automation.PSCredential("$env:COMPUTERNAME\$name", $secret)
    $sid = (Get-LocalUser $name).SID.Value
    # Its registry stays loaded as long as something of it runs.
    $stay = Start-Process "$env:SystemRoot\System32\PING.EXE" -ArgumentList '-n 3000 127.0.0.1' -Credential $credential -LoadUserProfile -WorkingDirectory $shared -WindowStyle Hidden -PassThru
    Wait-Until -TimeoutMs 60000 -What 'its registry' -Condition { Test-Path "Registry::HKEY_USERS\$sid\Software" } | Out-Null
    $profileFolder = (Get-CimInstance Win32_UserProfile | Where-Object SID -eq $sid).LocalPath
    Write-Host "An account of its own, administrator: $([bool](Get-LocalGroupMember -SID 'S-1-5-32-544' -ErrorAction SilentlyContinue | Where-Object { $_.SID.Value -eq $sid }))"
}

# Every program that Microsoft's updater knows of, for the PC and the account.
function Get-Clients {
    foreach ($place in @{ Name = 'PC'; Key = 'HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node' }, @{ Name = 'account'; Key = "HKEY_USERS\$sid\Software" }) {
        $clients = Get-Item "Registry::$($place.Key)\Microsoft\EdgeUpdate\Clients" -ErrorAction SilentlyContinue
        if (-not $clients) { "$($place.Name): no Clients"; continue }
        "$($place.Name): $((($clients.GetSubKeyNames() | ForEach-Object { $k = $clients.OpenSubKey($_); "$($_.Substring(0, 9)) $(if ($k) { $k.GetValue('pv'); $k.Dispose() })" }) -join ', '))"
    }
}
function Show-Change([Diagnostics.Stopwatch]$Clock) {
    $is = "$((Get-Clients) -join '; ') | $(Get-MicrosoftsPrograms)"
    if ($is -ne $script:was) { Write-Host ('  {0,6:N1} s {1}' -f $Clock.Elapsed.TotalSeconds, $is); $script:was = $is }
}
function Invoke-Way([string]$What, [string]$Program, [string]$Arguments) {
    Write-Host "== $What"
    $script:was = ''
    $ended = Join-Path $shared 'ended.txt'
    Remove-Item $ended -ErrorAction SilentlyContinue
    $cmd = Join-Path $shared 'run.cmd'
    $lines = @('@echo off')
    if ($credential) {
        $lines += "set `"USERPROFILE=$profileFolder`"", "set `"LOCALAPPDATA=$profileFolder\AppData\Local`"", "set `"APPDATA=$profileFolder\AppData\Roaming`"", "set `"TEMP=$profileFolder\AppData\Local\Temp`"", "set `"TMP=$profileFolder\AppData\Local\Temp`"", "set `"USERNAME=$name`""
    }
    $rights = Join-Path $shared 'rights.txt'
    $lines += "whoami /groups | findstr /C:`"Mandatory Label`" /C:`"S-1-5-32-544`" > `"$rights`"", "`"$Program`" $Arguments", "> `"$ended`" echo %errorlevel%"
    Set-Content $cmd -Value $lines -Encoding ascii
    $clock = [Diagnostics.Stopwatch]::StartNew()
    if ($credential) { $null = Start-Process $cmd -Credential $credential -LoadUserProfile -WorkingDirectory $shared -WindowStyle Hidden -PassThru }
    elseif ($Way -eq 'elevated-online') { $null = Start-Process $cmd -WindowStyle Hidden -PassThru }
    else { $null = [KaleoCi.Pages]::StartWithoutAdmin($cmd) }
    while (-not ((Test-Path $ended) -and "$(Get-Content $ended -Raw -ErrorAction SilentlyContinue)".Trim())) {
        Show-Change $clock
        if ($clock.Elapsed.TotalMinutes -gt 12) { Write-Host '  not ended after 12 minutes'; break }
        Start-Sleep -Milliseconds 50
    }
    Write-Host ('  {0,6:N1} s it ended with {1}' -f $clock.Elapsed.TotalSeconds, (Get-Content $ended -Raw -ErrorAction SilentlyContinue))
    Get-Content $rights -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "  its rights: $($_ -replace '\s+', ' ')" }
    $until = $clock.Elapsed.TotalSeconds + 20
    while ($clock.Elapsed.TotalSeconds -lt $until) { Show-Change $clock; Start-Sleep -Milliseconds 50 }
    $pv = (Get-Item "Registry::HKEY_USERS\$sid\Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" -ErrorAction SilentlyContinue)?.GetValue('pv')
    $pc = (Get-Item 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}' -ErrorAction SilentlyContinue)?.GetValue('pv')
    Write-Host "RESULT $Way, ${What}: 20 s later WebView2 is '$pv' for the account, '$pc' for the PC"
    foreach ($place in "$profileFolder\AppData\Local\Microsoft\EdgeWebView\Application", "${env:ProgramFiles(x86)}\Microsoft\EdgeWebView\Application") {
        Write-Host "  files in ${place}: $((Get-ChildItem $place -Name -ErrorAction SilentlyContinue) -join ', ')"
    }
}
try {
    if ($Way -like '*-offline-first') {
        Set-Online $false
        Invoke-Way 'offline' $small '/silent /install'
        Set-Online $true
    }
    if ($Way -eq 'admin-kaleo') {
        Set-Online $false
        Invoke-Way 'our installer, offline' (Join-Path $shared 'setup.exe') '/S'
        Set-Online $true
    }
    if ($Way -like '*-kaleo') {
        Invoke-Way 'our installer, online' (Join-Path $shared 'setup.exe') '/S'
        Write-Host "  Kaleo Dock is installed: $(Test-Path "$profileFolder\AppData\Local\Kaleo Dock\kaleo-dock.exe")"
    } else {
        Invoke-Way 'online' $small '/silent /install'
    }
} finally {
    Set-Online $true
    foreach ($log in "$profileFolder\AppData\Local\Temp\MicrosoftEdgeUpdate.log", "$env:ProgramData\Microsoft\EdgeUpdate\Log\MicrosoftEdgeUpdate.log") {
        if (-not (Test-Path $log)) { Write-Host "there is no $log"; continue }
        Write-Host "== $log"
        $day = (Get-Date).ToString('MM/dd/yy', [cultureinfo]::InvariantCulture)
        Get-Content $log | Where-Object { $_.StartsWith("[$day") -and $_ -notmatch 'Preview|WinHttp|ECSArgs|Trying|url=' } | Select-Object -First 400 | ForEach-Object { Write-Host "  $($_.Substring(0, [Math]::Min(420, $_.Length)))" }
    }
    if ($stay) { Stop-Process -Id $stay.Id -Force -ErrorAction SilentlyContinue }
}
