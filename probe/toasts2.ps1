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
"== installed"; $p = Start-Process msiexec -ArgumentList "/i `"$msi`" /qn" -PassThru; Wait-End $p a; Quit; $cli = "$folder\viareto-cli.exe"; & $cli browsers | Select-Object -First 12
$err = "$PWD\pics\stderr.txt"; $app = Start-Process "$folder\viareto.exe" -ArgumentList "--resident" -PassThru -RedirectStandardError $err; Start-Sleep 5
"== do not disturb is on, as on every one of these machines"; Link "https://www.work.example/quiet?secret=1"; Start-Sleep 3; Screen "silenced"; Got
Press-Center; Start-Sleep 3; Screen "center"; Tap 0x1B; Start-Sleep 2
"== do not disturb is off"; Start-Process "ms-settings:notifications"; Start-Sleep 8
$page = $A::RootElement.FindFirst($Scope::Children, (New-Object System.Windows.Automation.PropertyCondition $A::NameProperty, "Settings")); $all = $page.FindAll($Scope::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
foreach ($e in $all) { $t = $null; if ($e.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref]$t)) { "  switch '$($e.Current.Name)' '$($e.Current.AutomationId)' $($t.Current.ToggleState)"; if (($e.Current.Name -like "*o not disturb*" -and $t.Current.ToggleState -eq "On") -or ($e.Current.Name -eq "Notifications" -and $t.Current.ToggleState -eq "Off")) { $t.Toggle(); Start-Sleep 1; "    now $($t.Current.ToggleState)" } } }
Close-Settings; Start-Sleep 2

[void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]
[void][Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime]
$id = "Stokaro.Viareto"; $M = [Windows.UI.Notifications.ToastNotificationManager]; $script:kept = @()
Add-Type -AssemblyName System.Drawing
function Send($tag, $words) { $x = New-Object Windows.Data.Xml.Dom.XmlDocument; $x.LoadXml("<toast launch=`"`"><visual><binding template=`"ToastGeneric`"><text>$words</text><text>Some text of the notice</text></binding></visual><actions><action content=`"One`" arguments=`"1`"/></actions></toast>"); $t = New-Object Windows.UI.Notifications.ToastNotification $x; $t.Tag = $tag; $t.Group = "viareto"; $script:kept += $t; $M::CreateToastNotifier($id).Show($t) }
function Take($tag) { $M::History.Remove($tag, "viareto", $id) }
function Look { $b = New-Object System.Drawing.Bitmap 360, 60; $g = [System.Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(650, 590, 0, 0, $b.Size); $n = 0; $h = 0; for ($x = 0; $x -lt 360; $x += 6) { for ($y = 0; $y -lt 60; $y += 6) { $p = $b.GetPixel($x, $y); if ($p.R -gt 200 -and $p.G -gt 200 -and $p.B -gt 200) { $n++ }; $h = ($h * 31 + $p.R) % 1000003 } }; $g.Dispose(); $b.Dispose(); @($n, $h) }
function Watch($name, $seconds) { $w = [Diagnostics.Stopwatch]::StartNew(); $last = -1; $k = 0; while ($w.Elapsed.TotalSeconds -lt $seconds) { $l = Look; $on = $l[0] -gt 250; $state = if ($on) { "on $($l[1])" } else { "off" }; if ($state -ne $last) { Start-Sleep -Milliseconds 250; $l = Look; $on = $l[0] -gt 250; $state = if ($on) { "on $($l[1])" } else { "off" }; if ($state -ne $last) { $k++; "    $([int]$w.ElapsedMilliseconds) ms $state"; if ($on) { Shoot "$name-$k" 600 440 424 290 }; $last = $state } }; Start-Sleep -Milliseconds 100 } }
function Fresh { foreach ($t in "a", "b") { Take $t }; Start-Sleep 12 }

function Log { Get-Content $err | Select-Object -Skip $script:read | ForEach-Object { "      $_" }; $script:read = (Get-Content $err).Count }
$script:read = 0; Get-Process WindowsTerminal, wsl -ErrorAction SilentlyContinue | Stop-Process -Force; Log
"== app five"; Link "https://work.example/1", "https://work.example/2", "https://work.example/3", "https://old.example/4", "https://work.example/5"; Watch "app-five" 30; Log
"== app five again"; Link "https://work.example/1", "https://work.example/2", "https://work.example/3", "https://old.example/4", "https://work.example/5"; Watch "app-five2" 30; Log
"== app one, then five after ten seconds"; Link "https://old.example/6"; Start-Sleep 11; Link "https://work.example/1", "https://work.example/2", "https://work.example/3", "https://old.example/4", "https://work.example/5"; Watch "app-five3" 30; Log
"== app three, 2.5 s apart"; Link "https://work.example/7"; Start-Sleep -Milliseconds 2500; Link "https://work.example/8"; Start-Sleep -Milliseconds 2500; Link "https://work.example/9"; Watch "app-apart" 15; Log
"== app two, 5 s apart"; Link "https://work.example/10"; Start-Sleep -Milliseconds 5000; Link "https://work.example/11"; Watch "app-apart5" 15; Log
Quit

function Change($tag, $words) { }
foreach ($round in 1, 2) { Get-Process WindowsTerminal, wsl -ErrorAction SilentlyContinue | Stop-Process -Force
"== $round A taken away, the new one at once"; Fresh; Send "a" "First a"; Start-Sleep 2; Take "a"; Send "a" "Second a"; Watch "$round-A" 12
"== $round B taken away, the new one 300 ms later"; Fresh; Send "a" "First a"; Start-Sleep 2; Take "a"; Start-Sleep -Milliseconds 300; Send "a" "Second a"; Watch "$round-B" 12
"== $round C hidden, the new one at once"; Fresh; Send "a" "First a"; $old = $script:kept[-1]; Start-Sleep 2; $M::CreateToastNotifier($id).Hide($old); Send "a" "Second a"; Watch "$round-C" 12
"== $round D another tag, then the old one taken away"; Fresh; Send "a" "First a"; Start-Sleep 2; Send "b" "Second b"; Take "a"; Watch "$round-D" 12
"== $round E the old one taken away, then another tag"; Fresh; Send "a" "First a"; Start-Sleep 2; Take "a"; Send "b" "Second b"; Watch "$round-E" 12
"== $round F another tag only"; Fresh; Send "a" "First a"; Start-Sleep 2; Send "b" "Second b"; Watch "$round-F" 25
"== $round G the same tag, twice"; Fresh; Send "a" "First a"; Start-Sleep 2; Send "a" "Second a"; Start-Sleep 3; Send "a" "Third a"; Watch "$round-G" 12
"== $round H hidden, 300 ms, the new one"; Fresh; Send "a" "First a"; $old = $script:kept[-1]; Start-Sleep 2; $M::CreateToastNotifier($id).Hide($old); Start-Sleep -Milliseconds 300; Send "a" "Second a"; Watch "$round-H" 12
}
"== the notifications of Windows"
