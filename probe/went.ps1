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
function Tap($k) { [Try.Keys]::keybd_event($k, 0, 0, [UIntPtr]::Zero); [Try.Keys]::keybd_event($k, 0, 2, [UIntPtr]::Zero) }
Add-Type -Name Front -Namespace Try -MemberDefinition '[DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow(); [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowTextW(IntPtr w, System.Text.StringBuilder s, int n);'
function Front { $t = New-Object System.Text.StringBuilder 200; [void][Try.Front]::GetWindowTextW([Try.Front]::GetForegroundWindow(), $t, 200); "    in front: '$t'" }
function Lines { foreach ($p in Get-Process viareto -ErrorAction SilentlyContinue) { foreach ($w in $A::RootElement.FindAll($Scope::Children, (New-Object System.Windows.Automation.PropertyCondition $A::ProcessIdProperty, $p.Id))) { "    window '$($w.Current.Name)' $($w.Current.BoundingRectangle)"; foreach ($e in $w.FindAll($Scope::Descendants, [System.Windows.Automation.Condition]::TrueCondition)) { if ($e.Current.Name -and $e.Current.ControlType.ProgrammaticName -match "Text|Button|ListItem|MenuItem") { "      $($e.Current.ControlType.ProgrammaticName -replace 'ControlType.','') '$($e.Current.Name)'" } } } } }
"== installed"; $p = Start-Process msiexec -ArgumentList "/i `"$msi`" /qn" -PassThru; Wait-End $p a; Quit; $cli = "$folder\viareto-cli.exe"; & $cli browsers | Select-Object -First 12
$err = "$PWD\pics\stderr.txt"; $app = Start-Process "$folder\viareto.exe" -ArgumentList "--resident" -PassThru -RedirectStandardError $err; Start-Sleep 5
"== do not disturb is on, as on every one of these machines"; Link "https://www.work.example/quiet?secret=1"; Start-Sleep 3; Screen "silenced"; Got
Press-Center; Start-Sleep 3; Screen "center"; Tap 0x1B; Start-Sleep 2
"== do not disturb is off"; Start-Process "ms-settings:notifications"; Start-Sleep 8
$page = $A::RootElement.FindFirst($Scope::Children, (New-Object System.Windows.Automation.PropertyCondition $A::NameProperty, "Settings")); $all = $page.FindAll($Scope::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
foreach ($e in $all) { $t = $null; if ($e.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref]$t)) { "  switch '$($e.Current.Name)' '$($e.Current.AutomationId)' $($t.Current.ToggleState)"; if (($e.Current.Name -like "*o not disturb*" -and $t.Current.ToggleState -eq "On") -or ($e.Current.Name -eq "Notifications" -and $t.Current.ToggleState -eq "Off")) { $t.Toggle(); Start-Sleep 1; "    now $($t.Current.ToggleState)" } } }
Close-Settings; Start-Sleep 2
"== a rule"; Link "https://www.work.example/a?secret=1"; for ($i = 1; $i -le 6; $i++) { Start-Sleep -Milliseconds 700; Screen "rule-$i" }; Front
"== open elsewhere"; Start-Sleep 6; Link "https://www.work.example/b"; Start-Sleep 3; Screen "before-elsewhere"; Press-At 737 673 "Open Elsewhere"; Start-Sleep 3; Screen "elsewhere"; Front; Lines; Tap 0x31; Start-Sleep 2; Screen "elsewhere-after"; Got | Select-Object -Last 2
"== edit the rule"; Start-Sleep 5; Link "https://work.example/c"; Start-Sleep 3; Press-At 897 673 "Edit Rule"; Start-Sleep 4; Screen "edit"; Front; Tap 0x1B; Start-Sleep 2
"== a browser that is gone"; Start-Sleep 5; Link "https://old.example/d"; Start-Sleep 3; Screen "gone"
"== five at once"; Start-Sleep 7; Link "https://work.example/1", "https://work.example/2", "https://work.example/3", "https://old.example/4", "https://work.example/5"; for ($i = 1; $i -le 9; $i++) { Start-Sleep -Milliseconds 1300; Screen "many-$i" }
"== the notice itself"; Start-Sleep 7; Link "https://work.example/e"; Start-Sleep 3; Screen "before-whole"; Press-At 728 600 "the notice"; Start-Sleep 4; Screen "alert"; Front; Lines; Tap 0x1B; Start-Sleep 1
"== turned off for Viareto"; $k = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\Stokaro.Viareto"; New-Item $k -Force | Out-Null; New-ItemProperty $k -Name Enabled -Value 0 -PropertyType DWord -Force | Out-Null; Start-Sleep 2; Link "https://work.example/f"; Start-Sleep 3; Screen "declined"; Got | Select-Object -Last 1
Start-Process "$folder\viareto.exe"; Start-Sleep 5; Screen "settings"; Lines | Select-String "otice|here a link|address|Windows"
"== the notifications of Windows"; Get-WinEvent -LogName "Microsoft-Windows-PushNotification-Platform/Operational" -MaxEvents 400 -ErrorAction SilentlyContinue | Where-Object { $_.Message -match "Viareto" } | Select-Object -First 12 | ForEach-Object { "  $($_.Id) $($_.Message.Substring(0, [Math]::Min(220, $_.Message.Length)))" }
Get-Content $err -ErrorAction SilentlyContinue; Get-ChildItem $data | ForEach-Object { "  $($_.Name)" }
Quit; $p = Start-Process msiexec -ArgumentList "/x `"$msi`" /qn" -PassThru; Wait-End $p b
