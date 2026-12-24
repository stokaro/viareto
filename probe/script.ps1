# The script editor in pictures, and links of services in their real apps.
$ErrorActionPreference = "Continue"
$all = Get-Content probe\pictures.ps1 -Raw
Invoke-Expression $all.Substring(0, $all.IndexOf("cargo build -q"))
cargo build -q -p viareto -p viareto-cli 2>&1 | ForEach-Object { "$_" }
$program = (Resolve-Path target\debug\viareto.exe).Path; $cli = (Resolve-Path target\debug\viareto-cli.exe).Path
$utf8 = New-Object System.Text.UTF8Encoding $false
$theme = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"
"== rights"
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Display {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] public struct Mode {
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Name;
    public short Spec, Driver, Size, Extra; public int Fields, X, Y, Turn, Fixed;
    public short Color, Duplex, YRes, TrueType, Collate;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Form;
    public short LogPixels; public int Bits, Width, Height, Flags, Rate, A, B, C, D, E, F, G, H;
  }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool EnumDisplaySettings(string device, int at, ref Mode mode);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int ChangeDisplaySettings(ref Mode mode, int flags);
  public static string Try(int width, int height) {
    Mode mode = new Mode(); mode.Size = (short)Marshal.SizeOf(typeof(Mode)); string all = "";
    for (int at = 0; EnumDisplaySettings(null, at, ref mode); at++) {
      all += mode.Width + "x" + mode.Height + " ";
      if (mode.Width == width && mode.Height == height) return "changed: " + ChangeDisplaySettings(ref mode, 0);
    }
    return "modes: " + all;
  }
}
"@
[Display]::Try(1920, 1080); Start-Sleep 3
Add-Type -AssemblyName System.Windows.Forms; $screen = [System.Windows.Forms.SystemInformation]::VirtualScreen; "screen now $screen"
(New-Object -ComObject Shell.Application).MinimizeAll()
$env:VIARETO_DATA_DIR = "$PWD\demo"; New-Item demo -ItemType Directory -Force | Out-Null
[IO.File]::WriteAllText("$PWD\demo\memory.json", '{"welcomed":true}', $utf8)
[IO.File]::WriteAllText("$PWD\demo\settings.json", @'
{"schema_version":1,"primary":{"type":"prompt"},"links":{"expand":false,"run_script":true,"script":"// Read the wiki on the mirror.\nif ($.url.hostname === 'wiki.example') {\n  $.url.hostname = 'mirror.example'\n  console.log('moved', $.url.pathname)\n}\n"}}
'@, $utf8)
foreach ($look in "light", "dark") {
  $light = [int]($look -eq "light"); Set-ItemProperty $theme AppsUseLightTheme $light; Set-ItemProperty $theme SystemUsesLightTheme $light
  $none = [IntPtr]::Zero; [void][Win]::SendMessageTimeout([IntPtr]0xFFFF, 0x1A, [IntPtr]::Zero, 'ImmersiveColorSet', 2, 2000, [ref]$none); Start-Sleep 2
  $app = Start-Process $program -PassThru -RedirectStandardError "$PWD\pics\said-$look.txt"
  $window = Wait-Window $app.Id "*Settings*"; Press-Key $window "links"; Start-Sleep 1; Press-Key $window "script"; Start-Sleep 3
  $editor = Windows-Of $app.Id | Where-Object { $_.Current.Name -like "*Script*" } | Select-Object -First 1
  if (-not $editor) { Press-Key $window "edit-script"; Start-Sleep 3; $editor = Windows-Of $app.Id | Where-Object { $_.Current.Name -like "*Script*" } | Select-Object -First 1 }
  "  windows: $((Windows-Of $app.Id | ForEach-Object { "'$($_.Current.Name)'" }) -join ', ')"
  if ($editor) { $field = Find $editor $A::AutomationIdProperty "test-link"
    $field.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue("https://wiki.example/start"); Start-Sleep 1
    Press-Key $editor "run"; Start-Sleep 2; Shoot-Window $editor "script-$look" }
  Stop-Process -Id $app.Id -Force; Get-Content "pics\said-$look.txt" }
exit 0
