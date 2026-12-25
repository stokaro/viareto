# A user types in another window while links open by themselves.
$ErrorActionPreference = "Continue"
$all = Get-Content probe\pictures.ps1 -Raw
Invoke-Expression $all.Substring(0, $all.IndexOf("cargo build -q"))
cargo build -q -p viareto -p viareto-cli 2>&1 | ForEach-Object { "$_" }
$program = (Resolve-Path target\debug\viareto.exe).Path
$utf8 = New-Object System.Text.UTF8Encoding $false
New-Item demo, tools -ItemType Directory -Force | Out-Null
$out = "$PWD\tools"
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @"
using System; using System.Diagnostics; using System.IO; using System.Windows.Forms;
public static class Front { [STAThread] public static void Main(string[] args) {
  var form = new Form(); form.Text = "Front"; form.StartPosition = FormStartPosition.Manual; form.Left = 10; form.Top = 10; form.Width = 700; form.Height = 400;
  var box = new TextBox(); box.Multiline = true; box.Dock = DockStyle.Fill; form.Controls.Add(box);
  box.KeyDown += (s, e) => {
    if (e.KeyCode == Keys.F5) Process.Start(new ProcessStartInfo("typetrial:own-window") { UseShellExecute = true });
    if (e.KeyCode == Keys.F6) Process.Start(new ProcessStartInfo(@"$out\child.exe", "helper 0") { UseShellExecute = false });
    if (e.KeyCode == Keys.F8) box.Clear();
  };
  box.TextChanged += (s, e) => File.WriteAllText(@"$out\typed.txt", box.Text);
  form.Shown += (s, e) => { form.Activate(); box.Focus(); }; Application.Run(form);
} }
"@ -OutputAssembly "$out\front.exe" -OutputType WindowsApplication
$child = @"
using System; using System.Diagnostics; using System.Threading;
public static class Child { public static void Main(string[] args) { Thread.Sleep(int.Parse(args[1])); Process.Start(new ProcessStartInfo("typetrial:" + args[0]) { UseShellExecute = true }); Thread.Sleep(500); } }
"@
Add-Type -TypeDefinition $child -OutputAssembly "$out\child.exe" -OutputType WindowsApplication
Add-Type -TypeDefinition $child -OutputAssembly "$out\tool.exe" -OutputType ConsoleApplication
Add-Type -TypeDefinition @"
using System; using System.Diagnostics; using System.Threading;
public static class Agent { public static void Main(string[] args) { Thread.Sleep(3000); Process.Start(new ProcessStartInfo(@"$out\tool.exe", args[0] + " 200") { UseShellExecute = false, CreateNoWindow = args[1] == "hidden" }).WaitForExit(); } }
"@ -OutputAssembly "$out\agent.exe" -OutputType ConsoleApplication
Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; public static class W { [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow(); [DllImport("user32.dll")] public static extern int GetWindowThreadProcessId(IntPtr w, out int id); [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e); }'
$key = "HKCU:\Software\Classes\typetrial"; New-Item "$key\shell\open\command" -Force | Out-Null
Set-ItemProperty $key "URL Protocol" ""; Set-ItemProperty "$key\shell\open\command" "(default)" "`"$program`" --open-link `"https://ask.example/%1`""
$env:VIARETO_DATA_DIR = "$PWD\demo"; [Environment]::SetEnvironmentVariable("VIARETO_DATA_DIR", "$PWD\demo", "User")
[IO.File]::WriteAllText("$PWD\demo\memory.json", '{"welcomed":true}', $utf8)
[IO.File]::WriteAllText("$PWD\demo\settings.json", (@{ schema_version = 1; primary = @{ type = "prompt" }; links = @{ expand = $false }; history = @{ keep = $true } } | ConvertTo-Json -Depth 9), $utf8)
function Front { $id = 0; [void][W]::GetWindowThreadProcessId([W]::GetForegroundWindow(), [ref]$id); (Get-Process -Id $id -ErrorAction SilentlyContinue).ProcessName }
function Keys($keys, $wait = 1500) { [System.Windows.Forms.SendKeys]::SendWait($keys); Start-Sleep -Milliseconds $wait }
$text = "abcdefghijklmnopqrstuvwxyz1234567890"
function Type-Text { foreach ($letter in $text.ToCharArray()) { [System.Windows.Forms.SendKeys]::SendWait("$letter"); Start-Sleep -Milliseconds 90 } }
function Picker { Windows-Of $app.Id | Where-Object { $_.Current.Name -and -not $_.Current.IsOffscreen } | Select-Object -First 1 }
function Lines { $p = Picker; if (-not $p) { return "NO WINDOW" }; $is = New-Object System.Windows.Automation.PropertyCondition $A::ControlTypeProperty, ([System.Windows.Automation.ControlType]::Text); (($p.FindAll($Scope::Descendants, $is) | ForEach-Object { $_.Current.Name }) -join " | ") }
function Opened { if (Test-Path demo\history.json) { ((Get-Content demo\history.json -Raw | ConvertFrom-Json).links | ForEach-Object { $_.link }) -join ", " } else { "nothing" } }
function State($what) { "  ${what}: front=$(Front)  opened=$(Opened)  picker=[$(Lines)]" }
function Click-Picker { $r = (Picker).Current.BoundingRectangle; [void][Win]::SetCursorPos([int]$r.Left + 16, [int]$r.Top + 10); Start-Sleep -Milliseconds 200; [W]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [W]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 900 }
function Close-Picker { Click-Picker; State "after a click beside the browsers"; Keys "{ESC}" 1200; State "after Escape" }
$app = Start-Process $program -ArgumentList "--resident" -PassThru -RedirectStandardError "$PWD\pics\said.txt"; Start-Sleep 6
$window = Start-Process "$out\front.exe" -PassThru; Start-Sleep 3; "in front: $(Front)"
function Typed { $now = (Get-Content "$out\typed.txt" -Raw); "  typed $($text.Length), arrived $("$now".Length): $now" }
foreach ($round in 1..3) {
  "== a hidden program opens a link while the user types, round $round"; Keys "{F8}" 300
  Start-Process "$out\child.exe" -ArgumentList "hidden$round", "1200"; Start-Sleep -Milliseconds 200; [void][Win]::SetForegroundWindow($window.MainWindowHandle); Start-Sleep -Milliseconds 200
  Type-Text; Start-Sleep 1; Typed; State "picker"; if ($round -eq 1) { Shoot "01-quiet" 0 0 1024 768 }; Close-Picker; "  in front: $(Front)"; [void][Win]::SetForegroundWindow($window.MainWindowHandle); Start-Sleep 1
}
"== a hidden console program"; Keys "{F8}" 300; Start-Process "$out\tool.exe" -ArgumentList "console", "1200" -WindowStyle Hidden; Start-Sleep -Milliseconds 200; Type-Text; Start-Sleep 1; Typed; State "picker"; Close-Picker; [void][Win]::SetForegroundWindow($window.MainWindowHandle); Start-Sleep 1
"== the app in front opens a link itself"; Keys "{F5}" 2500; State "picker"; Shoot "02-own" 0 0 1024 768; Keys "{ESC}" 1200; State "after Escape"; [void][Win]::SetForegroundWindow($window.MainWindowHandle); Start-Sleep 1
"== a helper of the app in front"; Keys "{F6}" 2500; State "picker"; Keys "{ESC}" 1200; State "after Escape"; [void][Win]::SetForegroundWindow($window.MainWindowHandle); Start-Sleep 1
"== a second link that somebody clicked"; Start-Process "$out\child.exe" -ArgumentList "first", "800"; Start-Sleep 3; State "quiet"; [void][Win]::SetForegroundWindow($window.MainWindowHandle); Start-Sleep 1; Keys "{F5}" 2500; State "after the click"; Shoot "03-both" 0 0 1024 768; Keys "{ESC}" 1200; Keys "{ESC}" 1200; State "after Escape twice"
Stop-Process -Id $window.Id -Force; Start-Sleep 1
function Console-Tour($name) {
  "== $name, in front: $(Front)"
  Keys "start typetrial:$name-start{ENTER}" 3500; State "start"; Keys "{ESC}" 1200; State "after Escape"
  Keys "$out\tool.exe $name-program 300{ENTER}" 3500; State "program"; Shoot "04-$name" 0 0 1024 768; Keys "{ESC}" 1200; State "after Escape"
  Keys "$out\agent.exe $name-same same{ENTER}" 100; Type-Text; Start-Sleep 1; State "agent, same console"; if (Picker) { Close-Picker }; "  in front: $(Front)"; Keys "{ESC}" 300; Keys "{ENTER}" 500
  Keys "$out\agent.exe $name-hidden hidden{ENTER}" 100; Type-Text; Start-Sleep 1; State "agent, hidden console"; Shoot "05-$name-agent" 0 0 1024 768; if (Picker) { Close-Picker }; Keys "{ESC}" 300; Keys "{ENTER}" 500
}
Start-Process conhost.exe -ArgumentList "cmd.exe /k cd /d $out"; Start-Sleep 3; Console-Tour "conhost"; Keys "exit{ENTER}"
$wt = Get-Command wt.exe -ErrorAction SilentlyContinue; "terminal: $($wt.Source)"
if ($wt) { Start-Process wt.exe -ArgumentList "cmd.exe", "/k", "cd /d $out"; Start-Sleep 8; Console-Tour "terminal" }
"-- standard error"; Get-Content pics\said.txt
Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue; exit 0
