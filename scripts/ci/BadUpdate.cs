// An update that doesn't start, for update-path.ps1. As the installer it
// puts itself in the dock's place and leaves settings in a form no version
// can read; as the dock it ends at once, as one that crashes.
using System;
using System.IO;
using System.Reflection;

static class BadUpdate
{
    static int Main(string[] args)
    {
        // Asked first whether it can be installed.
        if (Array.IndexOf(args, "/CHECK") >= 0) return 0;
        if (Array.IndexOf(args, "/UPDATE") < 0) return 3;
        string local = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
        string dock = File.ReadAllText(Path.Combine(local, @"KaleoDock\update-test-dock.txt")).Trim();
        File.Copy(Assembly.GetExecutingAssembly().Location, dock, true);
        File.WriteAllText(Path.Combine(local, @"KaleoDock\settings.json"), "{\"version\": 9");
        return 0;
    }
}
