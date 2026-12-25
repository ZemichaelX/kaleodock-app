# A test app with a tray icon, for scripts/ci/tray-icons.ps1. It logs each
# click Windows forwards to its icon ("click Left", "click Right") to $Log.
# A file "$Log.rename" holding a tooltip renames the icon; "$Log.picture"
# gives it another picture; "$Log.white" a flat white one, as apps draw
# for Windows 10's dark taskbar; "$Log.stop" ends it. Run it with -STA: the icon needs a message loop.
param(
    [Parameter(Mandatory)] [string]$Log,
    [Parameter(Mandatory)] [string]$Tip
)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$icon = New-Object Windows.Forms.NotifyIcon
$icon.Icon = [Drawing.SystemIcons]::Information
$icon.Text = $Tip
$icon.add_MouseClick({ param($source, $click) Add-Content -Path $Log -Value "click $($click.Button)" })
$icon.Visible = $true
Add-Content -Path $Log -Value 'ready'
$timer = New-Object Windows.Forms.Timer
$timer.Interval = 250
$timer.add_Tick({
    if (Test-Path "$Log.rename") {
        $icon.Text = (Get-Content "$Log.rename" -Raw).Trim()
        Remove-Item "$Log.rename"
        Add-Content -Path $Log -Value 'renamed'
    }
    if (Test-Path "$Log.picture") {
        $icon.Icon = [Drawing.SystemIcons]::Warning
        Remove-Item "$Log.picture"
        Add-Content -Path $Log -Value 'repainted'
    }
    if (Test-Path "$Log.white") {
        $bitmap = New-Object Drawing.Bitmap 32, 32
        $graphics = [Drawing.Graphics]::FromImage($bitmap)
        $graphics.SmoothingMode = 'AntiAlias'
        $graphics.Clear([Drawing.Color]::Transparent)
        $graphics.FillEllipse([Drawing.Brushes]::White, 4, 4, 24, 24)
        $graphics.Dispose()
        $icon.Icon = [Drawing.Icon]::FromHandle($bitmap.GetHicon())
        Remove-Item "$Log.white"
        Add-Content -Path $Log -Value 'whitened'
    }
    if (Test-Path "$Log.stop") {
        $timer.Stop()
        $icon.Visible = $false
        $icon.Dispose()
        [Windows.Forms.Application]::Exit()
    }
})
$timer.Start()
[Windows.Forms.Application]::Run()
