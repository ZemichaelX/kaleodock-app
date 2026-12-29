# The dock's own toast: its window while it is up, and the place of one of
# its buttons, as UI Automation has it.
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
# The first use of UI Automation in a script starts it, whatever window it is
# asked about. Both slow looks at a toast so far were such a first use: about
# 10 s in run 51793807572 and 5.4 s in run 51821602055, and later toasts of
# the same jobs were read in time. Whether the start is what took so long
# isn't proven, so it is spent and timed here, on the desktop, which is no
# window of Kaleo's. Fast here and slow at the first toast all the same, then
# it is the toast. A toast's limits are as they were.
function Start-UiAutomation {
    $took = [Diagnostics.Stopwatch]::StartNew()
    $desktop = [Windows.Automation.AutomationElement]::FromHandle([KaleoCi.Native]::FindWindowW('Progman', [NullString]::Value))
    $from = $took.ElapsedMilliseconds
    $all = $desktop.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)
    Write-Host "UI Automation, its first use here, on the desktop: $($took.ElapsedMilliseconds) ms ($from ms to get the window, $($all.Count) parts)"
}
function Get-Toast {
    $toast = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock toast')
    if ($toast -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($toast)) { $toast } else { [IntPtr]::Zero }
}
# A look that takes long is said, with what it saw: in run 51793807572 the
# job's first one took about 10 s and came back after the toast had gone.
function Get-ToastNames {
    $toast = Get-Toast
    if ($toast -eq [IntPtr]::Zero) { return @() }
    $took = [Diagnostics.Stopwatch]::StartNew()
    $window = [Windows.Automation.AutomationElement]::FromHandle($toast)
    $from = $took.ElapsedMilliseconds
    $all = $window.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)
    $found = $took.ElapsedMilliseconds
    $named = @($all | Where-Object { $_.Current.Name })
    if ($took.ElapsedMilliseconds -gt 1000) {
        Write-Host "  a look at the toast took $($took.ElapsedMilliseconds) ms ($from ms to get the window, $found ms to find $($all.Count) parts): $(@($named | ForEach-Object { $_.Current.Name }) -join ' | '); on screen after it: $((Get-Toast) -ne [IntPtr]::Zero)"
    }
    return $named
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
