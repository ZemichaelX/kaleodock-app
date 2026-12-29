# Walks the installer the way a person would, on a real Windows desktop:
# Welcome, Installing, Finish, at every display scale we make images for
# (the first time a fresh install, then over the installed copy), then the
# uninstaller. All of it without administrator rights, as on a PC, though
# everything on a runner has them; then the installer once more with them
# (it skips the warm-up then). Checks each page says and does what it should, that the side
# and header images are shown pixel for pixel (never stretched), and takes a
# screenshot of each page. Screenshots go to $OutDir and into the log as
# KALEO_SHOT lines (base64 PNG in chunks). Before the walks, on the fresh
# machine, it times a whole install up to the dock (KALEO_INSTALL_TO_DOCK). KALEO_IMAGE_SIZE lines give the
# image control sizes for src-tauri/nsis/images/sizes.json.
#
# With -WithoutWebView2 it does one other walk instead: a PC that has no
# WebView2 (some Windows 10 PCs), first offline, then online. It takes the
# runner's own WebView2 away, so it comes last on a machine. That walk is made
# in an account of its own (New-Buyer).
param(
    [Parameter(Mandatory)] [string]$Installer,
    [Parameter(Mandatory)] [string]$OutDir,
    [switch]$WithoutWebView2
)
$images = Join-Path $PSScriptRoot '../../src-tauri/nsis/images'
. $PSScriptRoot/Kaleo.ps1
. $PSScriptRoot/Win32.ps1
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
namespace KaleoCi {
public static class Pages {
    delegate bool EnumProc(IntPtr hwnd, IntPtr lParam);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr parent, EnumProc proc, IntPtr lParam);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageW(IntPtr hwnd, uint msg, IntPtr w, StringBuilder l);
    [DllImport("user32.dll")] static extern IntPtr SendMessageW(IntPtr hwnd, uint msg, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr hwnd, uint msg, IntPtr w, IntPtr l);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr hwnd, StringBuilder name, int max);
    [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr dlg, int id);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern bool IsWindowEnabled(IntPtr hwnd);
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr hwnd, [Out] int[] rect);
    [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr hwnd, [In, Out] int[] point);

    // The client area on screen: left, top, right, bottom.
    public static int[] ClientOnScreen(IntPtr hwnd) {
        var size = new int[4];
        GetClientRect(hwnd, size);
        var origin = new int[2];
        ClientToScreen(hwnd, origin);
        return new[] { origin[0], origin[1], origin[0] + size[2], origin[1] + size[3] };
    }

    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc proc, IntPtr lParam);
    // The message box with this title: its text is a child of its own,
    // control 0xFFFF, which none of our installer's pages has.
    public static IntPtr MessageBox(string title) {
        IntPtr box = IntPtr.Zero;
        EnumWindows((h, l) => {
            if (IsWindowVisible(h) && ClassOf(h) == "#32770" && Text(h) == title && GetDlgItem(h, 0xFFFF) != IntPtr.Zero) { box = h; return false; }
            return true;
        }, IntPtr.Zero);
        return box;
    }
    public static void Close(IntPtr hwnd) { PostMessageW(hwnd, 0x0010, IntPtr.Zero, IntPtr.Zero); } // WM_CLOSE
    public static List<IntPtr> Children(IntPtr parent) {
        var found = new List<IntPtr>();
        EnumChildWindows(parent, (h, l) => { found.Add(h); return true; }, IntPtr.Zero);
        return found;
    }
    // WM_GETTEXT, which Windows carries across processes.
    public static string Text(IntPtr hwnd) {
        var text = new StringBuilder(2048);
        SendMessageW(hwnd, 0x000D, (IntPtr)text.Capacity, text);
        return text.ToString();
    }
    public static string ClassOf(IntPtr hwnd) {
        var name = new StringBuilder(256);
        GetClassNameW(hwnd, name, name.Capacity);
        return name.ToString();
    }
    public static int Checked(IntPtr hwnd) { return (int)SendMessageW(hwnd, 0x00F0, IntPtr.Zero, IntPtr.Zero); } // BM_GETCHECK
    public static void Click(IntPtr hwnd) { PostMessageW(hwnd, 0x00F5, IntPtr.Zero, IntPtr.Zero); } // BM_CLICK
    // Pixels (3 bytes each, rows of `width`) that differ by more than
    // `tolerance` in any channel.
    public static int Differ(byte[] a, int strideA, byte[] b, int strideB, int width, int height, int tolerance) {
        int count = 0;
        for (int y = 0; y < height; y++) {
            for (int x = 0; x < width; x++) {
                for (int c = 0; c < 3; c++) {
                    if (Math.Abs(a[y * strideA + x * 3 + c] - b[y * strideB + x * 3 + c]) > tolerance) { count++; break; }
                }
            }
        }
        return count;
    }
    // Pixels (3 bytes each, blue green red) that are exactly this colour.
    public static int Matching(byte[] a, int stride, int width, int height, byte r, byte g, byte b) {
        int count = 0;
        for (int y = 0; y < height; y++) {
            for (int x = 0; x < width; x++) {
                int i = y * stride + x * 3;
                if (a[i] == b && a[i + 1] == g && a[i + 2] == r) { count++; }
            }
        }
        return count;
    }

    [DllImport("kernel32.dll")] static extern IntPtr GetCurrentProcess();
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
    [DllImport("advapi32.dll", SetLastError = true)] static extern bool OpenProcessToken(IntPtr process, uint access, out IntPtr token);
    [DllImport("advapi32.dll", SetLastError = true)] static extern bool GetTokenInformation(IntPtr token, int cls, out int info, int length, out int needed);
    [DllImport("advapi32.dll", SetLastError = true)] static extern bool CreateRestrictedToken(IntPtr token, uint flags, int disable, IntPtr sidsToDisable, int delete, IntPtr privilegesToDelete, int restrict, IntPtr sidsToRestrict, out IntPtr limited);
    [DllImport("advapi32.dll", SetLastError = true)] static extern bool SetTokenInformation(IntPtr token, int cls, ref IntPtr info, int length);
    [DllImport("advapi32.dll", SetLastError = true, CharSet = CharSet.Unicode)] static extern bool ConvertStringSidToSidW(string text, out IntPtr sid);
    [DllImport("advapi32.dll", SetLastError = true, CharSet = CharSet.Unicode)] static extern bool ConvertStringSecurityDescriptorToSecurityDescriptorW(string text, uint revision, out IntPtr descriptor, IntPtr size);
    [DllImport("advapi32.dll", SetLastError = true)] static extern bool GetSecurityDescriptorDacl(IntPtr descriptor, out bool present, out IntPtr dacl, out bool defaulted);
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct STARTUPINFO {
        public int cb; public string lpReserved; public string lpDesktop; public string lpTitle;
        public int dwX, dwY, dwXSize, dwYSize, dwXCountChars, dwYCountChars, dwFillAttribute, dwFlags;
        public short wShowWindow, cbReserved2; public IntPtr lpReserved2, hStdInput, hStdOutput, hStdError;
    }
    [StructLayout(LayoutKind.Sequential)] struct PROCESS_INFORMATION { public IntPtr hProcess, hThread; public int dwProcessId, dwThreadId; }
    [DllImport("advapi32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    static extern bool CreateProcessAsUserW(IntPtr token, string app, StringBuilder command, IntPtr processAttributes, IntPtr threadAttributes, bool inherit, uint flags, IntPtr environment, string directory, ref STARTUPINFO startup, out PROCESS_INFORMATION made);

    // Starts `exe` as this user without administrator rights: with the
    // token Windows' account control gives an administrator's ordinary
    // programs (LUA_TOKEN). The installer reads "not elevated" from it; the
    // token of `runas /trustlevel` still reads "elevated" on a runner. What
    // it makes belongs to the user and is open to the user, as on a PC: this
    // process's own defaults name only the administrators, which would shut
    // the app out of its own helper processes. Its process id; throws if
    // Windows refuses, or still calls it elevated.
    public static int StartWithoutAdmin(string exe) {
        IntPtr own, limited;
        if (!OpenProcessToken(GetCurrentProcess(), 0xF01FF, out own)) throw new System.ComponentModel.Win32Exception(); // TOKEN_ALL_ACCESS
        try {
            if (!CreateRestrictedToken(own, 0x4, 0, IntPtr.Zero, 0, IntPtr.Zero, 0, IntPtr.Zero, out limited)) throw new System.ComponentModel.Win32Exception(); // LUA_TOKEN
            try {
                int elevated, needed;
                if (!GetTokenInformation(limited, 20, out elevated, 4, out needed)) throw new System.ComponentModel.Win32Exception(); // TokenElevation
                if (elevated != 0) throw new InvalidOperationException("Windows still calls the limited token elevated");
                IntPtr user, descriptor, dacl;
                bool present, defaulted;
                string sid = System.Security.Principal.WindowsIdentity.GetCurrent().User.Value;
                if (!ConvertStringSidToSidW(sid, out user)) throw new System.ComponentModel.Win32Exception();
                if (!SetTokenInformation(limited, 4, ref user, IntPtr.Size)) throw new System.ComponentModel.Win32Exception(); // TokenOwner
                if (!ConvertStringSecurityDescriptorToSecurityDescriptorW("D:(A;;GA;;;SY)(A;;GA;;;" + sid + ")", 1, out descriptor, IntPtr.Zero)) throw new System.ComponentModel.Win32Exception();
                if (!GetSecurityDescriptorDacl(descriptor, out present, out dacl, out defaulted)) throw new System.ComponentModel.Win32Exception();
                if (!SetTokenInformation(limited, 6, ref dacl, IntPtr.Size)) throw new System.ComponentModel.Win32Exception(); // TokenDefaultDacl
                var startup = new STARTUPINFO();
                startup.cb = Marshal.SizeOf(startup);
                PROCESS_INFORMATION made;
                if (!CreateProcessAsUserW(limited, null, new StringBuilder("\"" + exe + "\""), IntPtr.Zero, IntPtr.Zero, false, 0, IntPtr.Zero, null, ref startup, out made)) throw new System.ComponentModel.Win32Exception();
                CloseHandle(made.hThread);
                CloseHandle(made.hProcess);
                return made.dwProcessId;
            } finally { CloseHandle(limited); }
        } finally { CloseHandle(own); }
    }
}
}
'@

