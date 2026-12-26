# An ordinary app window in one colour, in full size: it has a title and a
# button on the taskbar, so Windows and the dock take it for an app's
# window (backdrop.ps1's has neither, on purpose). With -Ink, its lowest
# part is full of words in that colour, as an editor's or a chat's is. For
# the dock over a dark or a light window (dock-over-windows.ps1) and the
# Island over one (island-aside.ps1). With -Box 'x,y,w,h' it is not in full
# size but at that place, in screen pixels. Runs in its own process so it
# keeps painting; stopped by the caller.
param(
    [Parameter(Mandatory)] [string]$Color,
    [string]$Ink = '',
    [string]$Title = 'Kaleo CI window',
    [string]$Box = ''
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
if ($Box) {
    $at = $Box -split ',' | ForEach-Object { [int]$_ }
    $form.Bounds = New-Object Drawing.Rectangle $at[0], $at[1], $at[2], $at[3]
} else {
    $form.Bounds = [Windows.Forms.Screen]::PrimaryScreen.WorkingArea
    $form.WindowState = 'Maximized'
}
if ($Ink) {
    $words = New-Object Windows.Forms.Label
    $words.Dock = 'Bottom'
    $words.Height = 220
    $words.ForeColor = [Drawing.ColorTranslator]::FromHtml($Ink)
    $words.BackColor = $form.BackColor
    $words.Font = New-Object Drawing.Font 'Segoe UI', 10
    $line = 'The quick brown fox jumps over the lazy dog, then reads the release notes twice and files what it found. '
    $words.Text = ($line * 40)
    $form.Controls.Add($words)
}
[Windows.Forms.Application]::Run($form)
