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
public static class Agent { public static void Main(string[] args) { Thread.Sleep(4000); Process.Start(new ProcessStartInfo(@"$out\tool.exe", args[0] + " 200") { UseShellExecute = false, CreateNoWindow = args[1] == "hidden" }).WaitForExit(); } }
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
foreach ($round in 1..1) {
  "== a hidden program opens a link while the user types, round $round"; Keys "{F8}" 300
  Start-Process "$out\child.exe" -ArgumentList "hidden$round", "1200"; Start-Sleep -Milliseconds 200; [void][Win]::SetForegroundWindow($window.MainWindowHandle); Start-Sleep -Milliseconds 200
  Type-Text; Start-Sleep 1; Typed; State "picker"; if ($round -eq 1) { Shoot "01-quiet" 0 0 1024 768 }; Close-Picker; "  in front: $(Front)"; [void][Win]::SetForegroundWindow($window.MainWindowHandle); Start-Sleep 1
}
"== a second link that somebody clicked"; Start-Process "$out\child.exe" -ArgumentList "first", "800"; Start-Sleep 3; State "quiet"; [void][Win]::SetForegroundWindow($window.MainWindowHandle); Start-Sleep 1; Keys "{F5}" 2500; State "after the click"; Shoot "03-both" 0 0 1024 768; Keys "{ESC}" 1200; Keys "{ESC}" 1200; State "after Escape twice"
Stop-Process -Id $window.Id -Force; Start-Sleep 1
function Console-Tour($name) {
  "== $name, in front: $(Front)"
  Keys "start typetrial:$name-start{ENTER}" 3500; State "start"; Keys "{ESC}" 1200; State "after Escape"
  Keys "$out\tool.exe $name-program 300{ENTER}" 3500; State "program"; Shoot "04-$name" 0 0 1024 768; Keys "{ESC}" 1200; State "after Escape"
  Keys "powershell -NoProfile -Command Start-Process typetrial:$name-powershell{ENTER}" 5000; State "a command of PowerShell"; Keys "{ESC}" 1200
  Keys "$out\agent.exe $name-same same{ENTER}" 1500; Type-Text; Start-Sleep 1; State "agent, same console"; if (Picker) { Close-Picker }; "  in front: $(Front)"; Keys "{ESC}" 300; Keys "{ENTER}" 500
  Keys "$out\agent.exe $name-hidden hidden{ENTER}" 1500; Type-Text; Start-Sleep 1; State "agent, hidden console"; Shoot "05-$name-agent" 0 0 1024 768; if (Picker) { Close-Picker }; Keys "{ESC}" 300; Keys "{ENTER}" 500
}
# What NVDA says about a window that has no keyboard.
Get-Process WindowsTerminal, conhost, cmd -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowTitle -match "cmd" } | ForEach-Object { "  left: $($_.ProcessName) $($_.MainWindowTitle)" }
winget install --id NVAccess.NVDA -e --silent --accept-package-agreements --accept-source-agreements --disable-interactivity 2>&1 | Select-Object -Last 1
$nvda = @("$env:ProgramFiles\NVDA\nvda.exe", "${env:ProgramFiles(x86)}\NVDA\nvda.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
Get-Process nvda* -ErrorAction SilentlyContinue | Stop-Process -Force; New-Item nv -ItemType Directory -Force | Out-Null
[IO.File]::WriteAllText("$PWD\nv\nvda.ini", "schemaVersion = 13`r`n[general]`r`n`tshowWelcomeDialogAtStartup = False`r`n[speech]`r`n`tsynth = silence`r`n[update]`r`n`tautoCheck = False`r`n`tstartupNotification = False`r`n`tallowUsageStats = False`r`n`taskedAllowUsageStats = True`r`n[braille]`r`n`tdisplay = noBraille`r`n", $utf8)
# A new account does not show messages at first.
Get-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings" -ErrorAction SilentlyContinue | Format-List | Out-String
Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; public static class Q { [DllImport("shell32.dll")] public static extern int SHQueryUserNotificationState(out int state); }'
$state = 0; [void][Q]::SHQueryUserNotificationState([ref]$state); "  the state for messages: $state"
# Turns "Do not disturb" off in the notification center, as a person does.
Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; public static class K { [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra); }'
function WinN { [K]::keybd_event(0x5B,0,0,[UIntPtr]::Zero); [K]::keybd_event(0x4E,0,0,[UIntPtr]::Zero); [K]::keybd_event(0x4E,0,2,[UIntPtr]::Zero); [K]::keybd_event(0x5B,0,2,[UIntPtr]::Zero); Start-Sleep 3 }
$tree = [System.Windows.Automation.TreeScope]; $any = [System.Windows.Automation.Condition]::TrueCondition
WinN; $f = $A::FocusedElement; "  the focus: '$($f.Current.Name)' $($f.Current.AutomationId)"
if ($f.Current.Name -match "disturb") { [K]::keybd_event(0x20,0,0,[UIntPtr]::Zero); [K]::keybd_event(0x20,0,2,[UIntPtr]::Zero); Start-Sleep 2 }
Shoot "04-center" 0 0 1024 768
Shoot "05-center" 0 0 1024 768; WinN
[void][Q]::SHQueryUserNotificationState([ref]$state); "  the state for messages now: $state"
$log = "$PWD\pics\nvda.log"; $window = Start-Process "$out\front.exe" -PassThru; Start-Sleep 3
Start-Process $nvda -ArgumentList "--minimal --config-path=`"$PWD\nv`" --log-file=`"$log`" --log-level=12"; Start-Sleep 12
function Said($what) { "-- $what"; $stream = [IO.File]::Open($log, 'Open', 'Read', 'ReadWrite'); $reader = New-Object IO.StreamReader $stream; $now = $reader.ReadToEnd() -split "`r?`n"; $reader.Close(); for ($i = $script:seen; $i -lt $now.Count; $i++) { if ($now[$i] -match '^Speaking (.*)$') { "    " + ($Matches[1] -replace "LangChangeCommand \([^)]*\),? ?|CancellableSpeech \([^)]*\),? ?|EndUtteranceCommand\(\),? ?", '') } }; $script:seen = $now.Count }
$script:seen = 0; [void][Win]::SetForegroundWindow($window.MainWindowHandle); Start-Sleep 2; Said "the window with the text"
function Click-At($x, $y) { [void][Win]::SetCursorPos($x, $y); Start-Sleep -Milliseconds 300; [W]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [W]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 1500 }
function Focus { $f = $A::FocusedElement; "  in front: $(Front), the focus: '$($f.Current.Name)' $($f.Current.ClassName) $($f.Current.AutomationId)" }
function Again { $w = $window; $w.Refresh(); [void][Win]::SetForegroundWindow($w.MainWindowHandle); Start-Sleep 1 }
Again; Start-Process "$out\child.exe" -ArgumentList "reader1", "800"; Start-Sleep 3; Said "link 1"; Shoot "05-link1" 0 0 1024 768; Focus
Click-At 780 636; Focus; Said "a click on the message"; Shoot "06-clicked" 0 0 1024 768; Keys "{ESC}" 1500; Said "Escape"; Focus
Again; Start-Process "$out\child.exe" -ArgumentList "reader2", "800"; Start-Sleep 3; Said "link 2"; Shoot "07-link2" 0 0 1024 768; Click-Picker; Start-Sleep 1; Focus; Said "a click beside the browsers"; Shoot "08-after" 0 0 1024 768; Keys "{ESC}" 1000
WinN; Shoot "09-center" 0 0 1024 768; WinN
Again; Start-Process "$out\child.exe" -ArgumentList "reader3", "800"; Start-Sleep 3; Said "link 3"; [K]::keybd_event(0x5B,0,0,[UIntPtr]::Zero); [K]::keybd_event(0x10,0,0,[UIntPtr]::Zero); [K]::keybd_event(0x56,0,0,[UIntPtr]::Zero); [K]::keybd_event(0x56,0,2,[UIntPtr]::Zero); [K]::keybd_event(0x10,0,2,[UIntPtr]::Zero); [K]::keybd_event(0x5B,0,2,[UIntPtr]::Zero); Start-Sleep 2; Said "Windows+Shift+V"; Focus; Shoot "10-keys" 0 0 1024 768; Keys "{ENTER}" 1500; Said "Return"; Focus; Shoot "11-return" 0 0 1024 768; Keys "{ESC}" 500
Get-Process nvda* | Stop-Process -Force; Stop-Process -Id $window.Id -Force -ErrorAction SilentlyContinue
"-- standard error"; Get-Content pics\said.txt
Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue; exit 0