New-Item -ItemType Directory -Force $OutDir | Out-Null
$script:failures = @()
function Assert([bool]$Condition, [string]$Message) {
    if ($Condition) { Write-Host "  ok   $Message" } else { Write-Host "  FAIL $Message"; $script:failures += $Message }
}

function Find-Window([string]$Title) { [KaleoCi.Native]::FindWindowW('#32770', $Title) }

# Every visible control of the window: class, text and, for buttons, whether
# it is ticked.
function Get-Controls([IntPtr]$Hwnd) {
    [KaleoCi.Pages]::Children($Hwnd) | Where-Object { [KaleoCi.Pages]::IsWindowVisible($_) } | ForEach-Object {
        [pscustomobject]@{
            Hwnd    = $_
            Class   = [KaleoCi.Pages]::ClassOf($_)
            Text    = [KaleoCi.Pages]::Text($_)
            Checked = [KaleoCi.Pages]::Checked($_)
        }
    }
}

# The main button (Install, Next, Finish, Uninstall), without its & accelerator.
function Get-MainButton([IntPtr]$Hwnd) {
    $button = [KaleoCi.Pages]::GetDlgItem($Hwnd, 1)
    return [pscustomobject]@{ Hwnd = $button; Text = ([KaleoCi.Pages]::Text($button) -replace '&', ''); Enabled = [KaleoCi.Pages]::IsWindowEnabled($button) }
}

function Save-Shot([IntPtr]$Hwnd, [string]$Name, [switch]$Quick) {
    [void][KaleoCi.Pages]::SetForegroundWindow($Hwnd)
    Start-Sleep -Milliseconds $(if ($Quick) { 30 } else { 250 })
    $r = Get-FrameBounds $Hwnd
    $bitmap = New-Object Drawing.Bitmap ($r.Right - $r.Left), ($r.Bottom - $r.Top)
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    $graphics.CopyFromScreen($r.Left, $r.Top, 0, 0, $bitmap.Size)
    $graphics.Dispose()
    $path = Join-Path $OutDir "$Name.png"
    $bitmap.Save($path, [Drawing.Imaging.ImageFormat]::Png)
    $bitmap.Dispose()
    Write-Host "  shot $Name ($($r.Right - $r.Left) x $($r.Bottom - $r.Top))"
}

# Every screenshot into the log, in chunks, once the walks are done.
function Write-Shots {
    Get-ChildItem $OutDir -Filter '*.png' | Sort-Object Name | ForEach-Object {
        $data = [Convert]::ToBase64String([IO.File]::ReadAllBytes($_.FullName))
        $size = 12000
        $count = [Math]::Ceiling($data.Length / $size)
        for ($i = 0; $i -lt $count; $i++) {
            $chunk = $data.Substring($i * $size, [Math]::Min($size, $data.Length - $i * $size))
            Write-Host "KALEO_SHOT $($_.BaseName) $($i + 1)/$count $chunk"
        }
    }
}

function Get-Pixels([Drawing.Bitmap]$Bitmap) {
    $rect = New-Object Drawing.Rectangle 0, 0, $Bitmap.Width, $Bitmap.Height
    $data = $Bitmap.LockBits($rect, [Drawing.Imaging.ImageLockMode]::ReadOnly, [Drawing.Imaging.PixelFormat]::Format24bppRgb)
    try {
        $bytes = New-Object byte[] ($data.Stride * $Bitmap.Height)
        [Runtime.InteropServices.Marshal]::Copy($data.Scan0, $bytes, 0, $bytes.Length)
        return [pscustomobject]@{ Bytes = $bytes; Stride = $data.Stride }
    } finally { $Bitmap.UnlockBits($data) }
}

# The side image is the bitmap control (SS_BITMAP) on the Welcome and Finish
# pages; the header image is control 1046 of the main window.
function Get-SideImageControl([IntPtr]$Hwnd) {
    $header = [KaleoCi.Pages]::GetDlgItem($Hwnd, 1046)
    [KaleoCi.Pages]::Children($Hwnd) | Where-Object {
        $_ -ne $header -and [KaleoCi.Pages]::IsWindowVisible($_) -and [KaleoCi.Pages]::ClassOf($_) -eq 'Static' -and
            (([KaleoCi.Native]::GetWindowLongW($_, -16) -band 0x1F) -eq 0x0E)
    } | Select-Object -First 1
}

# The image on screen must be one of ours, at its own size, pixel for pixel:
# made for exactly this control size, and not stretched by Windows.
function Assert-Crisp([IntPtr]$Window, [IntPtr]$Control, [string]$Kind, [string]$Where, [switch]$Quick) {
    if (-not $Control -or $Control -eq [IntPtr]::Zero) { Assert $false "$Where`: $Kind image control found"; return }
    $dpi = [KaleoCi.Native]::GetDpiForWindow($Window)
    $r = Get-WindowRect $Control
    $w = $r.Right - $r.Left
    $h = $r.Bottom - $r.Top
    Write-Host "KALEO_IMAGE_SIZE kind=$Kind dpi=$dpi scale=$([Math]::Round($dpi * 100 / 96)) width=$w height=$h"
    $file = Get-ChildItem $images -Filter "$Kind-*.bmp" | Where-Object {
        $b = [Drawing.Image]::FromFile($_.FullName); try { $b.Width -eq $w -and $b.Height -eq $h } finally { $b.Dispose() }
    } | Select-Object -First 1
    if (-not $file) { Assert $false "$Where`: an image made for ${w}x${h} (dpi $dpi)"; return }
    [void][KaleoCi.Pages]::SetForegroundWindow($Window)
    if (-not $Quick) { Start-Sleep -Milliseconds 200 }
    $screen = New-Object Drawing.Bitmap $w, $h, ([Drawing.Imaging.PixelFormat]::Format24bppRgb)
    $graphics = [Drawing.Graphics]::FromImage($screen)
    $graphics.CopyFromScreen($r.Left, $r.Top, 0, 0, $screen.Size)
    $graphics.Dispose()
    $expected = New-Object Drawing.Bitmap $file.FullName
    try {
        $a = Get-Pixels $screen
        $b = Get-Pixels $expected
        $diff = [KaleoCi.Pages]::Differ($a.Bytes, $a.Stride, $b.Bytes, $b.Stride, $w, $h, 2)
    } finally { $screen.Dispose(); $expected.Dispose() }
    $share = [Math]::Round(100.0 * $diff / ($w * $h), 2)
    Assert ($share -le 0.5) "$Where`: $($file.Name) shown pixel for pixel at ${w}x${h} ($share% of pixels differ)"
}

