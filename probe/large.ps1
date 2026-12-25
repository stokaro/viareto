$ErrorActionPreference = "Continue"
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Screen2 {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] public struct Mode {
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Name; public short Spec, Driver, Size, Extra; public int Fields, X, Y, Orientation, Fixed;
    public short Color, Duplex, YRes, TT, Collate; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Form; public short Log; public int Bits, Width, Height, Flags, Frequency, a, b, c, d, e, f, g, h; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool EnumDisplaySettingsW(string device, int mode, ref Mode value);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsW(ref Mode value, int flags);
  [DllImport("user32.dll")] static extern int GetDisplayConfigBufferSizes(int flags, out int paths, out int modes);
  [DllImport("user32.dll")] static extern int QueryDisplayConfig(int flags, ref int paths, byte[] path, ref int modes, byte[] mode, IntPtr topology);
  [DllImport("user32.dll")] static extern int DisplayConfigGetDeviceInfo(byte[] value);
  [DllImport("user32.dll")] static extern int DisplayConfigSetDeviceInfo(byte[] value);
  public static string Resize(int width, int height) { Mode m = new Mode(); m.Size = (short)Marshal.SizeOf(m); EnumDisplaySettingsW(null, -1, ref m); string was = m.Width + "x" + m.Height; m.Width = width; m.Height = height; m.Fields = 0x180000; return was + " -> " + ChangeDisplaySettingsW(ref m, 0); }
  static byte[] Header(int type, int size, byte[] path) { byte[] v = new byte[size]; BitConverter.GetBytes(type).CopyTo(v, 0); BitConverter.GetBytes(size).CopyTo(v, 4); Array.Copy(path, 0, v, 8, 12); return v; }
  public static string Scale(int percent) {
    int[] all = {100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500}; int paths, modes; GetDisplayConfigBufferSizes(2, out paths, out modes);
    byte[] path = new byte[72 * paths], mode = new byte[64 * modes]; int q = QueryDisplayConfig(2, ref paths, path, ref modes, mode, IntPtr.Zero);
    byte[] get = Header(-3, 32, path); int g = DisplayConfigGetDeviceInfo(get); int least = BitConverter.ToInt32(get, 20), now = BitConverter.ToInt32(get, 24), most = BitConverter.ToInt32(get, 28);
    byte[] set = Header(-4, 24, path); BitConverter.GetBytes(Array.IndexOf(all, percent) + least).CopyTo(set, 20); int s = DisplayConfigSetDeviceInfo(set);
    return "query " + q + " get " + g + " least " + least + " now " + now + " most " + most + " set " + s; }
}
"@
New-Item pics -ItemType Directory -Force | Out-Null
(New-Object -ComObject Shell.Application).MinimizeAll()
function Take($name) { Remove-Item target\gui-capture -Recurse -ErrorAction SilentlyContinue; cargo xtask gui-capture 2>&1 | ForEach-Object { "$_" } | Out-File pics\$name.txt; "taken $name $LASTEXITCODE"; Get-Content pics\$name.txt | Select-String 'Axe|error|panicked' | Select-Object -First 12; Copy-Item target\gui-capture pics\$name -Recurse }
cargo test -p viareto-platform-windows --all-features --test shell 2>&1 | ForEach-Object { "$_" } | Select-String 'ok:|FAILED|AGAIN|panicked'
Take "plain"
"resize " + [Screen2]::Resize(1920, 1080); Start-Sleep 6
function Text($percent) { New-Item HKCU:\Software\Microsoft\Accessibility -Force | Out-Null; Set-ItemProperty HKCU:\Software\Microsoft\Accessibility TextScaleFactor $percent -Type DWord; Start-Sleep 2 }
Text 225; Take "text-225-large"
"resize " + [Screen2]::Resize(1024, 768); Start-Sleep 6; Take "text-225"
Text 100
"resize " + [Screen2]::Resize(1920, 1080); Start-Sleep 6; "scale " + [Screen2]::Scale(200); Start-Sleep 8; Take "scale-200"
exit 0
