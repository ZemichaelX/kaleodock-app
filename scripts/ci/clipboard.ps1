# Clipboard history on a real Windows desktop (owner, 2026-12-22,
# docs/decisions.md): what the user copies is in the dock's memory and
# nowhere else. The installed dock runs with the widget at L on the desktop
# while texts with a marker of this run are copied, then:
#   1. the widget shows them (or the rest would prove nothing);
#   2. what an app marks as not for clipboard histories, and what is copied
#      while it is paused, isn't kept;
#   3. the marker is in no file of %LOCALAPPDATA%\KaleoDock, logs and the
#      WebView2 profile included, while the dock runs and after Quit;
#   4. after Clear, and after a restart, the widget has none of them.
# The search is tried on a file that has the marker first. Exits non-zero
# on any failure.
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$OutDir
)
. "$PSScriptRoot\Kaleo.ps1"
. "$PSScriptRoot\Win32.ps1"
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

Add-Type -TypeDefinition @'
using System;
using System.IO;
using System.Text;
namespace KaleoCi {
    public static class Marker {
        // Whether a file has the text in it, as UTF-8 or as UTF-16. Read as
        // others write to it.
        public static bool In(string path, string text) {
            byte[] bytes;
            using (var file = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete))
            using (var copy = new MemoryStream()) { file.CopyTo(copy); bytes = copy.ToArray(); }
            return bytes.AsSpan().IndexOf(Encoding.UTF8.GetBytes(text)) >= 0
                || bytes.AsSpan().IndexOf(Encoding.Unicode.GetBytes(text)) >= 0;
        }
    }
    public static class Holder {
        [System.Runtime.InteropServices.DllImport("user32.dll")] static extern IntPtr GetOpenClipboardWindow();
        [System.Runtime.InteropServices.DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
        [System.Runtime.InteropServices.DllImport("user32.dll")] static extern bool OpenClipboard(IntPtr owner);
        [System.Runtime.InteropServices.DllImport("user32.dll")] static extern bool CloseClipboard();
        [System.Runtime.InteropServices.DllImport("ole32.dll")] public static extern int OleFlushClipboard();
        // The process whose window has the clipboard open: 0 when it is free,
        // -1 when that process is gone, -2 when it was opened without a
        // window, which Windows doesn't name.
        public static long Pid() {
            var hwnd = GetOpenClipboardWindow();
            if (hwnd == IntPtr.Zero) {
                if (!OpenClipboard(IntPtr.Zero)) return -2;
                CloseClipboard();
                return 0;
            }
            uint pid;
            return GetWindowThreadProcessId(hwnd, out pid) == 0 ? -1 : pid;
        }
    }
}
'@

$Uia = [Windows.Automation.AutomationElement]
$Tree = [Windows.Automation.TreeScope]
$marker = "kaleo-marker-$([guid]::NewGuid().ToString('N'))"
$dock = $null
$process = $null

function Assert([bool]$Condition, [string]$Message) { if (-not $Condition) { throw $Message } }

