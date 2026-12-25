// A borderless game for scenes.ps1: a program of its own over the whole
// screen, with the keyboard. Runs until it is stopped.
using System;
using System.Drawing;
using System.Windows.Forms;

static class FullGame
{
    [STAThread]
    static void Main()
    {
        var form = new Form
        {
            Text = "Kaleo CI game",
            FormBorderStyle = FormBorderStyle.None,
            StartPosition = FormStartPosition.Manual,
            Bounds = Screen.PrimaryScreen.Bounds,
            BackColor = Color.FromArgb(24, 30, 36),
        };
        form.Shown += delegate { form.Activate(); };
        Application.Run(form);
    }
}
