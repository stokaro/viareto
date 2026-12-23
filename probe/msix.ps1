# What Windows says about a browser from a package, and how it starts with arguments.
$ErrorActionPreference = "Continue"
New-Item pics -ItemType Directory -Force | Out-Null
$version = (Invoke-RestMethod https://product-details.mozilla.org/1.0/firefox_versions.json).LATEST_FIREFOX_VERSION
$kind = if ($env:PROCESSOR_ARCHITECTURE -eq "ARM64" -or [Runtime.InteropServices.RuntimeInformation]::OSArchitecture -eq "Arm64") { "win64-aarch64" } else { "win64" }
$url = "https://archive.mozilla.org/pub/firefox/releases/$version/$kind/multi/Firefox%20Setup%20$version.msix"
"get $url"; curl.exe -sL -o firefox.msix $url
Add-AppxPackage -Path .\firefox.msix
$package = Get-AppxPackage *Firefox*; $package | Format-List Name, PackageFullName, PackageFamilyName, InstallLocation | Out-String -Width 250
"== registered apps of the user"
$apps = Get-Item HKCU:\Software\RegisteredApplications
foreach ($name in $apps.GetValueNames()) {
  $path = $apps.GetValue($name); "$name = $path"
  $key = Get-Item "HKCU:\$path" -ErrorAction SilentlyContinue
  if (-not $key) { "  no key"; continue }
  foreach ($value in $key.GetValueNames()) { "  $value = $($key.GetValue($value))" }
  $links = Get-Item "HKCU:\$path\URLAssociations" -ErrorAction SilentlyContinue
  if ($links) { foreach ($value in $links.GetValueNames()) { "  URL $value = $($links.GetValue($value))" }
    $class = $links.GetValue("https")
    if ($class) { Get-ChildItem "HKCU:\Software\Classes\$class" -Recurse -ErrorAction SilentlyContinue | ForEach-Object { "    $($_.Name)"; $k = $_; $k.GetValueNames() | ForEach-Object { "      $_ = $($k.GetValue($_))" } }
      $root = Get-Item "HKCU:\Software\Classes\$class" -ErrorAction SilentlyContinue; if ($root) { $root.GetValueNames() | ForEach-Object { "    $_ = $($root.GetValue($_))" } } } }
}
Add-Type @"
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
[ComImport, Guid("973810ae-9599-4b88-9e4d-6ee98c9552da"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IEnumAssocHandlers { [PreserveSig] int Next(uint count, [MarshalAs(UnmanagedType.Interface)] out IAssocHandler handler, out uint got); }
[ComImport, Guid("F04061AC-1659-4a3f-A954-775AA57FC083"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IAssocHandler {
  [PreserveSig] int GetName([MarshalAs(UnmanagedType.LPWStr)] out string name);
  [PreserveSig] int GetUIName([MarshalAs(UnmanagedType.LPWStr)] out string name);
  [PreserveSig] int GetIconLocation([MarshalAs(UnmanagedType.LPWStr)] out string path, out int index);
  [PreserveSig] int IsRecommended();
}
[ComImport, Guid("2e941141-7f97-4756-ba1d-9decde894a3d"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IApplicationActivationManager { [PreserveSig] int ActivateApplication([MarshalAs(UnmanagedType.LPWStr)] string app, [MarshalAs(UnmanagedType.LPWStr)] string arguments, uint options, out uint process); }
public static class Shell {
  [DllImport("shell32.dll", CharSet = CharSet.Unicode, PreserveSig = true)]
  static extern int SHAssocEnumHandlersForProtocolByApplication(string protocol, ref Guid id, [MarshalAs(UnmanagedType.Interface)] out IEnumAssocHandlers handlers);
  [DllImport("shell32.dll", CharSet = CharSet.Unicode)] static extern int SHLoadIndirectString(string s, System.Text.StringBuilder b, int n, IntPtr r);
  public static List<string> Handlers(string protocol) {
    var found = new List<string>(); var id = typeof(IEnumAssocHandlers).GUID; IEnumAssocHandlers all;
    int result = SHAssocEnumHandlersForProtocolByApplication(protocol, ref id, out all);
    if (result != 0) { found.Add("error " + result.ToString("x")); return found; }
    IAssocHandler one; uint got;
    while (all.Next(1, out one, out got) == 0 && got == 1) {
      string name, ui, icon; int index; one.GetName(out name); one.GetUIName(out ui); one.GetIconLocation(out icon, out index);
      found.Add(name + " | " + ui + " | " + icon + "," + index + " | " + one.IsRecommended());
    }
    return found;
  }
  public static string Activate(string app, string arguments) {
    var manager = (IApplicationActivationManager)Activator.CreateInstance(Type.GetTypeFromCLSID(new Guid("45BA127D-10A8-46EA-8AB7-56EA9078943C")));
    uint process; int result = manager.ActivateApplication(app, arguments, 0, out process);
    return result.ToString("x") + " process " + process;
  }
}
"@
foreach ($scheme in "https", "http", "ms-settings", "mailto", "msedge", "zoommtg") { "== handlers of $scheme"; [Shell]::Handlers($scheme) }
$id = (Get-AppxPackageManifest $package).Package.Applications.Application | ForEach-Object { $_.Id }
"== applications: $($id -join ', ')"
(Get-AppxPackageManifest $package).Package.Applications.OuterXml.Substring(0, 6000)
$user = "$($package.PackageFamilyName)!$($id | Select-Object -First 1)"
"== start $user"
[Shell]::Activate($user, "-private-window http://localhost:1/first"); Start-Sleep 15
Get-Process firefox | Where-Object MainWindowTitle | Format-Table Id, Path, MainWindowTitle | Out-String -Width 250
[Shell]::Activate($user, "-new-tab http://localhost:1/second -new-tab http://localhost:1/third"); Start-Sleep 6
Get-CimInstance Win32_Process -Filter "name='firefox.exe'" | Where-Object { $_.CommandLine -notmatch "contentproc" } | ForEach-Object { "$($_.ProcessId) $($_.CommandLine)" }
Get-Process firefox | Where-Object MainWindowTitle | Format-Table Id, MainWindowTitle | Out-String -Width 250
"== the alias"; Get-ChildItem "$env:LOCALAPPDATA\Microsoft\WindowsApps" | Format-Table Name, Length | Out-String
"== the data"
Get-ChildItem "$env:LOCALAPPDATA\Packages\$($package.PackageFamilyName)" -Recurse -Filter profiles.ini -ErrorAction SilentlyContinue | ForEach-Object { $_.FullName; Get-Content $_.FullName }
Get-ChildItem "$env:APPDATA\Mozilla" -Recurse -Filter profiles.ini -ErrorAction SilentlyContinue | ForEach-Object { $_.FullName; Get-Content $_.FullName }
$program = Join-Path $package.InstallLocation "VFS\ProgramFiles\Firefox Package Root\firefox.exe"
"program $program exists $(Test-Path $program)"
Get-Process firefox -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 3
"== start the program itself"
$p = Start-Process $program -ArgumentList "-new-tab", "http://localhost:1/direct" -PassThru; Start-Sleep 10; "exited $($p.HasExited)"
Get-Process firefox -ErrorAction SilentlyContinue | Where-Object MainWindowTitle | Format-Table Id, Path, MainWindowTitle | Out-String -Width 250
exit 0
