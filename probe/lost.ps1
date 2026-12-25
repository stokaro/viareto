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
Settings $good; [IO.File]::WriteAllText("$data\memory.json", '{"welcomed":true}', $utf8)
"== do not disturb is off"; Start-Process "ms-settings:notifications"; Start-Sleep 8
$page = $A::RootElement.FindFirst($Scope::Children, (New-Object System.Windows.Automation.PropertyCondition $A::NameProperty, "Settings")); $all = $page.FindAll($Scope::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
foreach ($e in $all) { $t = $null; if ($e.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref]$t)) { "  switch '$($e.Current.Name)' '$($e.Current.AutomationId)' $($t.Current.ToggleState)"; if (($e.Current.Name -like "*o not disturb*" -and $t.Current.ToggleState -eq "On") -or ($e.Current.Name -eq "Notifications" -and $t.Current.ToggleState -eq "Off")) { $t.Toggle(); Start-Sleep 1; "    now $($t.Current.ToggleState)" } } }
Screen "disturb"; Close-Settings
function Film($name, $n) { for ($i = 1; $i -le $n; $i++) { Screen "$name-$i"; Start-Sleep -Milliseconds 700 } }
"== a notice of another program, to compare"; [void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]; [void][Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime]
$x = New-Object Windows.Data.Xml.Dom.XmlDocument; $x.LoadXml('<toast><visual><binding template="ToastGeneric"><text>Compare</text><text>A notice of PowerShell</text></binding></visual></toast>')
$ps = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'; $n = [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($ps); $n.Show((New-Object Windows.UI.Notifications.ToastNotification $x)); "  setting: $($n.Setting)"; Film "compare" 5
Press-Center; Start-Sleep 3; if ((Get-CimInstance Win32_OperatingSystem).ProductType -ne 1) { [Try.Keys]::keybd_event(0x20, 0, 0, [UIntPtr]::Zero); [Try.Keys]::keybd_event(0x20, 0, 2, [UIntPtr]::Zero); Start-Sleep 2 }; Screen "center0"; [Try.Keys]::keybd_event(0x1B, 0, 0, [UIntPtr]::Zero); [Try.Keys]::keybd_event(0x1B, 0, 2, [UIntPtr]::Zero); Start-Sleep 2
"== which picture a notice takes"
Add-Type -AssemblyName System.Drawing; $icon = New-Object System.Drawing.Icon "$PWD\apps\viareto\windows\Viareto.ico", 256, 256; $icon.ToBitmap().Save("$PWD\pics\sign.png")
$kinds = @{ "ico" = "$PWD\apps\viareto\windows\Viareto.ico"; "png" = "$PWD\pics\sign.png"; "exe" = "$((Get-ChildItem target\*\release\viareto.exe | Select-Object -First 1).FullName),0"; "program" = "$((Get-ChildItem target\*\release\viareto.exe | Select-Object -First 1).FullName)" }
foreach ($k in $kinds.Keys) { $key = "HKCU:\Software\Classes\AppUserModelId\Stokaro.Try.$k"; New-Item $key -Force | Out-Null; Set-ItemProperty $key DisplayName "Try $k"; Set-ItemProperty $key IconUri $kinds[$k]; "  $k $($kinds[$k])"
  $n = [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier("Stokaro.Try.$k"); $t = New-Object Windows.UI.Notifications.ToastNotification $x; $n.Show($t); Start-Sleep 3; Screen "icon-$k"; $n.Hide($t); Start-Sleep 2; Remove-Item $key }
Get-Process ShellExperienceHost, explorer -ErrorAction SilentlyContinue | ForEach-Object { "  $($_.ProcessName) $($_.Id) session $($_.SessionId) responding $($_.Responding)" }
foreach ($w in $A::RootElement.FindAll($Scope::Children, [System.Windows.Automation.Condition]::TrueCondition)) { "  window '$($w.Current.Name)' '$($w.Current.ClassName)' $($w.Current.BoundingRectangle)" }
"== installed, chosen in Settings"; $p = Start-Process msiexec -ArgumentList "/i `"$msi`" /qn /l*v `"$PWD\pics\install.txt`"" -PassThru; Wait-End $p a; $cli = "$folder\viareto-cli.exe"; Get-Process viareto -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2
(Get-ItemProperty "HKCU:\Software\Classes\AppUserModelId\Stokaro.Viareto" | Out-String).Trim(); Role
$err = "$PWD\pics\stderr.txt"; $app = Start-Process "$folder\viareto.exe" -ArgumentList "--resident" -PassThru -RedirectStandardError $err; Start-Sleep 5
Choose "registeredAppUser=Viareto" "mine"; Start-Sleep 5; Role; Memory
"== Edge takes the links"; Choose "registeredAppMachine=Microsoft Edge" ""; Film "lost" 4; Role; Add-Type -AssemblyName System.Windows.Forms;  Screen "toast"; foreach ($t in @(Toast)) { All-Of $t "  " }; Memory; & $cli default-browser; & $cli default-browser --json
"== a press on the button"; Close-Settings; Quit; $app = Start-Process "$folder\viareto.exe" -ArgumentList "--resident" -PassThru; Start-Sleep 5; Choose "registeredAppUser=Viareto" ""; Start-Sleep 4; Choose "registeredAppMachine=Microsoft Edge" ""; Close-Settings; Start-Sleep 1; Screen "before-press"; Press-At 737 673 "Make Default…"; Start-Sleep 7; Screen "pressed"; Default; Start-Sleep 5; Role; Memory
"== lost again, and the notice itself"; Choose "registeredAppMachine=Microsoft Edge" ""; Close-Settings; Start-Sleep 1; Screen "toast2"; Press-At 728 589 "the notice"; Start-Sleep 5; Screen "whole"; $w = Wait-Window (Get-Process viareto | Select-Object -First 1).Id "*"; Shoot-Window $w "general"
"== lost while it does not run, then Do Not Warn"; Choose "registeredAppUser=Viareto" ""; Start-Sleep 4; Memory; Get-Process viareto | Stop-Process -Force; Start-Sleep 1; Choose "registeredAppMachine=Microsoft Edge" ""; Close-Settings; Start-Process "$folder\viareto.exe" -ArgumentList "--resident" -RedirectStandardError "$PWD\pics\stderr2.txt"; Start-Sleep 4; Screen "start"; Press-At 897 673 "Do Not Warn Me"; Start-Sleep 3; Get-Content "$data\settings.json"; Memory
"== the links go back"; & $cli default-browser remove; Role; & $cli default-browser
"== the notifications of Windows"; Get-WinEvent -LogName "Microsoft-Windows-PushNotification-Platform/Operational" -MaxEvents 400 -ErrorAction SilentlyContinue | Where-Object { $_.Message -match "Viareto" } | Select-Object -First 12 | ForEach-Object { "  $($_.Id) $($_.Message.Substring(0, [Math]::Min(220, $_.Message.Length)))" }
Get-Content $err -ErrorAction SilentlyContinue; Get-Content pics\stderr2.txt -ErrorAction SilentlyContinue
"== removed"; Get-Process viareto -ErrorAction SilentlyContinue | Stop-Process -Force; $p = Start-Process msiexec -ArgumentList "/x `"$msi`" /qn" -PassThru; Wait-End $p b; Test-Path "HKCU:\Software\Classes\AppUserModelId\Stokaro.Viareto"
