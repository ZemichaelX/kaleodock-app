# Compiles the C# the CI scripts load: every Add-Type call in scripts/ci
# that builds code (-Path, -TypeDefinition, -MemberDefinition), each in a
# fresh pwsh as the script itself runs it, with $PSScriptRoot set to this
# folder. Add-Type takes a compiler warning as an error, so a file that
# doesn't compile fails here in seconds, not in the first second of every
# Windows job after the build (Quiet.cs, run 51468707648: CS9191).
#
# On Windows every call is compiled. Elsewhere a call that needs a
# Windows-only assembly (Windows Forms, UI Automation, WPF) is listed as
# not compiled here; the same check runs first in the Windows build job.
param([string]$Dir = $PSScriptRoot)
$ErrorActionPreference = 'Stop'

$windowsOnly = 'System\.Windows\.Forms|UIAutomation|PresentationCore|PresentationFramework|WindowsBase'
$pwsh = (Get-Process -Id $PID).Path
$calls = foreach ($file in Get-ChildItem $Dir -Filter *.ps1) {
    $tokens = $null
    $errors = $null
    $ast = [System.Management.Automation.Language.Parser]::ParseFile($file.FullName, [ref]$tokens, [ref]$errors)
    $ast.FindAll({
            param($node)
            $node -is [System.Management.Automation.Language.CommandAst] -and
            $node.GetCommandName() -eq 'Add-Type' -and
            @($node.CommandElements | Where-Object {
                    $_ -is [System.Management.Automation.Language.CommandParameterAst] -and
                    $_.ParameterName -in 'Path', 'TypeDefinition', 'MemberDefinition', 'LiteralPath'
                }).Count -gt 0
        }, $true) | ForEach-Object {
        [pscustomobject]@{ File = $file.Name; Line = $_.Extent.StartLineNumber; Text = $_.Extent.Text }
    }
}

$failed = @()
$compiled = 0
$notHere = @()
$skipped = @()
foreach ($call in $calls) {
    $where = "$($call.File):$($call.Line)"
    $vars = @([regex]::Matches($call.Text, '\$(\w+)') | ForEach-Object { $_.Groups[1].Value } | Where-Object { $_ -ne 'PSScriptRoot' } | Select-Object -Unique)
    if ($vars.Count) {
        $skipped += "$where (uses `$$($vars -join ', $'))"
        continue
    }
    if (-not $IsWindows -and $call.Text -match $windowsOnly) {
        $notHere += $where
        continue
    }
    # The scripts load these assemblies before their own Add-Type calls.
    $preload = if ($IsWindows) { 'Add-Type -AssemblyName System.Drawing, System.Windows.Forms; ' } else { '' }
    $script = "`$PSScriptRoot = '$($Dir -replace "'", "''")'; $preload$($call.Text)"
    $out = & $pwsh -NoProfile -NonInteractive -Command $script 2>&1 | Out-String
    if ($LASTEXITCODE -ne 0 -or $out -match 'error CS\d+|Cannot add type|Add-Type') {
        $failed += "$where`n$($out.Trim())"
    } else {
        $compiled++
    }
}

Write-Host "$compiled Add-Type calls compile."
if ($notHere.Count) { Write-Host "Not compiled here (Windows-only assemblies): $($notHere -join ', ')" }
if ($skipped.Count) { Write-Host "Not compiled (a value known only when the script runs): $($skipped -join '; ')" }
if ($failed.Count) {
    foreach ($f in $failed) { Write-Host "::error::$($f -replace "`r?`n", ' | ')" }
    throw "$($failed.Count) Add-Type calls don't compile"
}