# The page area (the inner dialog under the header) is our off-white F7F5F0,
# like Welcome and Finish, not the Windows grey. Labels, the progress bar,
# buttons and fields cover some of it, so most of it is enough.
function Assert-PageColour([IntPtr]$Window, [string]$Where) {
    $page = [KaleoCi.Pages]::Children($Window) | Where-Object {
        [KaleoCi.Pages]::ClassOf($_) -eq '#32770' -and [KaleoCi.Pages]::IsWindowVisible($_)
    } | Select-Object -First 1
    if (-not $page) { Assert $false "$Where`: page area found"; return }
    $r = Get-WindowRect $page
    $w = $r.Right - $r.Left
    $h = $r.Bottom - $r.Top
    $screen = New-Object Drawing.Bitmap $w, $h, ([Drawing.Imaging.PixelFormat]::Format24bppRgb)
    $graphics = [Drawing.Graphics]::FromImage($screen)
    $graphics.CopyFromScreen($r.Left, $r.Top, 0, 0, $screen.Size)
    $graphics.Dispose()
    try {
        $a = Get-Pixels $screen
        $match = [KaleoCi.Pages]::Matching($a.Bytes, $a.Stride, $w, $h, 0xF7, 0xF5, 0xF0)
    } finally { $screen.Dispose() }
    $share = [Math]::Round(100.0 * $match / ($w * $h), 1)
    Assert ($share -ge 60) "$Where`: page area is off-white F7F5F0 ($share% of ${w}x${h})"
    # No grey frame round the page: it spans the window's client area (the
    # header control can overhang it by a pixel or two at some scales) and
    # meets the header's bottom edge.
    $client = [KaleoCi.Pages]::ClientOnScreen($Window)
    $header = Get-WindowRect ([KaleoCi.Pages]::GetDlgItem($Window, 1034))
    Assert ([Math]::Abs($r.Left - $client[0]) -le 1 -and [Math]::Abs($r.Right - $client[2]) -le 1) `
        "$Where`: page spans the window ($($r.Left)..$($r.Right), window $($client[0])..$($client[2]))"
    Assert ($r.Top - $header.Bottom -ge 0 -and $r.Top - $header.Bottom -le 2) `
        "$Where`: page starts at the header ($($r.Top), header ends at $($header.Bottom))"
}

$welcome = "Kaleo Dock replaces your taskbar with a dock. It installs just for you and doesn't change Windows. Quit it any time and your taskbar is back."
# The Finish page's text. Only someone new reads the first three lines: once
# Kaleo Dock has run on this account, the free days have started.
$finish = 'Right-click the dock to add widgets, open Settings or quit.'
$finishNew = "Every feature is free for 7 days from the first start.`r`n`r`nKaleo Dock starts with Windows. You can turn that off in Settings, General.`r`n`r`nAlt+1 to Alt+7 change the Scene, Alt+0 goes back.`r`n`r`n$finish"
$script:readNew = 0
# A label's text fits: under its last line the label is empty. Text too long
# for its label is cut off at the label's bottom edge. -Rows is how much is
# looked at, at 100%: less than the text's last line may lawfully reach.
function Assert-TextFits([IntPtr]$Label, [string]$Where, [int]$Rows = 10) {
    $r = Get-WindowRect $Label
    $w = $r.Right - $r.Left
    $h = [Math]::Round($Rows * [KaleoCi.Native]::GetDpiForWindow($Label) / 96)
    $screen = Get-ScreenBitmap $r.Left ($r.Bottom - $h) $w $h
    try {
        $a = Get-Pixels $screen
        $match = [KaleoCi.Pages]::Matching($a.Bytes, $a.Stride, $w, $h, 0xF7, 0xF5, 0xF0)
    } finally { $screen.Dispose() }
    Assert ($match -eq $w * $h) "$Where`: the text ends above the label's bottom edge ($($w * $h - $match) pixels of it in the last $h rows)"
}
# Text that must never be on a page: the folder page, the reinstall page and
# the generic setup wording the owner asked us to drop.
$banned = 'Install Location|Destination Folder|Choose Install|already installed|close all other applications|system files|uninstall before installing'

