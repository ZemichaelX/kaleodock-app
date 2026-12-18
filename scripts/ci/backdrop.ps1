# A plain colour over the work area, for screenshots of the dock's glass
# over a bright or a dark window; with -SplitX, $Color left of that screen
# x and $Right from it on. Runs in its own process so its window keeps
# painting while the tests drive the dock. Not shown in the dock (no
# taskbar button); stopped by the caller. With -ClickLog, each press on it
# adds a line "x,y" (the pointer, in physical screen pixels) to that file.
param(
    [Parameter(Mandatory)] [string]$Color,
    [int]$SplitX = -1,
    [string]$Right = '',
    [string]$ClickLog = ''
)
if ($ClickLog) {
    # Physical pixels at every display scale (per-monitor aware, v2).
    Add-Type -Namespace KaleoCi -Name Dpi -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(System.IntPtr value);'
    [void][KaleoCi.Dpi]::SetProcessDpiAwarenessContext([IntPtr]::new(-4))
}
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
if ($ClickLog) {
    $form.Add_MouseDown({
            $at = [Windows.Forms.Control]::MousePosition
            Add-Content -Path $ClickLog -Value "$($at.X),$($at.Y)"
        }.GetNewClosure())
}
[Windows.Forms.Application]::Run($form)
