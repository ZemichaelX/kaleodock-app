# Parses every PowerShell script under scripts/ (CI and release) and fails
# on any parse error, so a typo in a script fails Checks in a minute rather
# than a Windows job after the build. Runs on Linux and Windows.
#
# And on a silent install a script starts by itself: its exit code would
# go unread again. Install-Dock in Kaleo.ps1 is for that.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$scripts = @(Get-ChildItem -Path (Join-Path $root 'scripts') -Recurse -Include '*.ps1', '*.psm1')
$failed = 0
foreach ($script in $scripts) {
    $tokens = $null
    $errors = $null
    $tree = [System.Management.Automation.Language.Parser]::ParseFile($script.FullName, [ref]$tokens, [ref]$errors)
    foreach ($err in $errors) {
        $failed++
        $where = $err.Extent.StartScriptPosition
        Write-Host "::error file=$($script.FullName.Substring($root.Length + 1)),line=$($where.LineNumber),col=$($where.ColumnNumber)::$($err.Message)"
    }
    # Of two functions with one name the later one runs, without a word.
    foreach ($twice in $tree.EndBlock.Statements | Where-Object { $_ -is [System.Management.Automation.Language.FunctionDefinitionAst] } | Group-Object Name | Where-Object Count -gt 1) {
        $failed++
        Write-Host "::error file=$($script.FullName.Substring($root.Length + 1)),line=$($twice.Group[-1].Extent.StartLineNumber)::two functions are called $($twice.Name)"
    }
    foreach ($call in $tree.FindAll({ param($n) $n -is [System.Management.Automation.Language.CommandAst] -and $n.GetCommandName() -eq 'Start-Process' }, $true)) {
        if ("$call" -notmatch '\$(\S+\.)?(Installer|Older|Newer|setup)\b' -or "$call" -notmatch "'/S\b") { continue }
        $function = $call
        while ($function -and $function -isnot [System.Management.Automation.Language.FunctionDefinitionAst]) { $function = $function.Parent }
        if ($function -and $function.Name -eq 'Install-Dock') { continue }
        # Started to be watched while it runs, and judged once it has ended.
        if ("$tree" -match 'Confirm-Install') { continue }
        $failed++
        Write-Host "::error file=$($script.FullName.Substring($root.Length + 1)),line=$($call.Extent.StartLineNumber)::a silent install whose exit code nobody reads: use Install-Dock (Kaleo.ps1)"
    }
}
if ($failed -gt 0) { throw "$failed error(s) in $($scripts.Count) script(s)" }
Write-Host "$($scripts.Count) scripts parse."
