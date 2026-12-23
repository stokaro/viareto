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
  [DllImport("user32.dll")] static extern bool GetGUIThreadInfo(uint t, ref Info i);
  [StructLayout(LayoutKind.Sequential)] struct Info { public int Size, Flags; public IntPtr Active, Focus, Capture, Menu, Move, Caret; public Rect R; }
  public static string Name(IntPtr w) { var t = new StringBuilder(200); GetWindowText(w, t, 200); var c = new StringBuilder(200); GetClassName(w, c, 200); return "'" + t + "' " + c; }
  public static string Focus() { var i = new Info(); i.Size = Marshal.SizeOf(typeof(Info)); GetGUIThreadInfo(0, ref i); return i.Focus == IntPtr.Zero ? "nothing" : Name(i.Focus); }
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
function Front-Is { $w = [Eye]::GetForegroundWindow(); if ($w -eq $form.Handle) { "the writer" } else { [Eye]::Name($w) } }
function To-Writer { for ($k = 0; $k -lt 6; $k++) { [Eye]::SetForegroundWindow($form.Handle) | Out-Null; Turn 400; if ([Eye]::GetForegroundWindow() -eq $form.Handle) { return }
    "    in the way: $(Front-Is)" | Out-Host; [System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Turn 500 } }
function Press($key) { [System.Windows.Forms.SendKeys]::SendWait($key); Turn 900 }
function Click-Link($n) { Start-Process $program -ArgumentList "--open-link https://a.example/$n" -PassThru | Out-Null; Turn 1500 }
"  one question"
foreach ($n in 1..3) { $box.Text = ""; To-Writer; Click-Link $n; "  round $n`: in front: $(Front-Is); the keyboard is at: $([Eye]::Focus())"
  Press "{ESC}"; "    after Escape: pickers $([Eye]::Windows($app.Id).Count), in front: $(Front-Is)"; Press "x"; "    typed: '$($box.Text)'"
  if ([Eye]::Windows($app.Id).Count) { [Eye]::Front($app.Id); Turn 300; Press "{ESC}"; "    after another one: $([Eye]::Windows($app.Id).Count)" } }
"  a second question while the first one is behind the writer"
foreach ($n in 4..6) { $box.Text = ""; To-Writer; Click-Link "$n-first"; "  round $n`: in front: $(Front-Is)"; To-Writer; "    then: $(Front-Is), pickers $([Eye]::Windows($app.Id).Count)"
  Click-Link "$n-second"; "    second link: in front: $(Front-Is); the keyboard is at: $([Eye]::Focus())"
  for ($k = 1; $k -le 4 -and [Eye]::Windows($app.Id).Count; $k++) { Press "{ESC}"; "    Escape $k`: pickers $([Eye]::Windows($app.Id).Count), in front: $(Front-Is)" }
  Press "x"; "    typed: '$($box.Text)'" }
$form.Close()
Stop-Process -Id $app.Id -Force; Get-Content pics\said.txt
exit 0