# One walk. With -AsAdmin the installer has administrator rights: it must
# then have the warm-up run as the user, and wait for it on the same page.
function Test-InstallerPages([string]$Prefix, [switch]$AsAdmin) {
    $proc = if ($AsAdmin) { Start-Process -FilePath $Installer -PassThru } else { Get-Process -Id ([KaleoCi.Pages]::StartWithoutAdmin($Installer)) }
    [void]$proc.Handle # so that HasExited can be read once it has gone
    Wait-Until -TimeoutMs 30000 -What 'installer window' -Condition {
        $script:setup = Find-Window 'Kaleo Dock Setup'
        $script:setup -ne [IntPtr]::Zero -and (Get-MainButton $script:setup).Enabled
    } | Out-Null
    $hwnd = $script:setup
    Start-Sleep -Milliseconds 500

    Write-Host "$Prefix 1. Welcome"
    $controls = Get-Controls $hwnd
    $texts = ($controls | ForEach-Object Text) -join "`n"
    Assert ($texts -match 'Welcome to Kaleo Dock') 'welcome title'
    Assert ($controls.Text -contains $welcome) 'welcome text, word for word'
    Assert ((Get-MainButton $hwnd).Text -eq 'Install') "main button reads Install (got '$((Get-MainButton $hwnd).Text)')"
    Assert ($texts -notmatch $banned) 'no folder, reinstall or system-files wording'
    Assert-Crisp $hwnd (Get-SideImageControl $hwnd) 'side' "$Prefix welcome"
    Save-Shot $hwnd "$Prefix-1-welcome"

    Write-Host "$Prefix 2. Installing"
    $known = Test-Path (Join-Path $script:DataDir 'license*.json')
    (Get-MainButton $hwnd).Hwnd | ForEach-Object { [KaleoCi.Pages]::Click($_) }
    $seen = New-Object System.Collections.Generic.HashSet[string]
    $shotTaken = $false
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt 120000) {
        $controls = Get-Controls $hwnd
        foreach ($t in $controls.Text) { if ($t) { [void]$seen.Add($t) } }
        if (-not $shotTaken -and ($controls.Text -contains 'Getting Kaleo Dock ready')) {
            # The page moves on by itself, so both pictures are taken at
            # once, then checked to be of this page.
            Assert-Crisp $hwnd ([KaleoCi.Pages]::GetDlgItem($hwnd, 1046)) 'header' "$Prefix installing" -Quick
            Save-Shot $hwnd "$Prefix-2-installing" -Quick
            Assert-PageColour $hwnd "$Prefix installing"
            Assert ((Get-MainButton $hwnd).Text -ne 'Finish') "$Prefix installing: still on the Installing page after its checks and screenshot"
            $shotTaken = $true
        }
        if ((Get-MainButton $hwnd).Text -eq 'Finish') { break }
        Start-Sleep -Milliseconds 40
    }
    $all = $seen -join "`n"
    $skipped = Test-WarmUpSkipped (Find-InstalledDock)
    $rights = if ($AsAdmin) { 'with' } else { 'without' }
    Assert $shotTaken "status line 'Getting Kaleo Dock ready' shown while it gets ready"
    Assert (-not $skipped) "$rights administrator rights the warm-up is not skipped"
    Assert ($all -notmatch $banned) 'no folder or reinstall page on the way'
    Assert ((Get-MainButton $hwnd).Text -eq 'Finish') 'moves on to Finish by itself'

    Write-Host "$Prefix 3. Finish"
    Start-Sleep -Milliseconds 300
    $controls = Get-Controls $hwnd
    $run = $controls | Where-Object { ($_.Text -replace '&', '') -eq 'Run Kaleo Dock' }
    $desktop = $controls | Where-Object { ($_.Text -replace '&', '') -eq 'Create a desktop shortcut' }
    Assert ($null -ne $run -and $run.Checked -eq 1) "'Run Kaleo Dock' is there and ticked"
    Assert ($null -ne $desktop -and $desktop.Checked -eq 0) "'Create a desktop shortcut' is there and unticked"
    Assert ((($controls | ForEach-Object Text) -join "`n") -match 'Kaleo Dock is installed') 'finish title'
    $says = $controls | Where-Object Text -eq $(if ($known) { $finish } else { $finishNew }) | Select-Object -First 1
    Assert ($null -ne $says) "finish text for someone $(if ($known) { 'who has used it: no free days' } else { 'new: the free days, the start with Windows and the Scenes'' keys' })"
    if ($says) { Assert-TextFits $says.Hwnd "$Prefix finish" }
    if (-not $known) { $script:readNew++ }
    Assert-Crisp $hwnd (Get-SideImageControl $hwnd) 'side' "$Prefix finish"
    Save-Shot $hwnd "$Prefix-3-finish"

    $offset = Get-LogLength
    (Get-MainButton $hwnd).Hwnd | ForEach-Object { [KaleoCi.Pages]::Click($_) }
    Wait-Until -TimeoutMs 15000 -What 'installer exit' -Condition { $proc.HasExited } | Out-Null
    Wait-Until -TimeoutMs 30000 -What 'the dock starts from the finish page' -Condition { (Read-LogSince $offset) -match 'dock_visible_ms=' } | Out-Null
    Assert $true 'Finish runs Kaleo Dock'
    $shortcut = Join-Path ([Environment]::GetFolderPath('Desktop')) 'Kaleo Dock.lnk'
    Assert (-not (Test-Path $shortcut)) 'no desktop shortcut unless ticked'

    $dock = Find-InstalledDock
    $running = Get-Process -Name 'kaleo-dock' -ErrorAction SilentlyContinue | Select-Object -First 1
    # Hidden first, so that giving it back below means something.
    $hidden = $true
    try { Wait-Until -TimeoutMs 10000 -What 'taskbar hidden' -Condition { -not (Test-TaskbarVisible) } | Out-Null } catch { $hidden = $false }
    Assert $hidden 'the dock hides the taskbar'
    Stop-Dock $dock $running
    Wait-Until -TimeoutMs 20000 -What 'taskbar back' -Condition { Test-TaskbarVisible } | Out-Null
    Assert $true 'quit restores the taskbar'
}

# The uninstaller of the installed copy, at its first page.
function Open-Uninstaller {
    $dock = Find-InstalledDock
    $dir = Split-Path $dock
    [void][KaleoCi.Pages]::StartWithoutAdmin((Join-Path $dir 'uninstall.exe'))
    # The uninstaller runs from a copy of itself in %TEMP%, so look for its
    # window by title in any process.
    try {
        Wait-Until -TimeoutMs 30000 -What 'uninstaller window' -Condition {
            $p = Get-Process | Where-Object { $_.MainWindowTitle -match 'Uninstall' -and $_.MainWindowTitle -match 'Kaleo Dock' } | Select-Object -First 1
            $script:un = if ($p) { $p.MainWindowHandle } else { [IntPtr]::Zero }
            $script:un -ne [IntPtr]::Zero -and (Get-MainButton $script:un).Enabled
        } | Out-Null
    } catch {
        Write-Host 'Windows open now:'
        Get-Process | Where-Object MainWindowTitle | ForEach-Object { Write-Host "  $($_.ProcessName): '$($_.MainWindowTitle)'" }
        throw
    }
    Start-Sleep -Milliseconds 500
    return $script:un
}

# The whole text of the uninstaller's first page can be read. Its label holds
# three lines and the text fills them, so the look is at the bottom 8 rows
# only: nothing of a third line gets there, and a fourth would.
function Assert-UninstallTextFits([IntPtr]$Hwnd, [string]$Where) {
    $says = @(Get-Controls $Hwnd | Where-Object { $_.Text -match 'widgets, settings and license key stay' })
    Assert ($says.Count -eq 1) "$Where`: the page says what stays"
    if ($says.Count -eq 1) { Assert-TextFits $says[0].Hwnd $Where 8 }
}

# At each display scale: the uninstaller's first page, read and cancelled.
# Its lines break elsewhere at another scale.
function Test-UninstallText([string]$Prefix) {
    Write-Host "$Prefix 4. The uninstaller's first page"
    $dock = Find-InstalledDock
    $hwnd = Open-Uninstaller
    Assert-UninstallTextFits $hwnd "$Prefix uninstall confirm"
    Save-Shot $hwnd "$Prefix-4-uninstall-confirm"
    [KaleoCi.Pages]::Click([KaleoCi.Pages]::GetDlgItem($hwnd, 2)) # Cancel
    Wait-Until -TimeoutMs 15000 -What 'the uninstaller closed' -Condition { -not [KaleoCi.Pages]::IsWindow($hwnd) } | Out-Null
    Assert (Test-Path $dock) "$Prefix uninstall confirm: Cancel leaves Kaleo Dock installed"
}

function Test-UninstallerPages {
    $dock = Find-InstalledDock
    $hwnd = Open-Uninstaller
    Write-Host 'uninstall 1. Confirm'
    $controls = Get-Controls $hwnd
    $keep = $controls | Where-Object { ($_.Text -replace '&', '') -eq 'Also remove my settings' }
    Assert ($null -ne $keep -and $keep.Checked -eq 0) "'Also remove my settings' is there and unticked"
    Assert-UninstallTextFits $hwnd 'uninstall confirm'
    Assert (@($controls | Where-Object { $_.Text -match 'app times and the last songs .* Tick the box below to remove them too' }).Count -eq 1) 'the page names the app times and the last songs, which stay too (KD-296)'
    Assert (@($controls | Where-Object { $_.Text -match 'accounts and the calendar link you connected go' }).Count -eq 1) 'the page says that the accounts and the calendar link go (KD-296)'
    Assert ((Get-MainButton $hwnd).Text -eq 'Uninstall') 'main button reads Uninstall'
    Assert-Crisp $hwnd ([KaleoCi.Pages]::GetDlgItem($hwnd, 1046)) 'header' 'uninstall confirm'
    Assert-PageColour $hwnd 'uninstall confirm'
    Save-Shot $hwnd 'uninstall-1-confirm'
    (Get-MainButton $hwnd).Hwnd | ForEach-Object { [KaleoCi.Pages]::Click($_) }
    Wait-Until -TimeoutMs 60000 -What 'uninstall done' -Condition {
        # The button reads Close from the start, and is off until it is done.
        -not [KaleoCi.Pages]::IsWindowVisible($hwnd) -or ((Get-MainButton $hwnd).Text -eq 'Close' -and (Get-MainButton $hwnd).Enabled)
    } | Out-Null
    if ([KaleoCi.Pages]::IsWindowVisible($hwnd)) {
        Assert-PageColour $hwnd 'uninstall done'
        Save-Shot $hwnd 'uninstall-2-done'
        (Get-MainButton $hwnd).Hwnd | ForEach-Object { [KaleoCi.Pages]::Click($_) }
    }
    Wait-Until -TimeoutMs 30000 -What 'app removed' -Condition { -not (Test-Path $dock) } | Out-Null
    Assert $true 'uninstall removes the app'
    Wait-Until -TimeoutMs 15000 -What 'the uninstaller closed' -Condition { -not [KaleoCi.Pages]::IsWindow($hwnd) } | Out-Null
    Assert (Test-TaskbarVisible) 'taskbar is visible after uninstall'
}

