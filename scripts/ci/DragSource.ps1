# Two small windows for drag-hold.ps1, in a process of their own (-Sta): a
# press on the first starts a real drag of a file (DoDragDrop, as File
# Explorer does), and the second takes a drop. What happens is written to
# $Out, one line each: ready, started, entered, dropped, ended. Neither
# window has a taskbar button, so the dock shows no app for them.
param(
    [Parameter(Mandatory)] [string]$Carried,
    [Parameter(Mandatory)] [string]$Out
)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing

function Say([string]$Line) { Add-Content -Path $Out -Value $Line }

function New-Box([string]$Name, [int]$Left, [string]$Colour) {
    $form = New-Object Windows.Forms.Form
    $form.Text = $Name
    $form.FormBorderStyle = 'None'
    $form.StartPosition = 'Manual'
    # Clear of the dock on every edge, also when it has just come out.
    $form.Location = New-Object Drawing.Point($Left, 200)
    $form.Size = New-Object Drawing.Size(160, 120)
    $form.TopMost = $true
    $form.ShowInTaskbar = $false
    $form.BackColor = [Drawing.ColorTranslator]::FromHtml($Colour)
    return $form
}

$source = New-Box 'Kaleo drag source' 40 '#2F6FDE'
$target = New-Box 'Kaleo drop target' 240 '#1F9D6B'
$target.AllowDrop = $true

$source.add_MouseDown({
        param($from, $press)
        if ($press.Button -ne [Windows.Forms.MouseButtons]::Left) { return }
        $files = New-Object Collections.Specialized.StringCollection
        [void]$files.Add($Carried)
        $data = New-Object Windows.Forms.DataObject
        $data.SetFileDropList($files)
        Say 'started'
        # Returns when the button is let go or the drag is cancelled.
        $effect = $source.DoDragDrop($data, [Windows.Forms.DragDropEffects]'Copy, Link')
        Say "ended effect=$effect"
    })
$target.add_DragEnter({
        param($from, $drag)
        $drag.Effect = [Windows.Forms.DragDropEffects]::Copy
        Say 'entered'
    })
$target.add_DragDrop({
        param($from, $drag)
        $count = @($drag.Data.GetData([Windows.Forms.DataFormats]::FileDrop)).Count
        Say "dropped files=$count"
    })
$source.add_Shown({
        $target.Show()
        Say 'ready'
    })
[Windows.Forms.Application]::Run($source)
