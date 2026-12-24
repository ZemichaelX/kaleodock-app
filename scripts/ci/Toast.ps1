# The dock's own toast: its window while it is up, and the place of one of
# its buttons, as UI Automation has it.
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
function Get-Toast {
    $toast = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock toast')
    if ($toast -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($toast)) { $toast } else { [IntPtr]::Zero }
}
function Get-ToastNames {
    $toast = Get-Toast
    if ($toast -eq [IntPtr]::Zero) { return @() }
    $all = [Windows.Automation.AutomationElement]::FromHandle($toast).FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)
    return @($all | Where-Object { $_.Current.Name })
}
function Send-ToastClick([string]$Name) {
    $script:button = $null
    Wait-Until -TimeoutMs 5000 -What "the toast's $Name" -Condition {
        $script:button = Get-ToastNames | Where-Object { $_.Current.Name -eq $Name } | Select-Object -First 1
        $null -ne $script:button
    } | Out-Null
    $r = $script:button.Current.BoundingRectangle
    $x = [int]($r.X + $r.Width / 2); $y = [int]($r.Y + $r.Height / 2)
    Move-Pointer $x $y
    Start-Sleep -Milliseconds 200
    Send-Click $x $y
}
# How many came on screen.
function Get-ToastsSince([long]$At) { [regex]::Matches((Read-LogSince $At), 'toast: shown(?! without)').Count }
# How long the first one was on screen, in seconds by the log's own times; null
# while it still is.
function Get-ToastSeconds([long]$At) {
    $lines = (Read-LogSince $At) -split "`n"
    $from = $lines | Where-Object { $_ -match 'toast: shown(?! without)' } | Select-Object -First 1
    if (-not $from) { return $null }
    $to = $lines | Select-Object -Skip ([array]::IndexOf($lines, $from) + 1) | Where-Object { $_ -match 'toast: hidden' } | Select-Object -First 1
    if (-not $to) { return $null }
    $times = foreach ($line in $from, $to) {
        if ($line -notmatch '(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d+)Z') { throw "no time in the log's line: $line" }
        [datetime]::Parse($Matches[1], [cultureinfo]::InvariantCulture)
    }
    return ($times[1] - $times[0]).TotalSeconds
}
