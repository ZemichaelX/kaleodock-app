# An ordinary app window in one colour, in full size: it has a title and a
# button on the taskbar, so Windows and the dock take it for an app's
# window (backdrop.ps1's has neither, on purpose). With -Ink, its lowest
# part is full of words in that colour, as an editor's or a chat's is. For
# the dock over a dark or a light window (dock-over-windows.ps1) and the
# Island over one (island-aside.ps1). With -Box 'x,y,w,h' it is not in full
# size but at that place, in screen pixels. With -NoMinimize it has no
# minimise button, as a dialog hasn't. With -NoButton the taskbar doesn't
# show it, as it doesn't a dialog, and with -Behind it comes without being in
# front. With -Tool it is a floating panel, with the small title bar of one.
# With -Turns its colours change places at Page Down, as a page does
# that is scrolled from a light part to a dark one: Windows tells nobody of
# that. With -Typed its lowest part is a field with the caret at its end, so
# what is typed there moves the lines, as in a chat or a terminal. Runs in
# its own process so it keeps painting; stopped by the caller.
param(
    [Parameter(Mandatory)] [string]$Color,
    [string]$Ink = '',
    [string]$Title = 'Kaleo CI window',
    [string]$Box = '',
    [switch]$NoMinimize,
    [switch]$NoButton,
    [switch]$Behind,
    [switch]$Tool,
    [switch]$Turns,
    [switch]$Typed
)
# Physical pixels at every display scale, as backdrop.ps1.
Add-Type -Namespace KaleoCi -Name ColourDpi -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(System.IntPtr value);
[DllImport("user32.dll")] public static extern bool ShowWindow(System.IntPtr hwnd, int how);
'@
[void][KaleoCi.ColourDpi]::SetProcessDpiAwarenessContext([IntPtr]::new(-4))
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
$form = New-Object Windows.Forms.Form
$form.Text = $Title
$form.BackColor = [Drawing.ColorTranslator]::FromHtml($Color)
$form.ShowInTaskbar = -not $NoButton
$form.MinimizeBox = -not $NoMinimize
if ($Tool) { $form.FormBorderStyle = 'SizableToolWindow' }
$form.StartPosition = 'Manual'
if ($Box) {
    $at = $Box -split ',' | ForEach-Object { [int]$_ }
    $form.Bounds = New-Object Drawing.Rectangle $at[0], $at[1], $at[2], $at[3]
} else {
    $form.Bounds = [Windows.Forms.Screen]::PrimaryScreen.WorkingArea
    $form.WindowState = 'Maximized'
}
if ($Ink) {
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
    $font = New-Object Drawing.Font 'Segoe UI', 10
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
if ($Typed -and $Ink) {
    $form.Controls.Remove($columns)
    $field = New-Object Windows.Forms.TextBox
    $field.Multiline = $true
    $field.Dock = 'Bottom'
    $field.Height = 220
    $field.BorderStyle = 'None'
    $field.ForeColor = [Drawing.ColorTranslator]::FromHtml($Ink)
    $field.BackColor = $form.BackColor
    $field.Font = $font
    $field.Text = ($line + "`r`n") * 40
    $form.Controls.Add($field)
    $form.add_Shown({
        [void]$field.Focus()
        $field.SelectionStart = $field.TextLength
        $field.ScrollToCaret()
    })
}
if ($Turns -and $Ink) {
    $form.KeyPreview = $true
    $form.add_KeyDown({
        param($from, $key)
        if ($key.KeyCode -ne [Windows.Forms.Keys]::PageDown) { return }
        $paper = $form.BackColor
        $letters = $columns.Controls[0].ForeColor
        foreach ($part in @($form, $columns) + @($columns.Controls)) { $part.BackColor = $letters }
        foreach ($part in $columns.Controls) { $part.ForeColor = $paper }
    })
}
# The caller starts this process hidden, for its console's sake, and Windows
# gives that word to the first window it shows: one with -Box stayed hidden
# (job 160662463750, section 8). Shown again, it is there.
# 8 shows it as it is, 5 brings it to the front.
$how = if ($Behind) { 8 } else { 5 }
if ($Box) { $form.add_Shown({ [void][KaleoCi.ColourDpi]::ShowWindow($form.Handle, $how) }) }
[Windows.Forms.Application]::Run($form)
