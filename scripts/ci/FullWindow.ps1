# A window over the whole screen with the keyboard, as a borderless game
# has it (over-all.ps1). Dot-source it after Kaleo.ps1 and Win32.ps1; end
# the window with Stop-FullWindow.
Add-Type -Namespace KaleoCi -Name FullWindow -MemberDefinition @'
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(System.IntPtr hwnd, out uint pid);
'@

function Test-FullWindowInFront($Full) {
    $owner = [uint32]0
    $front = [KaleoCi.Native]::GetForegroundWindow()
    [void][KaleoCi.FullWindow]::GetWindowThreadProcessId($front, [ref]$owner)
    if ($owner -ne $Full.Id) { return $false }
    $r = Get-WindowRect $front
    return $r.Left -le 0 -and $r.Top -le 0 -and $r.Right -ge [KaleoCi.Native]::GetSystemMetrics(0) -and $r.Bottom -ge [KaleoCi.Native]::GetSystemMetrics(1)
}

function Start-FullWindow {
    $process = Start-Process (Get-Process -Id $PID).Path -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-Sta', '-File', "`"$(Join-Path $PSScriptRoot 'over-all.ps1')`"", '-Look', 'opaque'
    $null = $process.Handle
    try {
        Wait-Until -TimeoutMs 30000 -What 'the full-screen window in front' -Condition { Test-FullWindowInFront $process } | Out-Null
    } catch { Stop-FullWindow $process; throw }
    return $process
}

function Stop-FullWindow($Full) {
    if (-not $Full.HasExited) { Stop-Process -Id $Full.Id -Force -ErrorAction SilentlyContinue; [void]$Full.WaitForExit(10000) }
}
