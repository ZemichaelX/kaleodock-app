# Parses every PowerShell script under scripts/ (CI and release) and fails
# on any parse error, so a typo in a script fails Checks in a minute rather
# than a Windows job after the build. Runs on Linux and Windows.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$scripts = @(Get-ChildItem -Path (Join-Path $root 'scripts') -Recurse -Include '*.ps1', '*.psm1')
$failed = 0
foreach ($script in $scripts) {
    $tokens = $null
    $errors = $null
    [void][System.Management.Automation.Language.Parser]::ParseFile($script.FullName, [ref]$tokens, [ref]$errors)
    foreach ($err in $errors) {
        $failed++
        $where = $err.Extent.StartScriptPosition
        Write-Host "::error file=$($script.FullName.Substring($root.Length + 1)),line=$($where.LineNumber),col=$($where.ColumnNumber)::$($err.Message)"
    }
}
if ($failed -gt 0) { throw "$failed parse error(s) in $($scripts.Count) script(s)" }
Write-Host "$($scripts.Count) scripts parse."
