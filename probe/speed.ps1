# How long after a click the picker is on the screen, with a release build.
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms
Add-Type -TypeDefinition @'
using System; using System.Collections.Generic; using System.Diagnostics; using System.Runtime.InteropServices; using System.Text; using System.Threading;
public static class Eye {
  delegate bool Each(IntPtr w, IntPtr p);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each e, IntPtr p);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr w);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr w, out uint p);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr w, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr w, StringBuilder s, int n);
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr w, int a, out int v, int n);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr w, out Rect r);
  [StructLayout(LayoutKind.Sequential)] struct Rect { public int L, T, R, B; }
  public static List<string> Windows(int process) { var all = new List<string>();
    EnumWindows((w, p) => { uint id; GetWindowThreadProcessId(w, out id); if (id != process || !IsWindowVisible(w)) return true;
      int cloaked; DwmGetWindowAttribute(w, 14, out cloaked, 4); Rect r; GetWindowRect(w, out r); if (cloaked != 0 || r.R - r.L < 60 || r.B - r.T < 40) return true;
      var t = new StringBuilder(200); GetWindowText(w, t, 200); var c = new StringBuilder(200); GetClassName(w, c, 200); all.Add(w + " '" + t + "' " + c + " " + (r.R - r.L) + "x" + (r.B - r.T)); return true; }, IntPtr.Zero); return all; }
  [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr w);
  public static void Front(int process) { foreach (var w in Windows(process)) SetForegroundWindow(new IntPtr(long.Parse(w.Split(' ')[0]))); }
  public static string Click(string program, int resident, string link) {
    var clock = Stopwatch.StartNew(); var click = Process.Start(new ProcessStartInfo(program, "--open-link " + link) { UseShellExecute = false });
    long handed = -1; while (clock.ElapsedMilliseconds < 5000) { if (handed < 0 && click.HasExited) handed = clock.ElapsedMilliseconds;
      var seen = Windows(resident); if (seen.Count > 0) { long at = clock.ElapsedMilliseconds; click.WaitForExit(); if (handed < 0) handed = clock.ElapsedMilliseconds; return "visible " + at + " ms, handed over " + handed + " ms, " + seen[0]; } }
    return "no picker"; }
}
'@
$program = "$PWD\target\release\viareto.exe"; $env:VIARETO_DATA_DIR = "$PWD\speed"; New-Item speed, pics -ItemType Directory -Force | Out-Null
$utf8 = New-Object System.Text.UTF8Encoding $false
[IO.File]::WriteAllText("$env:VIARETO_DATA_DIR\settings.json", '{"schema_version":1,"primary":{"type":"prompt"},"links":{"expand":false}}', $utf8)
[IO.File]::WriteAllText("$env:VIARETO_DATA_DIR\memory.json", '{"welcomed":true}', $utf8)
"== rights"
$app = Start-Process $program -ArgumentList "--resident" -PassThru -RedirectStandardError "$PWD\pics\said.txt"; Start-Sleep 8
"  before: $([Eye]::Windows($app.Id) -join '; ')"
foreach ($n in 1..20) { "  $([Eye]::Click($program, $app.Id, "https://a.example/$n"))"; Start-Sleep -Milliseconds 700
  for ($i = 0; $i -lt 8 -and [Eye]::Windows($app.Id).Count; $i++) { if ($i) { [Eye]::Front($app.Id); Start-Sleep -Milliseconds 300 }; [System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep -Milliseconds 700 }
  if ($i -gt 1) { "    closed after $i keys" }; Start-Sleep -Milliseconds 400 }
Stop-Process -Id $app.Id -Force; Get-Content pics\said.txt
exit 0
