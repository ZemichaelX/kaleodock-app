# An ordinary app window in one colour, in full size: it has a title and a
# button on the taskbar, so Windows and the dock take it for an app's
# window (backdrop.ps1's has neither, on purpose). For the dock over a dark
# or a light window (dock-over-windows.ps1). Runs in its own process so it
# keeps painting; stopped by the caller.
param(
    [Parameter(Mandatory)] [string]$Color,
    [string]$Title = 'Kaleo CI window'
)
# Physical pixels at every display scale, as backdrop.ps1.
Add-Type -Namespace KaleoCi -Name ColourDpi -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(System.IntPtr value);
'@
[void][KaleoCi.ColourDpi]::SetProcessDpiAwarenessContext([IntPtr]::new(-4))
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
$form = New-Object Windows.Forms.Form
$form.Text = $Title
$form.BackColor = [Drawing.ColorTranslator]::FromHtml($Color)
$form.ShowInTaskbar = $true
$form.StartPosition = 'Manual'
$form.Bounds = [Windows.Forms.Screen]::PrimaryScreen.WorkingArea
$form.WindowState = 'Maximized'
[Windows.Forms.Application]::Run($form)