# The site says an install takes about 30 seconds. This is that time on this
# runner: from the installer's start to the dock on the screen, with nobody
# to click, on a machine Kaleo Dock was never on. Said, never judged: a
# runner's disk says little of a PC's, so it is never a red line. Then the
# copy and its files go, so the first walk is still a fresh install.
function Show-InstallTime {
    try {
        $offset = Get-LogLength
        $began = Get-Date
        $sw = [Diagnostics.Stopwatch]::StartNew()
        $setup = Start-Process -FilePath $Installer -ArgumentList '/S', '/R' -PassThru
        $null = $setup.Handle
        $setupMs = $null
        $dockMs = $null
        while ($null -eq $dockMs -and $sw.ElapsedMilliseconds -lt 180000) {
            if ($null -eq $setupMs -and $setup.HasExited) {
                $setupMs = $sw.ElapsedMilliseconds
                # The time is only said; an install that left no program fails.
                try { $null = Confirm-Install $setup $Installer $began $setupMs } catch { $script:failures += "the timed install: $($_.Exception.Message)"; throw }
            }
            if ((Read-LogSince $offset) -match 'dock_visible_ms=(\d+)') { $dockMs = $sw.ElapsedMilliseconds; $startMs = [int]$Matches[1] }
            Start-Sleep -Milliseconds 50
        }
        if ($null -eq $dockMs) { throw 'no dock after 3 minutes' }
        $line = 'Installed silently in {0:N1} s, from the installer''s start to the dock on the screen ({1:N1} s of it the dock''s own start). The site says about 30 seconds.' -f ($dockMs / 1000), ($startMs / 1000)
        Write-Host $line
        Write-Host "KALEO_INSTALL_TO_DOCK $([pscustomobject]@{ TotalMs = $dockMs; SetupEndedMs = $setupMs; DockStartMs = $startMs } | ConvertTo-Json -Compress)"
        if ($env:GITHUB_STEP_SUMMARY) { Add-Content $env:GITHUB_STEP_SUMMARY $line }
    } catch {
        Write-Host "The install time could not be read: $($_.Exception.Message)"
    } finally {
        try {
            if (-not $setup.WaitForExit(60000)) { Write-Host 'the timed installer had not ended after another minute' }
            Stop-LeftDocks
            $dock = Find-InstalledDock
            Start-Process -FilePath (Join-Path (Split-Path $dock) 'uninstall.exe') -ArgumentList '/S' -Wait
            Wait-Until -TimeoutMs 60000 -What 'the timed copy to be gone' -Condition { -not (Test-Path $dock) } | Out-Null
            Wait-Until -What 'the taskbar after the timed install' -Condition { Test-TaskbarVisible } | Out-Null
            Get-ChildItem $script:DataDir -ErrorAction SilentlyContinue | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
        } catch {
            Write-Host "Clearing up after the timed install: $($_.Exception.Message)"
        }
    }
}

