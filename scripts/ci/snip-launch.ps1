# When the Island says "Launched" for Snipping Tool: as it opens, and not as
# its window comes back from a capture (KD-695).
param([Parameter(Mandatory)] [string]$Installer, [string]$OutDir = (Join-Path $env:RUNNER_TEMP 'snip'))
. $PSScriptRoot/Kaleo.ps1
. $PSScriptRoot/Win32.ps1
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing
$null = New-Item -ItemType Directory -Force $OutDir
Add-Type -Namespace KaleoCi -Name Snip -MemberDefinition '[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, System.UIntPtr extra); [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(System.IntPtr hwnd, out uint pid);'
$Uia = [Windows.Automation.AutomationElement]; $Tree = [Windows.Automation.TreeScope]
function Save-Screen([string]$Name) {
    $w = [KaleoCi.Native]::GetSystemMetrics(0); $h = [KaleoCi.Native]::GetSystemMetrics(1)
    $b = New-Object Drawing.Bitmap $w, $h; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $g.Dispose()
    $small = New-Object Drawing.Bitmap $b, ([int]($w / 2)), ([int]($h / 2)); $b.Dispose(); $small.Save((Join-Path $OutDir "$Name.jpg"), [Drawing.Imaging.ImageFormat]::Jpeg); $small.Dispose()
}
function Get-Island {
    $h = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock Island')
    if ($h -eq [IntPtr]::Zero -or -not [KaleoCi.Native]::IsWindowVisible($h)) { return '' }
    try { (@($Uia::FromHandle($h).FindAll($Tree::Descendants, [Windows.Automation.Condition]::TrueCondition)) | ForEach-Object { $_.Current.Name } | Where-Object { $_ -match 'aunched' } | Select-Object -First 1) } catch { '' }
}
function Get-Snip { foreach ($w in $Uia::RootElement.FindAll($Tree::Children, [Windows.Automation.Condition]::TrueCondition)) { try { $p = (Get-Process -Id $w.Current.ProcessId).ProcessName; if ($p -match 'Snip|ScreenClip') { "$p/$($w.Current.ProcessId) '$($w.Current.Name)' [$($w.Current.ClassName)] $($w.Current.NativeWindowHandle)" } } catch {} } }
function Watch([string]$What, [scriptblock]$Do, [int]$Ms = 9000) {
    & $Do
    $clock = [Diagnostics.Stopwatch]::StartNew(); $last = $null; $said = @(); $shot = $false
    while ($clock.ElapsedMilliseconds -lt $Ms) {
        $now = "island '$(Get-Island)' | $((Get-Snip) -join '; ')"
        if ($now -ne $last) { $said += "$($clock.ElapsedMilliseconds) ms $now"; $last = $now }
        if (-not $shot -and $now -match "island '.+'") { $shot = $true; Save-Screen ($What -replace '\W+', '-') }
        Start-Sleep -Milliseconds 120
    }
    Write-Host "  == $What"; $said | ForEach-Object { Write-Host "     $_" }
}
function Keys([byte[]]$k) { foreach ($x in $k) { [KaleoCi.Snip]::keybd_event($x, 0, $(if ($x -eq 0x5B) { 1 } else { 0 }), [UIntPtr]::Zero); Start-Sleep -Milliseconds 30 }; [array]::Reverse($k); foreach ($x in $k) { [KaleoCi.Snip]::keybd_event($x, 0, $(if ($x -eq 0x5B) { 3 } else { 2 }), [UIntPtr]::Zero) } }
function Drag { Move-Pointer 300 300; Start-Sleep -Milliseconds 300; [KaleoCi.Native]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); foreach ($i in 1..10) { Move-Pointer (300 + 30 * $i) (300 + 20 * $i); Start-Sleep -Milliseconds 30 }; [KaleoCi.Native]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
Get-Process WWAHost, CloudExperienceHost*, UserOOBEBroker, WebExperienceHostApp -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
$dock = Install-Dock $Installer
$env:KALEO_LOG = 'debug'
$run = Start-Dock $dock
try {
    Start-Sleep -Seconds 10
    Get-Process WWAHost, CloudExperienceHost*, UserOOBEBroker, WebExperienceHostApp -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    Watch 'opened' { Start-Process 'explorer.exe' 'shell:AppsFolder\Microsoft.ScreenSketch_8wekyb3d8bbwe!App' } 15000
    Save-Screen 'after-open'
    foreach ($round in 1, 2, 3) {
        Watch "a new capture, round $round" {
            $new = $null
            foreach ($w in $Uia::RootElement.FindAll($Tree::Children, [Windows.Automation.Condition]::TrueCondition)) {
                try { if ((Get-Process -Id $w.Current.ProcessId).ProcessName -ne 'SnippingTool') { continue } } catch { continue }
                $buttons = $w.FindAll($Tree::Descendants, (New-Object Windows.Automation.PropertyCondition($Uia::ControlTypeProperty, [Windows.Automation.ControlType]::Button)))
                Write-Host "     buttons: $(($buttons | ForEach-Object { $_.Current.Name }) -join ', ')"
                $new = $buttons | Where-Object { $_.Current.Name -match '^New' } | Select-Object -First 1
                if ($new) { break }
            }
            if ($new) { $r = $new.Current.BoundingRectangle; Send-Click ([int]($r.X + $r.Width / 2)) ([int]($r.Y + $r.Height / 2)) } else { Write-Host '     no New button' }
            Start-Sleep -Milliseconds 2500; Save-Screen "capturing-$round"; Write-Host "     while capturing: $((Get-Snip) -join '; ')"; Drag
        }
        Save-Screen "after-capture-$round"
    }
    Watch 'capture by Win+Shift+S' { Keys ([byte[]](0x5B, 0x10, 0x53)); Start-Sleep -Milliseconds 2500; Drag }
    Save-Screen 'after-win-shift-s'
} finally {
    Get-Process *Snip* -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    Remove-Item Env:\KALEO_LOG -ErrorAction SilentlyContinue
    Stop-Dock $dock $run.Process
}
