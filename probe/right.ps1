# Which program may come to the front, seen from the one that a link starts.
$ErrorActionPreference = "Continue"
New-Item pics, right -ItemType Directory -Force | Out-Null
$out = "$PWD\right"; $log = "$out\log.txt"
$common = @"
using System; using System.Diagnostics; using System.IO; using System.Runtime.InteropServices; using System.Text; using System.Threading;
public static class Sys {
  [DllImport("user32.dll", SetLastError = true)] public static extern bool AllowSetForegroundWindow(int id);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern int GetWindowThreadProcessId(IntPtr window, out int id);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr window, StringBuilder text, int size);
  [StructLayout(LayoutKind.Sequential)] public struct Last { public int Size; public uint Time; }
  [DllImport("user32.dll")] public static extern bool GetLastInputInfo(ref Last last);
}
"@
Add-Type -TypeDefinition ($common + @"
public static class Handler { public static void Main(string[] args) {
  int self = Process.GetCurrentProcess().Id; bool may = Sys.AllowSetForegroundWindow(self);
  int front; Sys.GetWindowThreadProcessId(Sys.GetForegroundWindow(), out front); string name = "?"; try { name = Process.GetProcessById(front).ProcessName; } catch {}
  var kind = new StringBuilder(200); Sys.GetClassName(Sys.GetForegroundWindow(), kind, 200);
  var last = new Sys.Last(); last.Size = 8; Sys.GetLastInputInfo(ref last);
  File.AppendAllText(@"$log", string.Join(" ", args) + "  may=" + may + "  front=" + name + " (" + kind + ")  input " + (Environment.TickCount - (int)last.Time) + " ms ago\r\n");
} }
"@) -OutputAssembly "$out\handler.exe" -OutputType WindowsApplication
# A window with a text field and a button. The button opens a link itself, or lets a child do it.
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition ($common + @"
public static class Front { [STAThread] public static void Main(string[] args) {
  var form = new System.Windows.Forms.Form(); form.Text = "Front"; form.Width = 700; form.Height = 400;
  var box = new System.Windows.Forms.TextBox(); box.Multiline = true; box.Dock = System.Windows.Forms.DockStyle.Fill; form.Controls.Add(box);
  box.KeyDown += (s, e) => {
    if (e.KeyCode == System.Windows.Forms.Keys.F5) Process.Start(new ProcessStartInfo("rightprobe:own-window") { UseShellExecute = true });
    if (e.KeyCode == System.Windows.Forms.Keys.F6) Process.Start(new ProcessStartInfo(@"$out\child.exe", "helper-of-the-window 0") { UseShellExecute = false });
    if (e.KeyCode == System.Windows.Forms.Keys.F7) Process.Start(new ProcessStartInfo(@"$out\child.exe", "helper-after-3s 3000") { UseShellExecute = false });
  };
  box.TextChanged += (s, e) => File.WriteAllText(@"$out\typed.txt", box.Text);
  form.Shown += (s, e) => { form.Activate(); box.Focus(); }; System.Windows.Forms.Application.Run(form);
} }
"@) -OutputAssembly "$out\front.exe" -OutputType WindowsApplication
$child = $common + @"
public static class Child { public static void Main(string[] args) { Thread.Sleep(int.Parse(args[1])); Process.Start(new ProcessStartInfo("rightprobe:" + args[0]) { UseShellExecute = true }); Thread.Sleep(500); } }
"@
Add-Type -TypeDefinition $child -OutputAssembly "$out\child.exe" -OutputType WindowsApplication
Add-Type -TypeDefinition $child -OutputAssembly "$out\tool.exe" -OutputType ConsoleApplication
# An agent: a console program that starts another one without a window.
Add-Type -TypeDefinition ($common + @"
public static class Agent { public static void Main(string[] args) { Thread.Sleep(3000); Process.Start(new ProcessStartInfo(@"$out\tool.exe", args[0] + " 200") { UseShellExecute = false, CreateNoWindow = args[1] == "hidden" }).WaitForExit(); } }
"@) -OutputAssembly "$out\agent.exe" -OutputType ConsoleApplication
$key = "HKCU:\Software\Classes\rightprobe"; New-Item "$key\shell\open\command" -Force | Out-Null
Set-ItemProperty $key "URL Protocol" ""; Set-ItemProperty "$key\shell\open\command" "(default)" "`"$out\handler.exe`" `"%1`""
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
function Keys($keys, $wait = 1500) { [System.Windows.Forms.SendKeys]::SendWait($keys); Start-Sleep -Milliseconds $wait }
function Type-For($seconds) { $until = (Get-Date).AddSeconds($seconds); while ((Get-Date) -lt $until) { [System.Windows.Forms.SendKeys]::SendWait("a"); Start-Sleep -Milliseconds 150 } }
function Front { $id = 0; [void][W]::GetWindowThreadProcessId([W]::GetForegroundWindow(), [ref]$id); (Get-Process -Id $id).ProcessName }
Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; public static class W { [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow(); [DllImport("user32.dll")] public static extern int GetWindowThreadProcessId(IntPtr w, out int id); [DllImport("user32.dll")] public static extern bool SystemParametersInfo(int a, int b, ref int c, int d); }'
function Shoot($name) { $b = New-Object System.Drawing.Bitmap 1024, 768; $g = [System.Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("$PWD\pics\$name.png") }
$lock = 0; [void][W]::SystemParametersInfo(0x2000, 0, [ref]$lock, 0); "the lock for the front holds $lock ms"
$app = Start-Process "$out\front.exe" -PassThru; Start-Sleep 3; "in front: $(Front)"; Shoot "front"
Keys "hello"; Keys "{F5}" 2500; Keys "{F6}" 2500; Keys "{F7}" 100; Type-For 5
# Programs that nobody sees open links while the user types.
Start-Process "$out\child.exe" -ArgumentList "hidden-gui", "2500"; Start-Sleep -Milliseconds 300; "in front: $(Front)"; Type-For 4
Start-Process "$out\tool.exe" -ArgumentList "hidden-console", "2500" -WindowStyle Hidden; Type-For 4
$action = New-ScheduledTaskAction -Execute "$out\child.exe" -Argument "scheduled 2000"; Register-ScheduledTask -TaskName "rightprobe" -Action $action -Force | Out-Null
Start-ScheduledTask "rightprobe"; Type-For 5; Unregister-ScheduledTask "rightprobe" -Confirm:$false
"in front: $(Front), typed: $((Get-Content "$out\typed.txt" -Raw).Length) letters"
Stop-Process -Id $app.Id -Force; Start-Sleep 1
function Console-Tour($name) {
  "$name, in front: $(Front)"; Keys "start rightprobe:$name-start{ENTER}" 3000; Keys "$out\tool.exe $name-program 300{ENTER}" 3000
  Keys "$out\agent.exe $name-agent-same same{ENTER}" 100; Type-For 5; Keys "{ENTER}" 500; Keys "$out\agent.exe $name-agent-hidden hidden{ENTER}" 100; Type-For 5; Keys "{ENTER}" 500; Shoot $name
}
Start-Process conhost.exe -ArgumentList "cmd.exe /k cd /d $out"; Start-Sleep 3; Console-Tour "conhost"; Keys "{ENTER}exit{ENTER}"
$wt = Get-Command wt.exe -ErrorAction SilentlyContinue; "terminal: $($wt.Source)"
if ($wt) { Start-Process wt.exe -ArgumentList "cmd.exe", "/k", "cd /d $out"; Start-Sleep 8; Console-Tour "terminal" }
"-- what the started program saw"; Get-Content $log
Copy-Item $log pics\log.txt; exit 0
