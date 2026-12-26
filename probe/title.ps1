# The self-check on a disposable Windows, with a broken setup.
$ErrorActionPreference = "Continue"
$all = Get-Content probe\pictures.ps1 -Raw
Invoke-Expression $all.Substring(0, $all.IndexOf("cargo build -q"))
(New-Object -ComObject Shell.Application).MinimizeAll()
$msi = (Get-ChildItem target\package\*\*.msi).FullName; $folder = "$env:LOCALAPPDATA\Programs\Viareto"
function Screen($name) { Shoot $name 0 0 $screen.Width $screen.Height }
function Tops { Get-Process | Where-Object MainWindowTitle | ForEach-Object { "    $($_.ProcessName) $($_.Id) '$($_.MainWindowTitle)'" } }

Add-Type -Namespace Trial -Name Mouse -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y); [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, IntPtr e);'
function Click-On($name) { $is = New-Object System.Windows.Automation.PropertyCondition $A::NameProperty, $name; foreach ($w in $A::RootElement.FindAll($Scope::Children, [System.Windows.Automation.Condition]::TrueCondition)) { $b = $w.FindFirst($Scope::Descendants, $is); if ($b) { $r = $b.Current.BoundingRectangle; "  clicking $name in '$($w.Current.Name)' of $((Get-Process -Id $w.Current.ProcessId).ProcessName) at $r"; [void][Trial.Mouse]::SetCursorPos([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2)); Start-Sleep -Milliseconds 300; [Trial.Mouse]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); [Trial.Mouse]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); return } }; "  no $name" }
function Default { $page = $A::RootElement.FindFirst($Scope::Children, (New-Object System.Windows.Automation.PropertyCondition $A::NameProperty, "Settings")); if (-not $page) { "  no Settings"; return }; $button = $page.FindAll($Scope::Descendants, (New-Object System.Windows.Automation.PropertyCondition $A::ControlTypeProperty, ([System.Windows.Automation.ControlType]::Button))) | Where-Object { $_.Current.AutomationId -like "*DefaultBrowser*_Button" } | Select-Object -First 1; if ($button) { Use $button } else { "  no button" } }
function Search($text) { $page = $A::RootElement.FindFirst($Scope::Children, (New-Object System.Windows.Automation.PropertyCondition $A::NameProperty, "Settings")); $edits = $page.FindAll($Scope::Descendants, (New-Object System.Windows.Automation.PropertyCondition $A::ControlTypeProperty, ([System.Windows.Automation.ControlType]::Edit))); foreach ($e in $edits) { "  edit '$($e.Current.Name)' '$($e.Current.AutomationId)' $($e.Current.BoundingRectangle)" }; $e = $edits | Where-Object { $_.Current.BoundingRectangle.Y -gt $page.Current.BoundingRectangle.Y + 60 } | Select-Object -First 1; if ($e) { $r = $e.Current.BoundingRectangle; [void][Trial.Mouse]::SetCursorPos([int]($r.X + 40), [int]($r.Y + 10)); Start-Sleep 1; [Trial.Mouse]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); [Trial.Mouse]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep 1; Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.SendKeys]::SendWait($text) } }
function Wait-End($p, $what) { [void]$p.Handle; if (-not $p.WaitForExit(60000)) { Screen "$what-stuck"; "  stuck"; Tops; Stop-Process $p -Force }; "  ended $($p.ExitCode)" }
Get-Process SystemPropertiesPerformance, SystemPropertiesAdvanced -ErrorAction SilentlyContinue | Stop-Process -Force

$data = "$env:APPDATA\Viareto"; $utf8 = New-Object System.Text.UTF8Encoding $false
function Settings($text) { New-Item -ItemType Directory -Force $data | Out-Null; [IO.File]::WriteAllText("$data\settings.json", $text, $utf8) }
$good = '{"schema_version":1,"primary":{"type":"browser","browser":"Microsoft Edge"},"links":{"expand":false},"history":{"keep":true}}'
function Doctor($program, $more, $all) {
  $watch = [Diagnostics.Stopwatch]::StartNew(); $out = & $program doctor @more 2>&1 | ForEach-Object { "$_" }; $code = $LASTEXITCODE; $watch.Stop()
  "  exit $code after $([Math]::Round($watch.Elapsed.TotalSeconds, 2)) s"; $show = $false
  foreach ($line in ($out -join "`n") -split "`n") { if ($line -match '^\S') { $show = $all -or $line -match 'FAILED|unknown|failed' }; if ($show) { "    $line" } }
}
function Quit { Get-Process viareto -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2 }
function Choice { "  http goes to $((Get-ItemProperty HKCU:\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\http\UserChoice -ErrorAction SilentlyContinue).ProgId)" }

