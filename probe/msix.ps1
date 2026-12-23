# What Windows says about a browser from a package, and how it starts with arguments.
$ErrorActionPreference = "Continue"
New-Item pics -ItemType Directory -Force | Out-Null
$version = (Invoke-RestMethod https://product-details.mozilla.org/1.0/firefox_versions.json).LATEST_FIREFOX_VERSION
$kind = if ($env:PROCESSOR_ARCHITECTURE -eq "ARM64" -or [Runtime.InteropServices.RuntimeInformation]::OSArchitecture -eq "Arm64") { "win64-aarch64" } else { "win64" }
$url = "https://archive.mozilla.org/pub/firefox/releases/$version/$kind/multi/Firefox%20Setup%20$version.msix"
"get $url"; curl.exe -sL -o firefox.msix $url
Add-AppxPackage -Path .\firefox.msix
$package = Get-AppxPackage *Firefox*; $package | Format-List Name, PackageFullName, PackageFamilyName, InstallLocation | Out-String -Width 250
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

$user = "$($package.PackageFamilyName)!App"
$program = Join-Path $package.InstallLocation "VFS\ProgramFiles\MozillaFirefox Package Root\firefox.exe"
function Site { New-Item site\app -ItemType Directory -Force | Out-Null
  foreach ($n in "one", "two", "three", "four", "five", "six") { "<!doctype html><title>Page $n</title>" | Set-Content "site\$n.html" }
  '<!doctype html><title>Chat start</title><link rel="manifest" href="/app/manifest.json">' | Set-Content site\app\index.html
  '<!doctype html><title>Chat room 7</title><link rel="manifest" href="/app/manifest.json">' | Set-Content site\app\room7.html
  '{"name":"Test Chat","short_name":"Chat","start_url":"/app/index.html","scope":"/app/","display":"standalone","icons":[{"src":"/app/192.png","sizes":"192x192","type":"image/png"},{"src":"/app/512.png","sizes":"512x512","type":"image/png"}]}' | Set-Content site\app\manifest.json
  Add-Type -AssemblyName System.Drawing
  foreach ($n in 192, 512) { $b = New-Object Drawing.Bitmap $n, $n; $g = [Drawing.Graphics]::FromImage($b); $g.Clear([Drawing.Color]::Teal); $b.Save("$PWD\site\app\$n.png", [Drawing.Imaging.ImageFormat]::Png) } }
Site
$server = Start-Process python -ArgumentList "-m", "http.server", "8080", "--bind", "127.0.0.1", "--directory", "site" -PassThru -WindowStyle Hidden -RedirectStandardError site.log -RedirectStandardOutput site.out
function Windows($name) { Get-Process $name -ErrorAction SilentlyContinue | Where-Object MainWindowTitle | ForEach-Object { "  $($_.Id) '$($_.MainWindowTitle)' $($_.Path)" } }
function Lines($name) { Get-CimInstance Win32_Process -Filter "name='$name.exe'" | Where-Object { $_.CommandLine -notmatch "contentproc|--type=" } | ForEach-Object { "  $($_.ProcessId) $($_.CommandLine)" } }
function Data { foreach ($p in "$env:LOCALAPPDATA\Packages\$($package.PackageFamilyName)", "$env:APPDATA\Mozilla") { Get-ChildItem $p -Recurse -Filter profiles.ini -ErrorAction SilentlyContinue | ForEach-Object { "  $($_.FullName)"; (Get-Content $_.FullName | Select-String "^Path|^\[Install").Line | ForEach-Object { "    $_" } } } }
function Seen { Start-Sleep 1; "  asked: $((Get-Content site.log | Select-String 'GET (\S+html\S*)' | ForEach-Object { $_.Matches[0].Groups[1].Value }) -join ' ')" }
"== before"; Data
"== the program itself, closed: $program $(Test-Path $program)"
try { $p = Start-Process $program -ArgumentList "http://localhost:8080/one.html" -PassThru -ErrorAction Stop; Start-Sleep 15; "  exited $($p.HasExited) $($p.ExitCode)" } catch { "  $_" }
Windows firefox; Lines firefox; Data; Seen
"== the program itself, it runs"
try { $p = Start-Process $program -ArgumentList "-new-window", "http://localhost:8080/two.html" -PassThru -ErrorAction Stop; Start-Sleep 5; "  exited $($p.HasExited) $($p.ExitCode)" } catch { "  $_" }
Windows firefox; Lines firefox; Seen
"== activation while the program itself runs"
"  " + [Shell]::Activate($user, '"http://localhost:8080/three.html?a=%20b&c=d"'); Start-Sleep 5; Windows firefox; Lines firefox; Seen
$mine = Get-Process firefox -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $program }; $mine | Stop-Process -Force; Start-Sleep 3
"== activation, closed"
"  " + [Shell]::Activate($user, "http://localhost:8080/four.html"); Start-Sleep 12; Windows firefox; Lines firefox; Data; Seen
"== the program itself while the activated one runs"
try { $p = Start-Process $program -ArgumentList "http://localhost:8080/five.html" -PassThru -ErrorAction Stop; Start-Sleep 5; "  exited $($p.HasExited) $($p.ExitCode)" } catch { "  $_" }
Windows firefox; Lines firefox; Seen
$mine = Get-Process firefox -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $program }; $mine | Stop-Process -Force; Start-Sleep 3