# --- a PC without WebView2 ----------------------------------------------------
# Made in a real account: an administrator's, where nobody said Yes, as on
# most home PCs. In the runner's own account with its rights cut down,
# Microsoft's installer takes WebView2 away again right after it came; in a
# real account, administrator's or standard, offline first or not, it stays
# (runs 51765361320 and 51766233272).
$script:hkcu = 'HKCU:'
$script:local = $env:LOCALAPPDATA
$script:shared = Join-Path $env:PUBLIC 'kaleo-installer-pages'
function New-Buyer {
    # Its programs belong to someone else: their handles need this.
    [Diagnostics.Process]::EnterDebugMode()
    New-Item -ItemType Directory -Force $script:shared | Out-Null
    icacls $script:shared /grant '*S-1-5-32-545:(OI)(CI)M' | Out-Null
    $script:buyer = 'kaleobuyer'
    $secret = ConvertTo-SecureString "Kd!$([guid]::NewGuid().ToString('N').Substring(0, 20))" -AsPlainText -Force
    New-LocalUser -Name $script:buyer -Password $secret -AccountNeverExpires -PasswordNeverExpires | Out-Null
    foreach ($group in 'S-1-5-32-545', 'S-1-5-32-544') { Add-LocalGroupMember -SID $group -Member $script:buyer -ErrorAction SilentlyContinue }
    $script:buyerSignIn = New-Object System.Management.Automation.PSCredential("$env:COMPUTERNAME\$script:buyer", $secret)
    $sid = (Get-LocalUser $script:buyer).SID.Value
    # Its registry stays loaded as long as something of it runs.
    $script:stay = Start-Process "$env:SystemRoot\System32\PING.EXE" -ArgumentList '-n 7000 127.0.0.1' -Credential $script:buyerSignIn -LoadUserProfile -WorkingDirectory $script:shared -WindowStyle Hidden -PassThru
    Wait-Until -TimeoutMs 60000 -What "the account's registry" -Condition { Test-Path "Registry::HKEY_USERS\$sid\Software" } | Out-Null
    $script:buyerFolder = (Get-CimInstance Win32_UserProfile | Where-Object SID -eq $sid).LocalPath
    if (-not $script:buyerFolder) { throw 'the account has no folder' }
    $script:hkcu = "Registry::HKEY_USERS\$sid"
    $script:local = Join-Path $script:buyerFolder 'AppData\Local'
    $script:DataDir = Join-Path $script:local 'KaleoDock'
    $script:LogFile = Join-Path $script:DataDir 'logs\kaleo.log'
    $script:buyerSetup = Join-Path $script:shared (Split-Path $Installer -Leaf)
    Copy-Item $Installer $script:buyerSetup
    # The walk stands for a home PC only with these rights.
    $rights = Join-Path $script:shared 'rights.txt'
    Invoke-AsBuyer "whoami /groups > `"$rights`"" 60000
    $said = Get-Content $rights -Raw
    Assert ($said -match 'S-1-5-32-544\s+Group used for deny only' -and $said -match 'S-1-16-8192') "an administrator's account in which nobody said Yes"
}
# Runs a command line as that account, with its own folders. With a time it
# waits for the end; without one the command is a program to leave running.
function Invoke-AsBuyer([string]$Command, [int]$TimeoutMs = 0) {
    $script:asked = 1 + $script:asked
    $file = Join-Path $script:shared "ask-$script:asked.cmd"
    $done = Join-Path $script:shared "ask-$script:asked.done"
    $lines = @('@echo off', "set `"USERNAME=$script:buyer`"", "set `"USERPROFILE=$script:buyerFolder`"",
        "set `"LOCALAPPDATA=$script:local`"", "set `"APPDATA=$script:buyerFolder\AppData\Roaming`"",
        "set `"TEMP=$script:local\Temp`"", "set `"TMP=$script:local\Temp`"",
        $(if ($TimeoutMs) { $Command } else { "start `"`" $Command" }), "> `"$done`" echo %errorlevel%")
    Set-Content $file -Value $lines -Encoding ascii
    Start-Process $file -Credential $script:buyerSignIn -LoadUserProfile -WorkingDirectory $script:shared -WindowStyle Hidden
    if ($TimeoutMs) { Wait-Until -TimeoutMs $TimeoutMs -What "the account's own '$Command'" -Condition { (Test-Path $done) -and "$(Get-Content $done -Raw)".Trim() } | Out-Null }
}
# The program that a window belongs to, held so that its end can be read.
function Get-Owner([IntPtr]$Hwnd) {
    $id = [uint32]0
    [void][KaleoCi.Layers]::GetWindowThreadProcessId($Hwnd, [ref]$id)
    $owner = Get-Process -Id $id
    [void]$owner.Handle
    return $owner
}
function Get-WebView2 {
    foreach ($key in 'HKLM:\SOFTWARE\WOW6432Node', "$script:hkcu\SOFTWARE") {
        $version = (Get-ItemProperty "$key\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" -ErrorAction SilentlyContinue).pv
        if ($version -and $version -ne '0.0.0.0') { return "$version, $(if ($key -like 'HKLM*') { 'for the PC' } else { 'for this account' })" }
    }
}
# With Microsoft's own uninstaller, as Windows' list of apps runs it.
function Remove-WebView2 {
    Get-Process msedgewebview2 -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    $its = 'Microsoft\EdgeWebView\Application\*\Installer\setup.exe'
    Get-ChildItem "${env:ProgramFiles(x86)}\$its" -ErrorAction SilentlyContinue | ForEach-Object {
        Start-Process -FilePath $_.FullName -ArgumentList '--uninstall', '--msedgewebview', '--force-uninstall', '--system-level' -Wait
    }
    Get-ChildItem "$script:local\$its" -ErrorAction SilentlyContinue | ForEach-Object {
        $took = [Diagnostics.Stopwatch]::StartNew()
        Invoke-AsBuyer "`"$($_.FullName)`" --uninstall --msedgewebview --force-uninstall" 120000
        Write-Host "  Microsoft's uninstaller in the account: $([int]$took.Elapsed.TotalSeconds) s"
    }
    # The account's uninstaller may still be at it when its command has ended.
    try { Wait-Until -TimeoutMs 60000 -What 'WebView2 to go' -Condition { -not (Get-WebView2) } | Out-Null } catch { Write-Host "  $_" }
    $left = Get-WebView2
    if ($left) { throw "WebView2 is still on this machine: $left" }
}
# Offline for Microsoft's download alone: the runner itself needs its line.
$hostsFile = "$env:WINDIR\System32\drivers\etc\hosts"
$hostsBefore = Get-Content $hostsFile -Raw
function Set-Online([bool]$Online) {
    $names = 'msedge.api.cdp.microsoft.com', 'msedge.sf.dl.delivery.mp.microsoft.com', 'msedge.b.tlu.dl.delivery.mp.microsoft.com', 'msedge.f.tlu.dl.delivery.mp.microsoft.com'
    $lines = if ($Online) { '' } else { "`r`n" + (($names | ForEach-Object { "0.0.0.0 $_" }) -join "`r`n") + "`r`n" }
    Set-Content $hostsFile -Value ($hostsBefore + $lines) -NoNewline
    Clear-DnsClientCache
}
function Wait-MessageBox([string]$Title, [int]$TimeoutMs, [string]$What) {
    Wait-Until -TimeoutMs $TimeoutMs -What $What -Condition { ($script:box = [KaleoCi.Pages]::MessageBox($Title)) -ne [IntPtr]::Zero } | Out-Null
    $text = [KaleoCi.Pages]::Text([KaleoCi.Pages]::GetDlgItem($script:box, 0xFFFF))
    Write-Host "  it says: $($text -replace '\s+', ' ')"
    return $text
}
# Presses the first of these buttons that the box has, once, and sees the box
# go. A press may be lost on a box that isn't in front (BM_CLICK), so it is
# brought there first; one that is lost all the same is said, never repeated.
function Select-Answer([int[]]$Ids) {
    $answered = $script:box
    $button = $Ids | ForEach-Object { [KaleoCi.Pages]::GetDlgItem($answered, $_) } | Where-Object { $_ -ne [IntPtr]::Zero } | Select-Object -First 1
    if (-not $button) { throw "the box has no button $($Ids -join ' or ')" }
    $name = [KaleoCi.Pages]::Text($button) -replace '&', ''
    # Said: the press that got no answer in run 51752052594 came without this.
    Write-Host "  the box was in front by itself: $([KaleoCi.Native]::GetForegroundWindow() -eq $answered)"
    [void][KaleoCi.Pages]::SetForegroundWindow($answered)
    Start-Sleep -Milliseconds 250
    [KaleoCi.Pages]::Click($button)
    Wait-Until -TimeoutMs 10000 -What "the box to go after $name (the press didn't arrive)" -Condition { -not [KaleoCi.Pages]::IsWindow($answered) } | Out-Null
    Write-Host "  chose $name"
}
# Where Windows says that WebView2 is here, every place there is, as it is:
# with no value, an empty one and a key that isn't there told apart.
function Get-WebView2Places {
    $at = 'Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
    foreach ($root in 'HKLM:\SOFTWARE\WOW6432Node', 'HKLM:\SOFTWARE', "$script:hkcu\SOFTWARE", "$script:hkcu\SOFTWARE\WOW6432Node") {
        $key = Get-Item "$root\$at" -ErrorAction SilentlyContinue
        "$($root -replace 'Registry::HKEY_USERS\\[^\\]+', 'HKCU' -replace ':', '') $(if (-not $key) { 'no key' } elseif ($key.GetValueNames() -notcontains 'pv') { 'no pv' } else { "pv = '$($key.GetValue('pv'))' ($($key.GetValueKind('pv')))" })"
    }
}
function Get-MicrosoftsPrograms {
    (Get-Process -Name 'MicrosoftEdge*', 'setup' -ErrorAction SilentlyContinue | Sort-Object Id | ForEach-Object { "$($_.ProcessName) ($($_.Id))" }) -join ', '
}
# What is left of WebView2 where a program looks for it: the installer reads
# Clients, WebView2's own loader ClientState and the folder it names.
function Show-WebView2Left {
    Write-Host "  Microsoft's programs: $(Get-MicrosoftsPrograms)"
    foreach ($root in 'HKLM:\SOFTWARE\WOW6432Node', 'HKLM:\SOFTWARE', "$script:hkcu\SOFTWARE") {
        foreach ($list in 'Clients', 'ClientState') {
            $key = Get-Item "$root\Microsoft\EdgeUpdate\$list\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" -ErrorAction SilentlyContinue
            if ($key) { Write-Host "  left in $($root -replace 'Registry::HKEY_USERS\\[^\\]+', 'HKCU') ${list}: $(($key.GetValueNames() | ForEach-Object { "$_ = $("$($key.GetValue($_))" -replace [regex]::Escape($script:buyerFolder), '~')" }) -join '; ')" }
        }
    }
    foreach ($place in "${env:ProgramFiles(x86)}\Microsoft\EdgeWebView", "$script:local\Microsoft\EdgeWebView") {
        $files = @(Get-ChildItem $place -Recurse -File -ErrorAction SilentlyContinue)
        Write-Host "  $($files.Count) files left in $($place -replace [regex]::Escape($script:buyerFolder), '~')$(if ($files) { ": $(($files | Select-Object -First 12 | ForEach-Object { $_.FullName.Substring($place.Length) }) -join ', ')" })"
    }
}
# Kaleo's own message at a start without WebView2. Tauri has one too, titled
# "Error", which the dock then waits behind until its OK (run 51768016432: a
# minute, till the watchdog ended it). Nobody should meet that one: each is
# shown, closed as a person would, and counted.
function Wait-DocksMessage([int]$TimeoutMs) {
    $script:others = 0
    $script:taskbarAway = $false
    Wait-Until -TimeoutMs $TimeoutMs -What 'what a start without WebView2 says' -Condition {
        $other = Find-Window 'Error'
        if ($other -ne [IntPtr]::Zero -and [KaleoCi.Pages]::IsWindowVisible($other)) {
            $script:others++
            $all = [Windows.Automation.AutomationElement]::FromHandle($other).FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)
            Write-Host "  a box titled Error, of $((Get-Owner $other).ProcessName): $((($all | ForEach-Object { $_.Current.Name } | Where-Object { $_ } | Select-Object -Unique) -join ' | ') -replace '\s+', ' ')"
            Save-Shot $other "webview2-4-other-$script:others"
            [KaleoCi.Pages]::Close($other)
            Wait-Until -TimeoutMs 10000 -What 'that box to go' -Condition { -not [KaleoCi.Pages]::IsWindow($other) } | Out-Null
        }
        if (-not (Test-TaskbarVisible)) { $script:taskbarAway = $true }
        $box = [KaleoCi.Pages]::MessageBox('Kaleo Dock')
        if ($box -eq [IntPtr]::Zero) { return $false }
        $script:shownAt = Get-Date
        # Before anything here brings it there.
        Start-Sleep -Milliseconds 300
        $script:inFront = [KaleoCi.Native]::GetForegroundWindow() -eq $box
        return $true
    } | Out-Null
    return Wait-MessageBox 'Kaleo Dock' 5000 'what a start without WebView2 says'
}
# What the installer and Microsoft's are at, for a wait that didn't end well.
function Show-Getting {
    Write-Host "  the installer's page: $(((Get-Controls $script:setup).Text | Where-Object { $_ }) -join ' | ')"
    Write-Host "  Microsoft's: $(Get-MicrosoftsPrograms)"
    Write-Host "  this script reads: $((Get-WebView2Places) -join '; ')"
    # The same as the account itself reads it.
    $told = Join-Path $script:shared 'webview2-as-installer.txt'
    Remove-Item $told -ErrorAction SilentlyContinue
    $key = 'Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
    try {
        foreach ($root in 'HKLM\SOFTWARE\WOW6432Node', 'HKCU\SOFTWARE') { Invoke-AsBuyer "reg query `"$root\$key`" /v pv >> `"$told`" 2>&1" 15000 }
    } catch { Write-Host "  $_" }
    Get-Content $told -ErrorAction SilentlyContinue | Where-Object { $_.Trim() } | ForEach-Object { Write-Host "  the account itself reads: $_" }
    $since = (Get-Date).AddMinutes(-20)
    $logs = foreach ($place in "$env:ProgramData\Microsoft\EdgeUpdate", "$script:local\Microsoft\EdgeUpdate", "$script:local\Temp") {
        Get-ChildItem $place -Filter '*.log' -Recurse -ErrorAction SilentlyContinue | Where-Object { $_.Name -match 'edge' -and $_.LastWriteTime -gt $since }
    }
    if (-not $logs) { Write-Host '  Microsoft wrote no log in the last 20 minutes' }
    foreach ($log in $logs) {
        Write-Host "  the end of $($log.FullName):"
        Get-Content $log.FullName -Tail 60 -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "    $_" }
    }
}
# The finish page after Retry. The box coming back is an answer too: the
# download failed again, and nobody will press anything here.
function Wait-FinishOrBox([int]$TimeoutMs) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $said = $was = ''
    while ($clock.ElapsedMilliseconds -lt $TimeoutMs) {
        $is = "$((Get-WebView2Places | Where-Object { $_ -match 'pv = ' }) -join '; ') | $(Get-MicrosoftsPrograms)"
        if ($is -ne $was) { Write-Host "  $(Get-Date -Format 'HH:mm:ss.fff') WebView2: $is"; $was = $is }
        if ((Get-MainButton $script:setup).Text -eq 'Finish') { return }
        $now = "$((Get-Controls $script:setup).Text -match 'WebView2' | Select-Object -Last 1)"
        if ($now -and $now -ne $said) { Write-Host "  after $([int]$clock.Elapsed.TotalSeconds) s its page says: $now"; $said = $now }
        $box = [KaleoCi.Pages]::MessageBox('Kaleo Dock Setup')
        if ($box -ne [IntPtr]::Zero) {
            $text = [KaleoCi.Pages]::Text([KaleoCi.Pages]::GetDlgItem($box, 0xFFFF)) -replace '\s+', ' '
            $after = [int]$clock.Elapsed.TotalSeconds
            Write-Host "  $(Get-Date -Format 'HH:mm:ss.fff') the box is back: $text"
            $script:box = $box
            Save-Shot $box 'webview2-5-again'
            Show-Getting
            throw "after $after s online the box is back: $text"
        }
        Start-Sleep -Milliseconds 100
    }
    Save-Shot $script:setup 'webview2-5-waiting'
    Show-Getting
    throw "Timed out after $TimeoutMs ms waiting for: the finish page"
}
function Start-Installing {
    Invoke-AsBuyer "`"$script:buyerSetup`""
    Wait-Until -TimeoutMs 30000 -What 'installer window' -Condition {
        ($script:setup = Find-Window 'Kaleo Dock Setup') -ne [IntPtr]::Zero -and (Get-MainButton $script:setup).Enabled
    } | Out-Null
    $setup = Get-Owner $script:setup
    Start-Sleep -Milliseconds 500
    [KaleoCi.Pages]::Click((Get-MainButton $script:setup).Hwnd)
    return $setup
}
# The busiest adapter's: a cloud machine can show one line as two adapters,
# and their sum would count every byte twice.
function Get-Received { (Get-NetAdapterStatistics | Measure-Object ReceivedBytes -Maximum).Maximum }

# What the walk hasn't come to the end of. One that stops early says so.
$script:unjudged = @('Cancel', 'Retry', 'Finish and Quit', 'WebView2 taken off the PC later')
function Set-Judged([string]$Part) { $script:unjudged = @($script:unjudged | Where-Object { $_ -ne $Part }) }

function Test-WithoutWebView2 {
    New-Buyer
    Write-Host "This runner has WebView2 $(Get-WebView2)"
    Remove-WebView2

    Write-Host '== No WebView2 and no line to Microsoft: Cancel'
    Set-Online $false
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $setup = Start-Installing
    Wait-Until -TimeoutMs 20000 -What 'the line about WebView2' -Condition {
        $script:line = (Get-Controls $script:setup).Text -match '^Getting WebView2 from Microsoft'
        [bool]$script:line
    } | Out-Null
    Save-Shot $script:setup 'webview2-1-getting' -Quick
    $text = Wait-MessageBox 'Kaleo Dock Setup' 300000 'what it says offline'
    Write-Host "  after $([int]$clock.Elapsed.TotalSeconds) s"
    Assert ($text -match 'needs WebView2 from Microsoft' -and $text -match 'online, then choose Retry') 'the message names what is missing and what to do'
    Assert (Test-TaskbarVisible) 'the Windows taskbar is there meanwhile'
    Save-Shot $script:box 'webview2-2-offline'
    Select-Answer 2
    Wait-Until -TimeoutMs 10000 -What 'the page after Cancel' -Condition { ((Get-Controls $script:setup).Text -join "`n") -match "Kaleo Dock isn't installed\. Go online" } | Out-Null
    Assert $true 'the page says that it is not installed'
    Save-Shot $script:setup 'webview2-3-cancelled'
    $dock = Join-Path $script:local 'Kaleo Dock\kaleo-dock.exe'
    Assert (-not (Test-Path $dock)) 'nothing of Kaleo Dock was installed'
    [void]$setup.CloseMainWindow()
    if (-not $setup.WaitForExit(10000)) { [KaleoCi.Pages]::Click((Get-MainButton $script:setup).Hwnd); [void]$setup.WaitForExit(10000) }
    Assert $setup.HasExited 'the installer closes'
    Assert (Test-TaskbarVisible) 'the Windows taskbar is there after it'

    Set-Judged 'Cancel'
    Write-Host '== The same, then online: Retry'
    $setup = Start-Installing
    [void](Wait-MessageBox 'Kaleo Dock Setup' 300000 'what it says offline')
    Set-Online $true
    $before = Get-Received
    $clock.Restart()
    Select-Answer 4
    try { Wait-FinishOrBox 890000 } catch {
        # Red either way. Whether a person gets on from there is said too.
        Assert $false $_.Exception.Message
        if ($_.Exception.Message -notmatch 'the box is back') { return }
        Write-Host '== The box came back: Retry once more, as a person would'
        Select-Answer 4
        Wait-FinishOrBox 600000
        Write-Host '  the second Retry got to the finish page'
    }
    $line = 'On a PC without WebView2 the install took {0:N0} s on this runner, with {1:N0} MB received.' -f $clock.Elapsed.TotalSeconds, (((Get-Received) - $before) / 1MB) # -f binds before /
    Write-Host $line
    if ($env:GITHUB_STEP_SUMMARY) { Add-Content $env:GITHUB_STEP_SUMMARY $line }
    Assert ([bool](Get-WebView2)) "WebView2 is here: $(Get-WebView2)"
    Set-Judged 'Retry'
    $offset = Get-LogLength
    [KaleoCi.Pages]::Click((Get-MainButton $script:setup).Hwnd)
    Wait-Until -TimeoutMs 60000 -What 'the dock starts from the finish page' -Condition { (Read-LogSince $offset) -match 'dock_visible_ms=' } | Out-Null
    Assert $true 'Finish runs Kaleo Dock'
    Assert (Test-Path $dock) 'Kaleo Dock is in the account'
    $running = Get-Process -Name 'kaleo-dock' | Select-Object -First 1
    [void]$running.Handle
    Invoke-AsBuyer "`"$dock`" --quit" 30000
    Assert ($running.WaitForExit(15000) -and $running.ExitCode -eq 0) 'the dock quits'
    Wait-Until -TimeoutMs 20000 -What 'taskbar back' -Condition { Test-TaskbarVisible } | Out-Null

    Set-Judged 'Finish and Quit'
    Write-Host '== Installed, and WebView2 taken off the PC later'
    Remove-WebView2
    Show-WebView2Left
    $offset = Get-LogLength
    $clock.Restart()
    Invoke-AsBuyer "`"$dock`""
    $text = Wait-DocksMessage 120000
    $started = Get-Owner $script:box
    $took = ($script:shownAt - $started.StartTime).TotalSeconds
    Write-Host ('  {0:N1} s after {1} started' -f $took, $started.ProcessName)
    $names = $text -match 'needs WebView2 from Microsoft' -and $text -match 'installer again'
    Assert $names 'the message names what is missing and what to do'
    Assert ($script:others -eq 0) "no other box came before it ($script:others)"
    # The orchestrator's ruling for KD-320: looked for before any window is
    # made or the taskbar hidden, said within 3 seconds, in front.
    Assert ($started.ProcessName -eq 'kaleo-dock' -and $took -le 3) ('the dock itself says it within 3 s ({0}, {1:N1} s)' -f $started.ProcessName, $took)
    Assert $script:inFront 'the message is in front by itself'
    Assert ((Read-LogSince $offset) -notmatch 'a web view is asked for') 'no window was asked for before it'
    Assert (-not $script:taskbarAway) 'the Windows taskbar was never away until then'
    if (-not $names) {
        # The dock's own words since its start, and the watchdog's.
        Write-Host "  $($started.ProcessName) says it"
        Show-WebView2Left
        (Read-LogSince $offset) -split "`n" | Where-Object { $_.Trim() } | Select-Object -Last 80 | ForEach-Object { Write-Host "    dock: $($_.Trim())" }
        Get-ChildItem (Split-Path $script:LogFile) -Filter '*.log' | Where-Object { $_.Name -notlike 'kaleo*' } | ForEach-Object {
            $log = $_
            Get-Content $log.FullName -Tail 25 | ForEach-Object { Write-Host "    $($log.BaseName): $_" }
        }
    }
    Assert (Test-TaskbarVisible) 'the Windows taskbar is there'
    Save-Shot $script:box 'webview2-4-start'
    Select-Answer 2, 1 # 2 is the only button of a box with OK alone
    Assert ($started.WaitForExit(20000)) 'Kaleo Dock ends after OK'
    Assert (Test-TaskbarVisible) 'the Windows taskbar is there after it'
    Set-Judged 'WebView2 taken off the PC later'
}

