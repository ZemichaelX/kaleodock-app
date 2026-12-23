param([Parameter(Mandatory)] [string]$Installer)
. $PSScriptRoot/Kaleo.ps1
. $PSScriptRoot/Win32.ps1
Add-Type -Namespace KaleoCi -Name Probe -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool IsHungAppWindow(System.IntPtr h);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern System.IntPtr SendMessageTimeoutW(System.IntPtr hwnd, uint msg, System.UIntPtr w, System.IntPtr l, uint flags, uint timeout, out System.UIntPtr result);
'@
Start-Process $Installer -ArgumentList '/S' -Wait
$dock = Find-InstalledDock
foreach ($entry in 'Widgets', 'Settings') {
    Write-Host "== $entry, a fresh dock"
    $run = Start-Dock $dock
    try {
        Start-Sleep 5
        $at = Get-DockEmptyPoint
        $items = Open-ContextMenu $at.X $at.Y
        Write-Host "  - entries $($items.Count); has $entry`: $($items -contains $entry)"
        $m = Get-WindowRect (Get-MenuWindow)
        Write-Host "  - menu $($m.Left),$($m.Top) to $($m.Right),$($m.Bottom)"
        $since = Get-LogLength
        $name = $items | Where-Object { $_ -like "$entry*" } | Select-Object -First 1
        # By the keyboard and Enter: the row can be off the screen.
        $row = Get-MenuRows | Where-Object { $_.Current.Name -eq $name } | Select-Object -First 1
        $sw = [Diagnostics.Stopwatch]::StartNew()
        try { Invoke-MenuItem $name } catch { Write-Host "  - note $($_.Exception.Message)" }
        $seen = $null
        while ($sw.ElapsedMilliseconds -lt 12000) {
            $w = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock settings')
            if ($null -eq $seen -and $w -ne [IntPtr]::Zero) { $seen = $sw.ElapsedMilliseconds; Write-Host "  - window exists after $seen ms" }
            if ($w -ne [IntPtr]::Zero -and [KaleoCi.Native]::IsWindowVisible($w)) { Write-Host "  - VISIBLE after $($sw.ElapsedMilliseconds) ms"; break }
            Start-Sleep -Milliseconds 50
        }
        $h = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock')
        $r = [UIntPtr]::Zero
        $answers = [KaleoCi.Probe]::SendMessageTimeoutW($h, 0, [UIntPtr]::Zero, [IntPtr]::Zero, 2, 3000, [ref]$r)
        Write-Host "  - at $($sw.ElapsedMilliseconds) ms: window $w, visible $([KaleoCi.Native]::IsWindowVisible($w)), dock answers $answers, hung $([KaleoCi.Probe]::IsHungAppWindow($h))"
        (Read-LogSince $since) -split "`n" | Select-Object -First 40 | ForEach-Object { Write-Host "  - log $($_.Trim())" }
    } catch { Write-Host "  FAIL $($_.Exception.Message)" }
    finally { try { Stop-Dock $dock $run.Process } catch { Write-Host "  FAIL quit: $($_.Exception.Message)"; $run.Process.Kill() }; Start-Sleep 3 }
}
