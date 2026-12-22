# Throwaway: which tokens Windows calls elevated on this runner.
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class P {
  [DllImport("kernel32.dll")] static extern IntPtr GetCurrentProcess();
  [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
  [DllImport("advapi32.dll", SetLastError=true)] static extern bool OpenProcessToken(IntPtr p, uint a, out IntPtr t);
  [DllImport("advapi32.dll", SetLastError=true)] static extern bool GetTokenInformation(IntPtr t, int c, out int v, int l, out int n);
  [DllImport("advapi32.dll", SetLastError=true)] static extern bool CreateRestrictedToken(IntPtr t, uint f, int a, IntPtr x, int b, IntPtr y, int c, IntPtr z, out IntPtr o);
  [DllImport("advapi32.dll", SetLastError=true)] static extern bool SaferCreateLevel(uint s, uint l, uint o, out IntPtr h, IntPtr r);
  [DllImport("advapi32.dll", SetLastError=true)] static extern bool SaferComputeTokenFromLevel(IntPtr h, IntPtr i, out IntPtr o, uint f, IntPtr r);
  [DllImport("advapi32.dll", SetLastError=true, CharSet=CharSet.Unicode)] static extern bool LogonUserW(string u, string d, string p, int t, int v, out IntPtr h);
  static string Say(IntPtr t) { int v, n; int e = GetTokenInformation(t, 20, out v, 4, out n) ? v : -1; int k = GetTokenInformation(t, 18, out v, 4, out n) ? v : -1; int r = GetTokenInformation(t, 21, out v, 4, out n) ? v : -1; return "elevation=" + e + " type=" + k + " restricted=" + r; }
  public static void Run(string user, string pass) {
    IntPtr own, o, h; OpenProcessToken(GetCurrentProcess(), 0xF01FF, out own);
    Console.WriteLine("own: " + Say(own));
    foreach (uint f in new uint[] { 1, 4, 5 }) Console.WriteLine("CreateRestrictedToken flags " + f + ": " + (CreateRestrictedToken(own, f, 0, IntPtr.Zero, 0, IntPtr.Zero, 0, IntPtr.Zero, out o) ? Say(o) : "error " + Marshal.GetLastWin32Error()));
    SaferCreateLevel(2, 0x20000, 1, out h, IntPtr.Zero);
    Console.WriteLine("Safer normal user: " + (SaferComputeTokenFromLevel(h, IntPtr.Zero, out o, 0, IntPtr.Zero) ? Say(o) : "error " + Marshal.GetLastWin32Error()));
    Console.WriteLine("standard account: " + (LogonUserW(user, ".", pass, 2, 0, out o) ? Say(o) : "error " + Marshal.GetLastWin32Error()));
  }
}
'@
Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System' | Select-Object EnableLUA, ConsentPromptBehaviorAdmin, FilterAdministratorToken | Format-List
# A standard account that lives as long as this throwaway machine.
$pass = 'P!' + [guid]::NewGuid().ToString('N').Substring(0, 20)
New-LocalUser -Name 'kaleoprobe' -Password (ConvertTo-SecureString $pass -AsPlainText -Force) | Out-Null
Add-LocalGroupMember -Group 'Users' -Member 'kaleoprobe' -ErrorAction SilentlyContinue
[P]::Run('kaleoprobe', $pass)
Remove-LocalUser -Name 'kaleoprobe'