if ($WithoutWebView2) {
    try { Test-WithoutWebView2 } catch { Assert $false $_.Exception.Message } finally {
        Set-Online $true
        # A walk that ended early may leave its dock: quit as its own account.
        if ($script:buyerFolder -and (Get-Process -Name 'kaleo-dock' -ErrorAction SilentlyContinue)) {
            try { Invoke-AsBuyer "`"$script:local\Kaleo Dock\kaleo-dock.exe`" --quit" 30000 } catch { Write-Host "clean-up: $_" }
        }
        Write-Shots
        if ($script:stay) { Stop-Process -Id $script:stay.Id -Force -ErrorAction SilentlyContinue }
    }
    if ($script:unjudged) { Write-Host "NOT JUDGED ($($script:unjudged.Count)): $($script:unjudged -join '; ')" }
    if ($script:failures.Count -gt 0 -or $script:unjudged) { Write-Host "`n$($script:failures.Count) check(s) failed, $($script:unjudged.Count) not judged"; exit 1 }
    Write-Host "`nA PC without WebView2: all checks passed."
    exit 0
}

# Every scale we make images for. The first walk is a fresh install, every
# later one runs over the installed copy: still Welcome, Installing, Finish,
# with no reinstall question. Windows offers a scale only when the screen
# stays at least 800 x 600 at it, so each walk takes a display mode that
# allows it, and is skipped if the runner has none.
function Get-DisplayModes {
    $modes = @()
    for ($i = 0; ; $i++) {
        $dm = New-Object KaleoCi.Native+DEVMODE
        $dm.dmSize = [System.Runtime.InteropServices.Marshal]::SizeOf($dm)
        if (-not [KaleoCi.Native]::EnumDisplaySettingsW([NullString]::Value, $i, [ref]$dm)) { break }
        $modes += [pscustomobject]@{ Width = $dm.dmPelsWidth; Height = $dm.dmPelsHeight }
    }
    return $modes | Sort-Object Width, Height -Unique
}
Write-Host '== A silent install, timed'
Show-InstallTime
$modes = Get-DisplayModes
Write-Host "Display modes: $(($modes | ForEach-Object { "$($_.Width)x$($_.Height)" }) -join ', ')"
$scales = (Get-Content (Join-Path $images 'sizes.json') -Raw | ConvertFrom-Json).scales.PSObject.Properties.Name |
    ForEach-Object { [int]$_ } | Sort-Object
$original = Get-DisplayResolution
try {
    foreach ($scale in $scales) {
        # A full HD screen where it allows the scale, otherwise the smallest
        # mode that does.
        $mode = $modes | Where-Object { $_.Width * 100 / $scale -ge 800 -and $_.Height * 100 / $scale -ge 600 } |
            Sort-Object { $_.Width -lt 1920 }, { $_.Width * $_.Height } | Select-Object -First 1
        if (-not $mode) { Write-Host "== $scale%: skipped, this runner has no display mode big enough"; continue }
        $result = Set-DisplayResolution $mode.Width $mode.Height
        if ($result -ne 0) { Write-Host "== $scale%: skipped, $($mode.Width)x$($mode.Height) refused (result $result)"; continue }
        Set-DisplayScale $scale
        Start-Sleep -Seconds 2
        $dpi = [KaleoCi.Native]::GetDpiForWindow([KaleoCi.Native]::FindWindowW('Shell_TrayWnd', [NullString]::Value))
        if ([Math]::Round($dpi * 100 / 96) -ne $scale) {
            Write-Host "== $scale%: skipped, Windows kept $([Math]::Round($dpi * 100 / 96))% at $($mode.Width)x$($mode.Height)"
            continue
        }
        Write-Host "== $scale% on $($mode.Width)x$($mode.Height)"
        # As someone new at every scale, for the Finish page's longer text.
        Remove-Item (Join-Path $script:DataDir 'license*.json') -Force -ErrorAction SilentlyContinue
        Test-InstallerPages "$scale"
        Test-UninstallText "$scale"
    }
} finally {
    Set-DisplayScale 100
    [void](Set-DisplayResolution $original.Width $original.Height)
    Start-Sleep -Seconds 2
}
Assert ($script:readNew -ge 1 -and (Test-Path (Join-Path $script:DataDir 'license*.json'))) 'the walks so far were someone new, the next one is not'
Write-Host '== 100%, the installer with administrator rights'
Test-InstallerPages 'admin' -AsAdmin
try { Test-UninstallerPages } finally { Write-Shots }

if ($script:failures.Count -gt 0) {
    Write-Host "`n$($script:failures.Count) check(s) failed:"
    $script:failures | ForEach-Object { Write-Host "  - $_" }
    exit 1
}
Write-Host "`nInstaller pages: all checks passed."
