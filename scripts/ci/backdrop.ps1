# A plain colour over the work area, for screenshots of the dock's glass
# over a bright or a dark window; with -SplitX, $Color left of that screen
# x and $Right from it on. Runs in its own process so its window keeps
# painting while the tests drive the dock. Not shown in the dock (no
# taskbar button); stopped by the caller.
param(
    [Parameter(Mandatory)] [string]$Color,
    [int]$SplitX = -1,
    [string]$Right = ''
)
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
$form = New-Object Windows.Forms.Form
$form.Text = 'Kaleo CI backdrop'
$form.FormBorderStyle = 'None'
$form.ShowInTaskbar = $false
$form.StartPosition = 'Manual'
$form.Bounds = [Windows.Forms.Screen]::PrimaryScreen.WorkingArea
$form.BackColor = [Drawing.ColorTranslator]::FromHtml($Color)
if ($SplitX -ge 0 -and $Right) {
    $brush = New-Object Drawing.SolidBrush ([Drawing.ColorTranslator]::FromHtml($Right))
    $from = $SplitX - $form.Bounds.Left
    $area = $form.Bounds
    $form.Add_Paint({ param($control, $e) $e.Graphics.FillRectangle($brush, $from, 0, $area.Width, $area.Height) }.GetNewClosure())
}
[Windows.Forms.Application]::Run($form)
