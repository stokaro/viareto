# Which app a link came from: the parents of the started program and the window in front, for links from real apps.
$ErrorActionPreference = "Continue"
$all = Get-Content probe\pictures.ps1 -Raw
Invoke-Expression $all.Substring(0, $all.IndexOf("cargo build -q"))
"== rights"
$source = @'
using System; using System.Collections.Generic; using System.Diagnostics; using System.IO; using System.Runtime.InteropServices; using System.Text;
static class Recorder {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct Entry { public uint size, usage, id; public IntPtr heap; public uint module, threads, parent; public int priority; public uint flags; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 260)] public string file; }
  [DllImport("kernel32.dll", SetLastError = true)] static extern IntPtr CreateToolhelp32Snapshot(uint flags, uint id);
  [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern bool Process32FirstW(IntPtr snapshot, ref Entry entry);
  [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern bool Process32NextW(IntPtr snapshot, ref Entry entry);
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint id);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr window, StringBuilder text, int most);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr window, StringBuilder text, int most);
  [DllImport("user32.dll")] static extern short GetAsyncKeyState(int key);
  [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint access, bool inherit, uint id);
  [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern int GetPackageFamilyName(IntPtr process, ref uint length, StringBuilder name);
  [DllImport("kernel32.dll")] static extern bool GetProcessTimes(IntPtr process, out long created, out long ended, out long kernel, out long user);
  [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
  static string Package(uint id) { IntPtr p = OpenProcess(0x1000, false, id); if (p == IntPtr.Zero) return " (no access)"; uint n = 300; var t = new StringBuilder(300); int r = GetPackageFamilyName(p, ref n, t); CloseHandle(p); return r == 0 ? " [" + t + "]" : ""; }
  static long Born(uint id) { IntPtr p = OpenProcess(0x1000, false, id); if (p == IntPtr.Zero) return 0; long a, b, c, d; GetProcessTimes(p, out a, out b, out c, out d); CloseHandle(p); return a; }
  static void Main(string[] all) {
    IntPtr front = GetForegroundWindow(); uint owner; GetWindowThreadProcessId(front, out owner);
    var held = new List<string>(); foreach (var k in new[] { Tuple.Create(16, "shift"), Tuple.Create(17, "control"), Tuple.Create(18, "alt"), Tuple.Create(91, "win") }) if (GetAsyncKeyState(k.Item1) < 0) held.Add(k.Item2);
    var parents = new Dictionary<uint, Entry>(); IntPtr s = CreateToolhelp32Snapshot(2, 0); var e = new Entry(); e.size = (uint)Marshal.SizeOf(typeof(Entry));
    if (Process32FirstW(s, ref e)) do { parents[e.id] = e; } while (Process32NextW(s, ref e));
    var chain = new List<string>(); uint at = (uint)Process.GetCurrentProcess().Id;
    for (int i = 0; i < 7; i++) { Entry own; if (!parents.TryGetValue(at, out own)) break; uint up = own.parent; Entry parent; if (up == 0 || !parents.TryGetValue(up, out parent)) { chain.Add("gone"); break; } if (Born(up) > Born(at)) { chain.Add("another program with this number"); break; } chain.Add(parent.file + Package(up)); at = up; }
    var title = new StringBuilder(200); GetWindowTextW(front, title, 200); var kind = new StringBuilder(200); GetClassNameW(front, kind, 200);
    string name = parents.ContainsKey(owner) ? parents[owner].file + Package(owner) : "none";
    File.AppendAllText(Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "got.txt"), "    link: " + string.Join(" ", all) + "\n      parents: " + string.Join(" < ", chain) + "\n      in front: " + name + " '" + title + "' " + kind + "\n      keys: " + (held.Count == 0 ? "none" : string.Join(",", held)) + "\n");
  }
}
'@
New-Item t -ItemType Directory -Force | Out-Null
$utf8 = New-Object System.Text.UTF8Encoding $false
[IO.File]::WriteAllText("$PWD\t\recorder.cs", $source, $utf8)
$csc = Get-ChildItem C:\Windows\Microsoft.NET\Framework*\v4.0.30319\csc.exe | Select-Object -Last 1
& $csc.FullName /nologo /target:winexe /out:t\recorder.exe t\recorder.cs 2>&1 | ForEach-Object { "$_" }
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class Mouse { [DllImport("user32.dll")] public static extern void mouse_event(uint flags, int x, int y, uint data, UIntPtr extra);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr window, int how); [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow(); }
"@
$got = "$PWD\t\got.txt"; $script:seen = 0
function New-Links($wait = 4) { Start-Sleep $wait; $lines = @(); if (Test-Path $got) { $lines = @(Get-Content $got) }; if ($lines.Count -eq $script:seen) { "    got nothing" } else { $lines[$script:seen..($lines.Count - 1)] }; $script:seen = $lines.Count }
(New-Object -ComObject Shell.Application).MinimizeAll()
cargo build -q -p viareto -p viareto-cli 2>&1 | ForEach-Object { "$_" }
$program = (Resolve-Path target\debug\viareto.exe).Path; $cli = (Resolve-Path target\debug\viareto-cli.exe).Path
$env:VIARETO_DATA_DIR = "$PWD\demo"; New-Item demo -ItemType Directory -Force | Out-Null
[IO.File]::WriteAllText("$PWD\demo\memory.json", '{"welcomed":true}', $utf8); [IO.File]::WriteAllText("$PWD\demo\settings.json", '{"schema_version":1,"links":{"expand":false}}', $utf8)
& $cli default-browser set 2>&1 | ForEach-Object { "  $_" }; Start-Sleep 8
$is = New-Object System.Windows.Automation.PropertyCondition $A::NameProperty, "Settings"
$page = $A::RootElement.FindFirst($Scope::Children, $is)
if ($page) { $buttons = New-Object System.Windows.Automation.PropertyCondition $A::ControlTypeProperty, ([System.Windows.Automation.ControlType]::Button)
  $button = $page.FindAll($Scope::Descendants, $buttons) | Where-Object { $_.Current.AutomationId -like "*DefaultBrowser*_Button" } | Select-Object -First 1
  if ($button) { Use $button } else { "  no button" }; Start-Sleep 4 }
