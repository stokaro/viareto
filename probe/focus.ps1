# Who has the keyboard after Escape in the picker.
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
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr w);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  public static void Front(int process) { foreach (var w in Windows(process)) SetForegroundWindow(new IntPtr(long.Parse(w.Split(' ')[0]))); }
  public static string Click(string program, int resident, string link) {
    var clock = Stopwatch.StartNew(); var click = Process.Start(new ProcessStartInfo(program, "--open-link " + link) { UseShellExecute = false });
    long handed = -1; while (clock.ElapsedMilliseconds < 5000) { if (handed < 0 && click.HasExited) handed = clock.ElapsedMilliseconds;
      var seen = Windows(resident); if (seen.Count > 0) { long at = clock.ElapsedMilliseconds; click.WaitForExit(); if (handed < 0) handed = clock.ElapsedMilliseconds; return "visible " + at + " ms, handed over " + handed + " ms, " + seen[0]; } }
    return "no picker"; }
}
'@
cargo build -q -p viareto 2>&1 | ForEach-Object { "$_" }
$program = "$PWD\target\debug\viareto.exe"; $env:VIARETO_DATA_DIR = "$PWD\speed"; New-Item speed, pics -ItemType Directory -Force | Out-Null
$utf8 = New-Object System.Text.UTF8Encoding $false
[IO.File]::WriteAllText("$env:VIARETO_DATA_DIR\settings.json", '{"schema_version":1,"primary":{"type":"prompt"},"links":{"expand":false}}', $utf8)
[IO.File]::WriteAllText("$env:VIARETO_DATA_DIR\memory.json", '{"welcomed":true}', $utf8)
"== rights"
$app = Start-Process $program -ArgumentList "--resident" -PassThru -RedirectStandardError "$PWD\pics\said.txt"; Start-Sleep 8
"  before: $([Eye]::Windows($app.Id) -join '; ')"
$form = New-Object System.Windows.Forms.Form; $form.Text = "Writer"; $box = New-Object System.Windows.Forms.TextBox; $form.Controls.Add($box)
function Turn($ms) { $until = (Get-Date).AddMilliseconds($ms); while ((Get-Date) -lt $until) { [System.Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 20 } }
$form.Show(); $form.Activate(); $box.Focus() | Out-Null; Turn 1500
foreach ($n in 1..5) {
  $box.Text = ""; [Eye]::SetForegroundWindow($form.Handle) | Out-Null; Turn 500
  $mine = [Eye]::GetForegroundWindow() -eq $form.Handle
  $click = Start-Process $program -ArgumentList "--open-link https://a.example/$n" -PassThru; Turn 1500
  $front = [Eye]::GetForegroundWindow(); $picker = [Eye]::Windows($app.Id)
  "  round $n`: the writer was in front: $mine; picker: $($picker -join '; '); in front now: $front"
  [System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Turn 900
  "    after Escape: pickers $([Eye]::Windows($app.Id).Count), the writer is in front: $([Eye]::GetForegroundWindow() -eq $form.Handle)"
  [System.Windows.Forms.SendKeys]::SendWait("x"); Turn 500; "    typed: '$($box.Text)'" }
$form.Close()
Stop-Process -Id $app.Id -Force; Get-Content pics\said.txt
exit 0