# The names of everything on the widgets' page.
function Get-WidgetNames {
    $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock widgets')
    if ($hwnd -eq [IntPtr]::Zero) { return @() }
    return @($Uia::FromHandle($hwnd).FindAll($Tree::Descendants, [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name })
}

function Test-Shown([string]$Text) { @(Get-WidgetNames | Where-Object { $_ -like "*$Text*" }).Count -gt 0 }

function Wait-Shown([string]$Text) {
    Wait-Until -TimeoutMs 20000 -What "the widget to show $Text" -Condition { Test-Shown $Text } | Out-Null
}

function Invoke-WidgetButton([string]$Pattern) {
    $button = New-Object Windows.Automation.PropertyCondition($Uia::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
    $script:found = $null
    Wait-Until -TimeoutMs 10000 -What "the widget's button $Pattern" -Condition {
        $hwnd = [KaleoCi.Native]::FindWindowW([NullString]::Value, 'Kaleo Dock widgets')
        if ($hwnd -eq [IntPtr]::Zero) { return $false }
        $script:found = $Uia::FromHandle($hwnd).FindAll($Tree::Descendants, $button) |
            Where-Object { $_.Current.Name -match $Pattern -and $_.Current.IsEnabled } | Select-Object -First 1
        $null -ne $script:found
    } | Out-Null
    $script:found.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
}

# Copies a text; with a format's name, with that beside it (a number, 0), as
# password managers do.
function Copy-Text([string]$Text, [string]$Format = '') {
    $data = New-Object Windows.Forms.DataObject
    $data.SetText($Text, [Windows.Forms.TextDataFormat]::UnicodeText)
    if ($Format) { $data.SetData($Format, $false, [IO.MemoryStream]::new([byte[]](0, 0, 0, 0))) }
    # Another app may hold the clipboard open for a moment, as any app's copy
    # can meet. Each failed try names who holds it: Kaleo holding it fails at
    # once, since then other apps' copies would fail for users too.
    $tries = 0
    while ($true) {
        try { [Windows.Forms.Clipboard]::SetDataObject($data, $true, 1, 0); break }
        catch {
            $tries++
            $holder = Get-ClipboardHolder
            Write-Host "  copy try $tries did not get the clipboard: $holder"
            Assert ($holder -notlike 'Kaleo Dock*') "Kaleo Dock holds the clipboard open, so another app's copy failed: $holder"
            if ($tries -ge 50) { throw "the clipboard stayed open for 5 s: $holder" }
            Start-Sleep -Milliseconds 100
        }
    }
    Write-Host "  copied$(if ($Format) { " with $Format" })$(if ($tries) { " after $tries tries" })"
}

# Who has the clipboard open: Kaleo Dock (the dock, its watchdog or one of
# its web view processes), another process, or nobody by now.
function Get-ClipboardHolder {
    $id = [KaleoCi.Holder]::Pid()
    if ($id -eq 0) { return 'nobody by the time it was asked' }
    if ($id -eq -2) { return 'a process that opened it without a window' }
    if ($id -lt 0) { return 'a window whose process could not be read' }
    $all = @(Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, Name)
    $kaleo = @($all | Where-Object { $_.Name -like 'kaleo-*' } | ForEach-Object { $_.ProcessId })
    $seen = @{}
    $at = $all | Where-Object { $_.ProcessId -eq $id } | Select-Object -First 1
    $name = if ($at) { $at.Name } else { 'gone' }
    while ($at -and -not $seen[$at.ProcessId]) {
        if ($kaleo -contains $at.ProcessId) { return "Kaleo Dock (process $id, $name)" }
        $seen[$at.ProcessId] = $true
        $at = $all | Where-Object { $_.ProcessId -eq $at.ParentProcessId } | Select-Object -First 1
    }
    return "another process ($id, $name)"
}

# The text on the clipboard. GetText only asks once it is free: it would
# itself wait a second for it without answering anyone, and an app that is
# writing may be waiting for an answer from this one, which copied last.
# Tried for 2 s, naming who has it. Kaleo may have it for the moment it
# writes, not still 100 ms later: other apps' copies would fail then.
function Get-ClipText {
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $before = ''
    while ($true) {
        $holder = Get-ClipboardHolder
        if ($holder -like 'nobody*') {
            try { return [Windows.Forms.Clipboard]::GetText() }
            catch { $holder = "$(Get-ClipboardHolder) (GetText: $($_.Exception.InnerException.Message))" }
        }
        Write-Host "  the clipboard could not be read after $($sw.ElapsedMilliseconds) ms: $holder"
        Assert (-not ($holder -like 'Kaleo Dock*' -and $before -like 'Kaleo Dock*')) "Kaleo Dock keeps the clipboard open: $holder"
        if ($sw.ElapsedMilliseconds -ge 2000) { throw "the clipboard could not be read for 2 s: $holder" }
        $before = $holder
        Start-Sleep -Milliseconds 100
    }
}

# Every file under a folder that has the marker. A file that can't be read
# (WebView2 locks a few while it runs) is named, and fails with $All.
function Find-Marker([string]$Folder, [bool]$All) {
    $files = @(Get-ChildItem $Folder -File -Recurse -Force -ErrorAction SilentlyContinue)
    $unread = 0
    $found = foreach ($file in $files) {
        try { if ([KaleoCi.Marker]::In($file.FullName, $marker)) { $file.FullName } }
        catch {
            # Gone since the list was made is not unread.
            if (Test-Path $file.FullName) {
                $unread++
                Write-Host "  not read: $($file.FullName) ($($_.Exception.InnerException.Message))"
            }
        }
    }
    Write-Host "  searched $($files.Count) files in $Folder, $unread not read"
    if ($All) { Assert ($unread -eq 0) "$unread files could not be read" }
    return @($found)
}

function Assert-NoMarker([string]$When, [bool]$All = $false) {
    Assert ((Get-ChildItem $script:DataDir -File -Recurse -Force -ErrorAction SilentlyContinue).Count -gt 10) "the data folder should have files to search $When"
    $found = @(Find-Marker $script:DataDir $All)
    Assert ($found.Count -eq 0) "a copied text is on the disk ${When}: $($found -join ', ')"
    Write-Host "  no copied text on the disk $When"
}

function Start-ClipDock {
    $script:process = (Start-Dock $script:dock).Process
    # The widgets sit under every app, the runner's terminal included.
    (New-Object -ComObject Shell.Application).MinimizeAll()
    Wait-Shown 'Search clips'
}

try {
    # The search finds what it should.
    $control = Join-Path $OutDir 'control'
    New-Item -ItemType Directory -Force -Path $control | Out-Null
    [IO.File]::WriteAllText((Join-Path $control 'utf8.txt'), "before $marker after")
    [IO.File]::WriteAllText((Join-Path $control 'utf16.txt'), "before $marker after", [Text.Encoding]::Unicode)
    [IO.File]::WriteAllText((Join-Path $control 'other.txt'), 'before after')
    Assert (@(Find-Marker $control $true).Count -eq 2) 'the search should find the marker in two of three files'
    Remove-Item $control -Recurse

    Write-Host "Installing $Installer"
    Start-Process -FilePath $Installer -ArgumentList '/S' -Wait
    $script:dock = Find-InstalledDock
    # A first start leaves the settings to add the widget to.
    $first = Start-Dock $script:dock
    $settingsFile = Join-Path $script:DataDir 'settings.json'
    Wait-Until -TimeoutMs 15000 -What 'settings.json' -Condition { Test-Path $settingsFile } | Out-Null
    Stop-Dock $script:dock $first.Process
    $settings = Get-Content $settingsFile -Raw | ConvertFrom-Json
    $settings.widgets.items = @([pscustomobject]@{ id = 1; kind = 'clipboardHistory'; size = 'L'; x = 24; y = 24 })
    Set-Content -Path $settingsFile -Value ($settings | ConvertTo-Json -Depth 8) -Encoding utf8NoBOM

    # Copied before the dock starts: not its business.
    Copy-Text "$marker before"
    Start-ClipDock
    Copy-Text "$marker one"
    Wait-Shown "$marker one"
    Assert (-not (Test-Shown "$marker before")) 'what was copied before the dock started should not be there'

    # An app may promise a text and hand it over a moment later, as Office and
    # .NET do. A dock that asks for it in between has the clipboard open until
    # the app answers, and the app's copy fails. This thread answers nobody
    # while it sleeps, as an app doesn't between two tries.
    $promise = New-Object Windows.Forms.DataObject
    $promise.SetText("$marker promised", [Windows.Forms.TextDataFormat]::UnicodeText)
    [Windows.Forms.Clipboard]::SetDataObject($promise, $false, 50, 100)
    [Threading.Thread]::Sleep(1000)
    $holder = Get-ClipboardHolder
    $flushed = [KaleoCi.Holder]::OleFlushClipboard()
    Assert ($holder -notlike 'Kaleo Dock*') "Kaleo Dock holds the clipboard open while an app still owes its copy: $holder"
    Assert ($flushed -eq 0) ("a copy handed over a second after it was promised should not fail (0x{0:X8}; the clipboard was held by $holder)" -f $flushed)
    Wait-Shown "$marker promised"
    Write-Host '  a copy handed over later works, and is kept'

    foreach ($format in 'ExcludeClipboardContentFromMonitorProcessing', 'CanIncludeInClipboardHistory') {
        Copy-Text "$marker secret $format" $format
        # The dock reads a copy once the clipboard has been still for a moment
        # (listen.rs: about 2 s at most): it has seen this one before the next.
        Start-Sleep -Seconds 3
        # A text copied after it shows that Windows' word of it has come.
        Copy-Text "$marker after $format"
        Wait-Shown "$marker after $format"
        Assert (-not (Test-Shown "$marker secret")) "a text with $format should not be kept"
    }

    Invoke-WidgetButton '^Pause$'
    Wait-Shown 'Paused'
    Copy-Text "$marker paused"
    Start-Sleep -Seconds 3
    Invoke-WidgetButton '^Resume$'
    # The press only reaches the page: the app resumes a moment later, and a
    # copy from before that counts as made while paused. Pause is back once it has.
    Wait-Until -TimeoutMs 5000 -What 'the history to resume' -Condition { @(Get-WidgetNames) -ccontains 'Pause' } | Out-Null
    Copy-Text "$marker resumed"
    Wait-Shown "$marker resumed"
    Assert (-not (Test-Shown "$marker paused")) 'what was copied while paused should not be there'

    # Pressed in the widget it is on the clipboard again, whole.
    Invoke-WidgetButton "^Copy $marker one, "
    # This thread copied last and answers nobody for a second, as an app that is
    # busy: Kaleo has to wait for it with the clipboard closed (clipboard.rs).
    [Threading.Thread]::Sleep(1000)
    Wait-Until -TimeoutMs 5000 -What 'the first text on the clipboard' -Condition { (Get-ClipText) -eq "$marker one" } | Out-Null
    $written = Select-String -Path $script:LogFile -Pattern 'clipboard: written.* held=(\d+)' | Select-Object -Last 1
    Assert ($null -ne $written) 'the log should say that Kaleo Dock wrote the clipboard'
    $held = [int]$written.Matches[0].Groups[1].Value
    Write-Host "  Kaleo Dock had the clipboard open for $held ms to write it"
    Assert ($held -lt 250) "Kaleo Dock had the clipboard open for $held ms to write a text"

    # Long enough for WebView2 to write its profile.
    Start-Sleep -Seconds 10
    Assert-NoMarker 'while the dock runs'

    # A page that crashes leaves a dump of its memory here (clips/mod.rs).
    # The folder is WebView2's: this fails if it ever moves.
    $reports = Join-Path $script:DataDir 'WebView2/EBWebView/Crashpad/reports'
    Assert (Test-Path $reports) "WebView2 should keep its crash dumps in $reports"
    $dump = Join-Path $reports 'kaleo-ci.dmp'
    Set-Content -Path $dump -Value "$marker dump"
    Copy-Text "$marker two"
    Wait-Shown "$marker two"
    Assert (-not (Test-Path $dump)) 'a crash dump should go with the next copy'

    Invoke-WidgetButton '^Clear$'
    Invoke-WidgetButton 'Press again'
    Wait-Until -TimeoutMs 5000 -What 'the texts cleared' -Condition { -not (Test-Shown $marker) } | Out-Null

    Copy-Text "$marker last"
    Wait-Shown "$marker last"
    Stop-Dock $script:dock $process
    # WebView2's processes end a moment after the dock and let go of their files.
    Wait-Until -TimeoutMs 30000 -What 'WebView2 to end' -Condition {
        @(Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe'" | Where-Object CommandLine -like "*$($script:DataDir)*").Count -eq 0
    } | Out-Null
    Assert-NoMarker 'after Quit' $true

    Start-ClipDock
    Copy-Text 'something else'
    Wait-Shown 'something else'
    Assert (-not (Test-Shown $marker)) 'after a restart none of the texts should be there'
    Stop-Dock $script:dock $process
    $verdict = 'PASS: the texts were shown, those marked or copied while paused were not, and none is in any file of the data folder'
} catch {
    $verdict = "FAIL: $_"
    Write-Host "::error::$verdict"
    Write-Host $_.ScriptStackTrace
    Get-WidgetNames | ForEach-Object { Write-Host "  widget: $_" }
    if (Test-Path $script:LogFile) { Get-Content $script:LogFile -Tail 60 | ForEach-Object { Write-Host "  log: $_" } }
} finally {
    [Windows.Forms.Clipboard]::Clear()
    Get-Process kaleo-dock -ErrorAction SilentlyContinue | Stop-Process -Force
}
Write-Host $verdict
if ($env:GITHUB_STEP_SUMMARY) { "### Clipboard history`n`n$verdict`n" | Out-File -Append $env:GITHUB_STEP_SUMMARY }
$verdict | Set-Content (Join-Path $OutDir 'clipboard.txt')
if ($verdict.StartsWith('FAIL')) { exit 1 }
