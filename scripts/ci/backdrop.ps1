# A plain colour over the work area, for screenshots of the dock's glass
# over a bright or a dark window; with -SplitX, $Color left of that screen
# x and $Right from it on. Runs in its own process so its window keeps
# painting while the tests drive the dock. Not shown in the dock (no
# taskbar button); stopped by the caller. With -ClickLog, each press on it
# adds a line "x,y" (the pointer, in physical screen pixels) to that file.
# With -EventLog, everything the mouse does on it adds a line, in order:
# "down L 1 x,y" (the button L, R or M, then 1, or 2 for the second press
# of a double-click), "up L x,y", "double L x,y" (a double-click, once),
# and "drag L x,y" (a move with that button held). It then also holds a
# text box that has the keyboard: "focus x,y" when the box gets it, "blur
# x,y" when it loses it, "inactive x,y" when the window stops being the
# one in front. With -TextLog, an empty text box has the keyboard and its
# text, as it is after each change, is written to that file.
param(
    [Parameter(Mandatory)] [string]$Color,
    [int]$SplitX = -1,
    [string]$Right = '',
    [string]$ClickLog = '',
    [string]$EventLog = '',
    [string]$TextLog = ''
)
if ($ClickLog -or $EventLog) {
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
if ($EventLog) {
    $button = { param($Pressed) switch ("$Pressed") { 'Left' { 'L' } 'Right' { 'R' } 'Middle' { 'M' } default { 'X' } } }
    $note = {
        param([string]$What)
        $at = [Windows.Forms.Control]::MousePosition
        Add-Content -Path $EventLog -Value "$What $($at.X),$($at.Y)"
    }.GetNewClosure()
    $form.Add_MouseDown({ param($control, $e) & $note "down $(& $button $e.Button) $($e.Clicks)" }.GetNewClosure())
    $form.Add_MouseUp({ param($control, $e) & $note "up $(& $button $e.Button)" }.GetNewClosure())
    $form.Add_MouseDoubleClick({ param($control, $e) & $note "double $(& $button $e.Button)" }.GetNewClosure())
    $form.Add_MouseMove({ param($control, $e) if ("$($e.Button)" -ne 'None') { & $note "drag $(& $button $e.Button)" } }.GetNewClosure())
    # A text box with the keyboard, at the bottom left, away from anything
    # the tests press: nothing they do may take the keyboard from it.
    $box = New-Object Windows.Forms.TextBox
    $box.Width = 240
    $box.Left = 40
    $box.Top = $form.Bounds.Height - 120
    $box.Text = 'Typing here'
    $form.Controls.Add($box)
    $form.ActiveControl = $box
    $box.Add_GotFocus({ & $note 'focus' }.GetNewClosure())
    $box.Add_LostFocus({ & $note 'blur' }.GetNewClosure())
    $form.Add_Deactivate({ & $note 'inactive' }.GetNewClosure())
}
if ($TextLog) {
    $typed = New-Object Windows.Forms.TextBox
    $typed.Width = 240
    $typed.Left = 40
    $typed.Top = 40
    $form.Controls.Add($typed)
    $form.ActiveControl = $typed
    $typed.Add_TextChanged({ Set-Content -Path $TextLog -Value $typed.Text -NoNewline }.GetNewClosure())
}
[Windows.Forms.Application]::Run($form)