function Role { $s = "HKCU:\Software\Microsoft\Windows\Shell\Associations\UrlAssociations"; foreach ($k in "http", "https") { "  $k goes to $((Get-ItemProperty "$s\$k\UserChoice" -ErrorAction SilentlyContinue).ProgId), latest: $((Get-ItemProperty "$s\$k\UserChoiceLatest\ProgId" -ErrorAction SilentlyContinue).ProgId)" } }
function Choose($query, $picture) { Start-Process "ms-settings:defaultapps?$query"; Start-Sleep 8; Default; Start-Sleep 1; if ($picture) { Screen $picture } }
function Close-Settings { Get-Process SystemSettings -ErrorAction SilentlyContinue | Stop-Process -Force }
function All-Of($w, $deep) { $c = $w.Current; "$deep$($c.ControlType.ProgrammaticName -replace 'ControlType.','') '$($c.Name)' '$($c.AutomationId)' '$($c.ClassName)' $($c.BoundingRectangle)"; foreach ($e in $w.FindAll($Scope::Children, [System.Windows.Automation.Condition]::TrueCondition)) { All-Of $e "$deep  " } }
function Toast { foreach ($w in $A::RootElement.FindAll($Scope::Children, [System.Windows.Automation.Condition]::TrueCondition)) { $n = ""; try { $n = (Get-Process -Id $w.Current.ProcessId).ProcessName } catch {}; if ($n -eq "ShellExperienceHost" -or $w.Current.Name -like "*otification*") { $w } } }
function Wait-Toast($s) { $watch = [Diagnostics.Stopwatch]::StartNew(); while ($watch.Elapsed.TotalSeconds -lt $s) { foreach ($t in @(Toast)) { $b = $t.FindFirst($Scope::Descendants, (New-Object System.Windows.Automation.PropertyCondition $A::NameProperty, "Viareto is no longer the default browser")); if ($b) { "  the notice is there after $([Math]::Round($watch.Elapsed.TotalSeconds, 1)) s"; return } }; Start-Sleep -Milliseconds 300 }; "  no notice in $s s" }
function Press-Toast($name) { foreach ($t in @(Toast)) { $b = $t.FindFirst($Scope::Descendants, (New-Object System.Windows.Automation.PropertyCondition $A::NameProperty, $name)); if ($b) { "  pressing $name"; Use $b; return } }; "  no $name" }
Add-Type -Name Keys -Namespace Try -MemberDefinition '[DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);'
function Press-Center { foreach ($k in 0x5B, 0x4E) { [Try.Keys]::keybd_event($k, 0, 0, [UIntPtr]::Zero) }; foreach ($k in 0x4E, 0x5B) { [Try.Keys]::keybd_event($k, 0, 2, [UIntPtr]::Zero) } }
function Press-At($x, $y, $what) { "  pressing $what"; [void][Trial.Mouse]::SetCursorPos($x, $y); Start-Sleep -Milliseconds 300; [Trial.Mouse]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); [Trial.Mouse]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero) }
function Memory { "  $((Get-Content "$data\memory.json" -Raw) -replace '\s+', ' ')" }
$rules = '"rules":[{"id":"w","name":"Work","matchers":[{"type":"domain","values":["work.example"]}],"target":{"type":"browser","browser":"Test two"}},{"id":"g","name":"Old browser","matchers":[{"type":"domain","values":["old.example"]}],"target":{"type":"browser","browser":"Gone","label":"Old Browser"}}]'
function Level($l) { Settings ('{"schema_version":1,"primary":{"type":"browser","browser":"Test one"},"links":{"expand":false},"notices":{"links":"' + $l + '"},' + $rules + '}') }
New-Item -ItemType Directory -Force C:\trial | Out-Null; $got = "C:\trial\got.txt"; [IO.File]::WriteAllText($got, "", $utf8)
foreach ($n in "one", "two") {
  Add-Type -OutputType WindowsApplication -OutputAssembly "C:\trial\$n.exe" -TypeDefinition ('public class P { public static void Main(string[] a) { using (var m = new System.Threading.Mutex(false, "Trial")) { m.WaitOne(); System.IO.File.AppendAllText(@"C:\trial\got.txt", "' + $n + ' " + string.Join(" ", a) + "\r\n"); m.ReleaseMutex(); } } }')
  $key = "HKCU:\Software\Clients\StartMenuInternet\Test $n"; New-Item "$key\shell\open\command" -Force | Out-Null; Set-Item $key "Test $n"; Set-Item "$key\shell\open\command" "`"C:\trial\$n.exe`""
}
Level "rules"; [IO.File]::WriteAllText("$data\memory.json", '{"welcomed":true}', $utf8)
function Got { @(Get-Content $got) }
function Link([string[]]$urls) { $g = (Got).Count; $watch = [Diagnostics.Stopwatch]::StartNew(); foreach ($u in $urls) { Start-Process "$folder\viareto.exe" -ArgumentList $u }; while ($watch.Elapsed.TotalSeconds -lt 15) { if ((Got).Count -ge $g + $urls.Count) { "    the browser after $($watch.ElapsedMilliseconds) ms"; break }; Start-Sleep -Milliseconds 30 } }
Add-Type -Name Map -Namespace Try -MemberDefinition '[DllImport("user32.dll")] public static extern uint MapVirtualKeyW(uint c, uint t);'
function Tap($k) { $c = [byte][Try.Map]::MapVirtualKeyW($k, 0); [Try.Keys]::keybd_event($k, $c, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60; [Try.Keys]::keybd_event($k, $c, 2, [UIntPtr]::Zero) }
Add-Type -Name Front -Namespace Try -MemberDefinition '[DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow(); [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowTextW(IntPtr w, System.Text.StringBuilder s, int n); [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassNameW(IntPtr w, System.Text.StringBuilder s, int n); [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr w, out uint p);'
function Front { $w = [Try.Front]::GetForegroundWindow(); $t = New-Object System.Text.StringBuilder 200; [void][Try.Front]::GetWindowTextW($w, $t, 200); $c = New-Object System.Text.StringBuilder 200; [void][Try.Front]::GetClassNameW($w, $c, 200); $p = [uint32]0; [void][Try.Front]::GetWindowThreadProcessId($w, [ref]$p); "    in front: '$t' $c of $((Get-Process -Id $p -ErrorAction SilentlyContinue).ProcessName)" }
function Fronts($s) { $watch = [Diagnostics.Stopwatch]::StartNew(); $last = ""; while ($watch.Elapsed.TotalSeconds -lt $s) { $now = Front; if ($now -ne $last) { "$($watch.ElapsedMilliseconds) ms $now"; $last = $now }; Start-Sleep -Milliseconds 20 } }
function Lines { foreach ($p in Get-Process viareto -ErrorAction SilentlyContinue) { foreach ($w in $A::RootElement.FindAll($Scope::Children, (New-Object System.Windows.Automation.PropertyCondition $A::ProcessIdProperty, $p.Id))) { "    window '$($w.Current.Name)' $($w.Current.BoundingRectangle)"; foreach ($e in $w.FindAll($Scope::Descendants, [System.Windows.Automation.Condition]::TrueCondition)) { if ($e.Current.Name -and $e.Current.ControlType.ProgrammaticName -match "Text|Button|ListItem|MenuItem") { "      $($e.Current.ControlType.ProgrammaticName -replace 'ControlType.','') '$($e.Current.Name)'" } } } } }
Add-Type -Name Lock -Namespace Try -MemberDefinition '[DllImport("user32.dll", SetLastError = true)] public static extern bool SystemParametersInfoW(uint a, uint p, ref uint v, uint f); [DllImport("user32.dll", SetLastError = true, EntryPoint = "SystemParametersInfoW")] public static extern bool Set(uint a, uint p, IntPtr v, uint f);'
function Lock { $v = [uint32]77; [void][Try.Lock]::SystemParametersInfoW(0x2000, 0, [ref]$v, 0); "  the foreground is locked for $v ms; in the registry $((Get-ItemProperty 'HKCU:\Control Panel\Desktop').ForegroundLockTimeout)" }
Lock
Add-Type -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms, System.Drawing -OutputAssembly C:\trial\sender.exe -TypeDefinition @"
using System; using System.Diagnostics; using System.Windows.Forms;
public class Sender { [STAThread] public static void Main(string[] a) {
  Form last = null; for (int i = 2; i < a.Length; i++) { last = new Form { Text = a[i], Left = 100 + i * 60, Top = 100 + i * 60, Width = 500, Height = 200, StartPosition = FormStartPosition.Manual }; last.Show(); last.Activate(); }
  var t = new Timer { Interval = 2000 }; int n = 0; t.Tick += (s, e) => { if (n++ == 0) Process.Start(new ProcessStartInfo(a[0], a[1]) { UseShellExecute = false }); else if (n > 2) Application.Exit(); }; t.Start(); Application.Run(); } }
"@
$two = '"target":{"type":"browser","browser":"Test two"}'
Settings ('{"schema_version":1,"primary":{"type":"browser","browser":"Test one"},"links":{"expand":false},"rules":[' + (@(
  '{"id":"t","name":"Title","matchers":[{"type":"domain","values":["title.example"]},{"type":"window-title","values":["acme"]}],',
  '{"id":"k","name":"Keys","matchers":[{"type":"domain","values":["keys.example"]},{"type":"keys","values":["control+alt"]}],',
  '{"id":"n","name":"No keys","matchers":[{"type":"domain","values":["none.example"]},{"type":"keys","values":["none"]}],',
  '{"id":"w","name":"Way","matchers":[{"type":"domain","values":["way.example"]},{"type":"channel","values":["click"]}],',
  '{"id":"e","name":"Except","matchers":[{"type":"domain","values":["except.example"]}],"except":{"matchers":[{"type":"window-title","values":["private"]}]},') -replace '$', "$two}" -join ",") + ']}')
Get-Content "$data\settings.json"
"== installed"; $p = Start-Process msiexec -ArgumentList "/i `"$msi`" /qn" -PassThru; Wait-End $p a; Quit; $cli = "$folder\viareto-cli.exe"
$err = "$PWD\pics\stderr.txt"; $app = Start-Process "$folder\viareto.exe" -ArgumentList "--resident" -PassThru -RedirectStandardError $err; Start-Sleep 5
function New-Got($g) { $watch = [Diagnostics.Stopwatch]::StartNew(); while ($watch.Elapsed.TotalSeconds -lt 12 -and (Got).Count -le $g) { Start-Sleep -Milliseconds 50 }; Got | Select-Object -Skip $g | ForEach-Object { "    $_" } }
function Send-From($want, $url, [string[]]$titles) { $g = (Got).Count; "  want ${want}: $($titles -join ', ')"; $q = (@("$folder\viareto.exe", $url) + $titles | ForEach-Object { "`"$_`"" }) -join " "; Start-Process C:\trial\sender.exe -ArgumentList $q; Start-Sleep 1; Front; New-Got $g; Start-Sleep 4 }
"== the title"
Send-From two "https://title.example/1" "Team Acme"
Send-From one "https://title.example/2" "Home"
Send-From two "https://title.example/3" "Home", "Team Acme"
Send-From one "https://title.example/4" "Team Acme", "Home"
Send-From one "https://title.example/5" @()
Send-From two "https://except.example/1" "Home"
Send-From one "https://except.example/2" "Private things"
$cyr = -join [char[]](0x41A, 0x43E, 0x43C, 0x430, 0x43D, 0x434, 0x430); Send-From two "https://title.example/6" "$cyr ACME"
"== the keys"
function Held($want, $url, [int[]]$keys) { $g = (Got).Count; "  want $want with $($keys -join ', ')"; foreach ($k in $keys) { [Try.Keys]::keybd_event($k, [byte][Try.Map]::MapVirtualKeyW($k, 0), 0, [UIntPtr]::Zero) }; Start-Sleep -Milliseconds 300; Start-Process "$folder\viareto.exe" -ArgumentList $url; Start-Sleep 2; foreach ($k in $keys) { [Try.Keys]::keybd_event($k, [byte][Try.Map]::MapVirtualKeyW($k, 0), 2, [UIntPtr]::Zero) }; New-Got $g }
Held two "https://keys.example/1" 0x11, 0x12
Held one "https://keys.example/2" 0x11
Held one "https://none.example/1" 0x11
Held two "https://none.example/2" @()
"== the way"
Held two "https://way.example/1" @()
$g = (Got).Count; "  want one from the command line"; & $cli open "https://way.example/2" | Out-Null; New-Got $g
"== a real app"
[IO.File]::WriteAllText("C:\trial\Team Acme.txt", "a", $utf8); Start-Process notepad "`"C:\trial\Team Acme.txt`""; Start-Sleep 5; Front; Screen "notepad"
"  the link comes from this script, whose window is not the one in front"; Held one "https://title.example/notepad" @()
Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
& $cli doctor | Select-String -Context 0, 1 "itle"
Start-Process "$folder\viareto.exe"; Start-Sleep 5; Click-On "Rules"; Start-Sleep 2; Screen "rules"; Lines | Select-String "itle|held" | Select-Object -First 8
Get-Content $err -ErrorAction SilentlyContinue; Get-ChildItem $data | ForEach-Object { "  $($_.Name)" }; Select-String -Path "$data\*" -Pattern "Team Acme" | ForEach-Object { "  $($_.Filename): $($_.Line.Substring(0, [Math]::Min(80, $_.Line.Length)))" }
Quit; $p = Start-Process msiexec -ArgumentList "/x `"$msi`" /qn" -PassThru; Wait-End $p b
