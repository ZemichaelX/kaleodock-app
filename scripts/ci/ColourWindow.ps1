# An ordinary app window in one colour, in full size: it has a title and a
# button on the taskbar, so Windows and the dock take it for an app's
# window (backdrop.ps1's has neither, on purpose). With -Ink, its lowest
# part is full of words in that colour, as an editor's or a chat's is. For
# the dock over a dark or a light window (dock-over-windows.ps1) and the
# Island over one (island-aside.ps1). With -Box 'x,y,w,h' it is not in full
# size but at that place, in screen pixels. With -Stripes the lowest part is
# upright lines in -Ink, 3 pixels wide and 3 apart, in place of words. With
# -Write it is one field to write in. With -Over '#F3F3F3,47' it is of that
# colour down to that row of the screen and in -Color below it, as a page
# under its tabs is (KD-557). Runs in its own process so it
# keeps painting; stopped by the caller.
param(
    [Parameter(Mandatory)] [string]$Color,
    [string]$Ink = '',
    [string]$Title = 'Kaleo CI window',
    [string]$Box = '',
    [switch]$Stripes,
    [string]$Over = '',
    [float]$Size = 10,
    # No button on the taskbar: a dialog with its title bar, or a small
    # floating window without any frame, as a video's is (KD-496).
    [ValidateSet('', 'dialog', 'floating')] [string]$Kind = '',
    [switch]$Write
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
$form.ShowInTaskbar = -not $Kind
if ($Kind) { $form.FormBorderStyle = if ($Kind -eq 'dialog') { 'FixedDialog' } else { 'None' } }
$form.StartPosition = 'Manual'
if ($Box) {
    $at = $Box -split ',' | ForEach-Object { [int]$_ }
    $form.Bounds = New-Object Drawing.Rectangle $at[0], $at[1], $at[2], $at[3]
} else {
    $form.Bounds = [Windows.Forms.Screen]::PrimaryScreen.WorkingArea
    $form.WindowState = 'Maximized'
}
if ($Write) {
    $field = New-Object Windows.Forms.TextBox
    $field.Multiline = $true
    $field.Dock = 'Fill'
    $field.BackColor = $form.BackColor
    $form.Controls.Add($field)
} elseif ($Ink -and $Stripes) {
    $tile = New-Object Drawing.Bitmap 6, 6
    $draw = [Drawing.Graphics]::FromImage($tile)
    $draw.Clear($form.BackColor)
    $brush = New-Object Drawing.SolidBrush ([Drawing.ColorTranslator]::FromHtml($Ink))
    $draw.FillRectangle($brush, 0, 0, 3, 6)
    $draw.Dispose()
    $panel = New-Object Windows.Forms.Panel
    $panel.Dock = 'Bottom'
    $panel.Height = 220
    $panel.BackgroundImage = $tile
    $panel.BackgroundImageLayout = 'Tile'
    $form.Controls.Add($panel)
} elseif ($Ink) {
    # Two columns, the right one half a line lower: whichever rows of the
    # screen a check reads, a line of words crosses them, never only the
    # gap between two lines.
    $columns = New-Object Windows.Forms.TableLayoutPanel
    $columns.Dock = 'Bottom'
    $columns.Height = 220
    $columns.ColumnCount = 2
    $columns.RowCount = 1
    $columns.BackColor = $form.BackColor
    [void]$columns.RowStyles.Add((New-Object Windows.Forms.RowStyle ([Windows.Forms.SizeType]::Percent), 100))
    $font = New-Object Drawing.Font 'Segoe UI', $Size
    $line = 'The quick brown fox jumps over the lazy dog, then reads the release notes twice and files what it found. '
    foreach ($column in 0, 1) {
        [void]$columns.ColumnStyles.Add((New-Object Windows.Forms.ColumnStyle ([Windows.Forms.SizeType]::Percent), 50))
        $words = New-Object Windows.Forms.Label
        $words.Dock = 'Fill'
        $words.Margin = New-Object Windows.Forms.Padding 0
        $words.Padding = New-Object Windows.Forms.Padding 0, ($column * [int]($font.Height / 2)), 0, 0
        $words.ForeColor = [Drawing.ColorTranslator]::FromHtml($Ink)
        $words.BackColor = $form.BackColor
        $words.Font = $font
        $words.Text = ($line * 40)
        $columns.Controls.Add($words, $column, 0)
    }
    $form.Controls.Add($columns)
}
if ($Over) {
    $part = $Over -split ','
    $head = New-Object Windows.Forms.Panel
    $head.Dock = 'Top'
    $head.BackColor = [Drawing.ColorTranslator]::FromHtml($part[0])
    $form.Controls.Add($head)
    # Its title bar's height is known once it is there.
    $form.Add_Shown({ $head.Height = [int]$part[1] - $form.PointToScreen([Drawing.Point]::Empty).Y })
}
[Windows.Forms.Application]::Run($form)
