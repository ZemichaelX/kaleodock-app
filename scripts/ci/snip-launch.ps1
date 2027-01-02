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
# "Let Snipping Tool turn off the screenshot border?"
function Say-No {
    foreach ($w in $Uia::RootElement.FindAll($Tree::Children, [Windows.Automation.Condition]::TrueCondition)) {
        $no = $w.FindFirst($Tree::Descendants, (New-Object Windows.Automation.AndCondition((New-Object Windows.Automation.PropertyCondition($Uia::NameProperty, 'No')), (New-Object Windows.Automation.PropertyCondition($Uia::ControlTypeProperty, [Windows.Automation.ControlType]::Button)))))
        if ($no) { Write-Host '     said No'; $no.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke(); Start-Sleep -Milliseconds 2000; return }
    }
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
    Keys ([byte[]](0x1B)); Start-Sleep -Milliseconds 700; Keys ([byte[]](0x1B)); Start-Sleep -Milliseconds 700
    # A stand-in that closes its window and opens another, as Snipping Tool does.
    $flag = Join-Path $OutDir 'open.flag'
    $app = Join-Path $OutDir 'standin.ps1'
    Set-Content $app @"
Add-Type -AssemblyName System.Windows.Forms
while (`$true) {
    while (-not (Test-Path '$flag')) { Start-Sleep -Milliseconds 50 }
    `$f = New-Object Windows.Forms.Form; `$f.Text = 'Standin'; `$f.Width = 400; `$f.Height = 300
    `$t = New-Object Windows.Forms.Timer; `$t.Interval = 50; `$t.add_Tick({ if (-not (Test-Path '$flag')) { `$f.Close() } }); `$t.Start()
    [void]`$f.ShowDialog(); `$t.Dispose(); `$f.Dispose()
}
"@
    $exe = (Get-Command powershell.exe).Source
    function New-Standin { Start-Process $exe "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$app`"" -PassThru }
    $bad = 0
    function Judge([string]$What, [bool]$Want) {
        $clock = [Diagnostics.Stopwatch]::StartNew(); $said = ''; $open = $false
        while ($clock.ElapsedMilliseconds -lt 6000) { $now = Get-Island; if ($now -match 'PowerShell' -and -not $said) { $said = $now; Save-Screen ($What -replace '\W+', '-') }; if ([KaleoCi.Native]::FindWindowW([NullString]::Value, 'Standin') -ne [IntPtr]::Zero) { $open = $true }; Start-Sleep -Milliseconds 80 }
        $ok = $open -and ([bool]$said -eq $Want); if (-not $ok) { $script:bad++ }
        Write-Host "$(if ($ok) { '  ok  ' } else { '  FAIL' }) $What`: window open $open, the Island said '$said', wanted $(if ($Want) { 'launched' } else { 'nothing' })"
    }
    Set-Content $flag 1; $p = New-Standin; Wait-Until -TimeoutMs 30000 -What 'the stand-in' -Condition { [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Standin') -ne [IntPtr]::Zero } | Out-Null; Judge 'first start' $true
    Remove-Item $flag; Start-Sleep -Seconds 2; Set-Content $flag 1; Judge 'window back after 2 s' $false
    Remove-Item $flag; Start-Sleep -Seconds 25; Set-Content $flag 1; Judge 'window back after 25 s, same process' $false
    Stop-Process $p -Force; Start-Sleep -Seconds 3; $p = New-Standin; Judge 'another process after 3 s' $false
    Stop-Process $p -Force; Start-Sleep -Seconds 25; $p = New-Standin; Judge 'started again after 25 s' $true
    Stop-Process $p -Force; Remove-Item $flag
    Write-Host "  stand-in: $bad wrong"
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
            if ($new) { $new.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke() } else { Write-Host '     no New button' }
            Start-Sleep -Milliseconds 1500; Say-No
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