"== web apps"
foreach ($key in "HKLM:\SOFTWARE\Policies\Google\Chrome", "HKLM:\SOFTWARE\Policies\Microsoft\Edge") { New-Item $key -Force | Out-Null
  Set-ItemProperty $key WebAppInstallForceList '[{"url":"http://localhost:8080/app/index.html","default_launch_container":"window","create_desktop_shortcut":false}]'
  Set-ItemProperty $key HideFirstRunExperience 1 -Type DWord }
$menu = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs"
$known = Get-ChildItem $menu -Recurse -Filter *.lnk | ForEach-Object FullName
$apps = (Get-Item HKCU:\Software\RegisteredApplications).GetValueNames()
$chrome = "C:\Program Files\Google\Chrome\Application\chrome.exe"; $edge = "C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"
foreach ($browser in $chrome, $edge) { Start-Process $browser -ArgumentList "--no-first-run", "--no-default-browser-check", "about:blank" }
Start-Sleep 35
$shell = New-Object -ComObject WScript.Shell
$new = Get-ChildItem $menu -Recurse -Filter *.lnk | Where-Object { $known -notcontains $_.FullName }
foreach ($file in $new) { $link = $shell.CreateShortcut($file.FullName); "  $($file.FullName)"; "    $($link.TargetPath)"; "    $($link.Arguments)" }
"  new registered: $(((Get-Item HKCU:\Software\RegisteredApplications).GetValueNames() | Where-Object { $apps -notcontains $_ }) -join ', ')"
"  handlers of https"; [Shell]::Handlers("https") | ForEach-Object { "    $_" }
Get-ChildItem HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall -ErrorAction SilentlyContinue | ForEach-Object { "  uninstall $($_.PSChildName)"; $k = $_; $k.GetValueNames() | ForEach-Object { "    $_ = $($k.GetValue($_))" } }
foreach ($file in $new | Where-Object { $_.Name -match "Chat" }) { $link = $shell.CreateShortcut($file.FullName)
  "== $($link.TargetPath) the link after the arguments"; Start-Process $link.TargetPath -ArgumentList "$($link.Arguments) http://localhost:8080/app/room7.html?last"; Start-Sleep 5; Windows chrome; Windows msedge; Seen
  "== $($link.TargetPath) the link in the switch"; Start-Process $link.TargetPath -ArgumentList "$($link.Arguments) --app-launch-url-for-shortcuts-menu-item=http://localhost:8080/app/room7.html?switch"; Start-Sleep 5; Windows chrome; Windows msedge; Seen }
Stop-Process -Id $server.Id
exit 0
