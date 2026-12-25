# Two small windows for drag-hold.ps1, in a process of their own (-Sta): a
# press on the first starts a real drag of a file (DoDragDrop, as File
# Explorer does), and the second takes a drop. What happens is written to
# $Out, one line each: ready, started, answer (what the window under the
# file says to it), entered, dropped, ended. Neither window has a taskbar
# button, so the dock shows no app for them.
param(
    [Parameter(Mandatory)] [string]$Carried,
    [Parameter(Mandatory)] [string]$Out,
    # How the file is carried: 'list' is a program's own list of files (what
    # Windows Forms hands over), 'shell' is the shell's own data object for
    # the file, which is what a drag out of File Explorer carries.
    [ValidateSet('list', 'shell')] [string]$Kind = 'list'
)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.ComTypes;
namespace KaleoCi {
    public static class ShellData {
        [ComImport, Guid("43826d1e-e718-42ee-bc55-a1e261c37bfe"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
        interface IShellItem {
            // The first of its methods, and the only one asked.
            void BindToHandler(IntPtr bindContext, ref Guid handler, ref Guid iid, [MarshalAs(UnmanagedType.Interface)] out object result);
        }
        [DllImport("shell32.dll", CharSet = CharSet.Unicode, PreserveSig = false)]
        static extern void SHCreateItemFromParsingName(string path, IntPtr bindContext, ref Guid iid, [MarshalAs(UnmanagedType.Interface)] out IShellItem item);
        // The shell's own data object for one file (BHID_DataObject): the
        // file's place in the shell with its path beside it, as File
        // Explorer hands a file to a drag.
        public static IDataObject For(string path) {
            Guid item = new Guid("43826d1e-e718-42ee-bc55-a1e261c37bfe");
            IShellItem found;
            SHCreateItemFromParsingName(path, IntPtr.Zero, ref item, out found);
            Guid handler = new Guid("b8c0bd9f-ed24-455c-83e6-d5390c4fe8c4");
            Guid data = new Guid("0000010e-0000-0000-c000-000000000046");
            object result;
            found.BindToHandler(IntPtr.Zero, ref handler, ref data, out result);
            return (IDataObject)result;
        }
    }
}
'@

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
        if ($Kind -eq 'shell') {
            try { $data = [KaleoCi.ShellData]::For($Carried) } catch { Say "no shell data: $($_.Exception.Message)"; return }
        } else {
            $files = New-Object Collections.Specialized.StringCollection
            [void]$files.Add($Carried)
            $data = New-Object Windows.Forms.DataObject
            $data.SetFileDropList($files)
        }
        $script:answer = $null
        Say 'started'
        # Returns when the button is let go or the drag is cancelled.
        $effect = $source.DoDragDrop($data, [Windows.Forms.DragDropEffects]'Copy, Link')
        Say "ended effect=$effect"
    })
# What the window under the file answers, each time the answer changes:
# None where nothing takes the file, Copy where a window does. So the log
# tells a dock that was never asked from one that was asked and said no.
$script:answer = $null
$source.add_GiveFeedback({
        param($from, $feedback)
        $now = "$($feedback.Effect)" -replace ', ', '+'
        if ($now -ne $script:answer) {
            $script:answer = $now
            Say "answer=$now"
        }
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
