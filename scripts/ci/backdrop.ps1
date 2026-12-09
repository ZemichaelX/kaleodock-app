# A plain colour over the work area, for screenshots of the dock's glass
# over a bright or a dark window. Runs in its own process so its window
# keeps painting while the tests drive the dock. Not shown in the dock (no
# taskbar button); stopped by the caller.
param([Parameter(Mandatory)] [string]$Color)
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
$form = New-Object Windows.Forms.Form
$form.Text = 'Kaleo CI backdrop'
$form.FormBorderStyle = 'None'
$form.ShowInTaskbar = $false
$form.StartPosition = 'Manual'
$form.Bounds = [Windows.Forms.Screen]::PrimaryScreen.WorkingArea
$form.BackColor = [Drawing.ColorTranslator]::FromHtml($Color)
[Windows.Forms.Application]::Run($form)