& $cli default-browser 2>&1 | ForEach-Object { "  $_" }
Get-Process SystemSettings -ErrorAction SilentlyContinue | Stop-Process -Force
Get-ChildItem HKCU:\Software\Classes | Where-Object { $_.PSChildName -like "*iareto*" } | ForEach-Object { $key = "$($_.PSPath)\shell\open\command"; if (Test-Path $key) { $old = (Get-ItemProperty $key).'(default)'; "  $($_.PSChildName): $old"; if ($true) { Set-ItemProperty $key '(default)' "`"$PWD\t\recorder.exe`" `"%1`"" } } }

New-Item t\files -ItemType Directory -Force | Out-Null; $files = "$PWD\t\files"
$codes = @{ shift = 16; control = 17; alt = 18; win = 91 }
function Try-Click($process, $title, $fx, $fy, $keys = @(), $count = 1, $button = "left") {
  $p = Get-Process $process -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 -and $_.MainWindowTitle -like $title } | Select-Object -First 1
  if (-not $p) { "    $process has no window '$title'; there are: $((Get-Process | Where-Object MainWindowTitle | ForEach-Object { "$($_.ProcessName) '$($_.MainWindowTitle)'" }) -join ', ')"; return }
  $h = $p.MainWindowHandle; [void][Mouse]::ShowWindow($h, 9); [void][Win]::SetForegroundWindow($h); Start-Sleep -Milliseconds 700
  if ([Mouse]::GetForegroundWindow() -ne $h) { [Win]::keybd_event(18, 0, 0, [UIntPtr]::Zero); [Win]::keybd_event(18, 0, 2, [UIntPtr]::Zero); [void][Win]::SetForegroundWindow($h); Start-Sleep -Milliseconds 500 }
  $r = New-Object Win+Rect; [void][Win]::DwmGetWindowAttribute($h, 9, [ref]$r, 16)
  $x = [int]($r.Left + ($r.Right - $r.Left) * $fx); $y = [int]($r.Top + ($r.Bottom - $r.Top) * $fy)
  "    $($p.ProcessName) '$($p.MainWindowTitle)', keys $($keys -join '+')"
  [void][Win]::SetCursorPos($x, $y); Start-Sleep -Milliseconds 500
  foreach ($k in $keys) { [Win]::keybd_event($codes[$k], 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 120 }
  [void][Win]::SetCursorPos($x + 2, $y); Start-Sleep -Milliseconds 400
  for ($i = 0; $i -lt $count; $i++) { [Mouse]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 50; [Mouse]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60 }
  Start-Sleep -Milliseconds 900
  foreach ($k in $keys) { [Win]::keybd_event($codes[$k], 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60 }
  New-Links }
function Program($name) { Get-ChildItem "$env:ProgramFiles", "${env:ProgramFiles(x86)}", "$env:LOCALAPPDATA" -Recurse -Filter $name -ErrorAction SilentlyContinue -Depth 5 | Select-Object -First 1 }
function Look($name) { Shoot $name 0 0 $screen.Width $screen.Height }

# Uses the links of a window one after the other until one opens.
function Links-Of($title, $wanted, $most = 4) {
  $window = $A::RootElement.FindAll($Scope::Children, [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -like $title } | Select-Object -First 1
  if (-not $window) { "    no window '$title'; there are: $(($A::RootElement.FindAll($Scope::Children, [System.Windows.Automation.Condition]::TrueCondition) | ForEach-Object { "'$($_.Current.Name)'" }) -join ', ')"; return }
  $all = @($window.FindAll($Scope::Descendants, [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.ControlType.ProgrammaticName -match 'Hyperlink|Button' })
  "    controls: $(($all | ForEach-Object { "$($_.Current.Name) ($($_.Current.ControlType.ProgrammaticName -replace 'ControlType.', ''))" } | Select-Object -First 40) -join '; ')"
  foreach ($one in ($all | Where-Object { $_.Current.Name -match $wanted } | Select-Object -First $most)) { "    uses '$($one.Current.Name)'"; try { Use $one } catch { "    $($_.Exception.Message)" }; New-Links 5 }
}
"== the browsers"
foreach ($b in "Google\Chrome", "Microsoft\Edge") { $k = "HKLM:\Software\Policies\$b"; New-Item $k -Force | Out-Null; Set-ItemProperty $k AutoLaunchProtocolsFromOrigins '[{"protocol":"viareto","allowed_origins":["*"]}]'; Set-ItemProperty $k HideFirstRunExperience 1 -Type DWord }
[IO.File]::WriteAllText("$files\ask.html", '<html><body><script>setTimeout(() => location.href = "viareto:open?url=https://a.example/from-a-page", 1500)</script>A page</body></html>', $utf8)
$server = Start-Process python -ArgumentList "-m http.server 8123 -d `"$files`"" -PassThru -WindowStyle Hidden; Start-Sleep 2
foreach ($b in "chrome", "msedge") { "  $b"; Start-Process $b "--no-first-run --user-data-dir=`"$PWD\t\$b`" http://localhost:8123/ask.html"; Start-Sleep 9; Look "browser-$b"; New-Links; Get-Process $b -ErrorAction SilentlyContinue | Stop-Process -Force }
"== apps"
foreach ($id in "SlackTechnologies.Slack", "Element.Element", "Microsoft.Teams", "Telegram.TelegramDesktop") {
  $job = Start-Job { param($id) winget install --id $id -e --silent --accept-package-agreements --accept-source-agreements --disable-interactivity 2>&1 | Select-Object -Last 1 } -ArgumentList $id
  if (Wait-Job $job -Timeout 400) { "  $id`: $((Receive-Job $job) -join ' ')" } else { "  $id`: too slow"; Stop-Job $job } }
"  packages: $((Get-AppxPackage | Where-Object { -not $_.IsFramework } | ForEach-Object Name) -join ', ')"
(New-Object -ComObject Shell.Application).MinimizeAll()
"== Slack"; $slack = Program "slack.exe"; "  $($slack.FullName)"; Start-Process $slack.FullName; Start-Sleep 25; Look "slack"; Try-Click slack "*" 0.244 0.62
"== Calculator"; Start-Process "calculator:"; Start-Sleep 8; Look "calculator-1"; Links-Of "Calculator" "Open Navigation|Settings" 1; Links-Of "Calculator" "^Settings" 1; Start-Sleep 2; Look "calculator-2"; Links-Of "Calculator" "About" 1; Links-Of "Calculator" "GitHub|Services|Privacy|contribute|Send feedback|License" 3
"== Settings"; Start-Process "ms-settings:about"; Start-Sleep 8; Look "settings"; Links-Of "Settings" "Get help|Services Agreement|Privacy|Give feedback|license terms" 4
"== Store"; Start-Process "ms-windows-store://home"; Start-Sleep 12; Look "store"
"== Notepad"; [IO.File]::WriteAllText("$files\note.md", ("[A long line of text that is one link](https://a.example/notepad) " * 30), $utf8); Start-Process notepad "`"$files\note.md`""; Start-Sleep 8; Look "notepad"; Try-Click notepad* "*" 0.4 0.4 @("control")
"== Teams"; Start-Process "ms-teams:"; Start-Sleep 35; Look "teams"; Links-Of "*Teams*" "Sign up|Create|Learn|Privacy|Terms|Get help|license" 3
"== Telegram"; $telegram = Program "Telegram.exe"; if ($telegram) { Start-Process $telegram.FullName; Start-Sleep 10; Look "telegram" }
"== Element"; $element = Program "Element.exe"; if ($element) { Start-Process $element.FullName; Start-Sleep 25; Look "element"; Try-Click Element "*" 0.36 0.875; Try-Click Element "*" 0.46 0.875 }
"== Discord and Office are in the first trial"
Look "end"; Stop-Process $server.Id
exit 0
