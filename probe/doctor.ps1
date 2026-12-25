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
function Edges { "  Edge has $(@(Get-Process msedge -ErrorAction SilentlyContinue).Count) processes" }
Settings $good; [IO.File]::WriteAllText("$data\memory.json", '{"welcomed":true}', $utf8)
"== from an unpacked folder, nothing is registered"; $loose = "$PWD\loose"; New-Item -ItemType Directory $loose | Out-Null; $zip = (Get-ChildItem target\package\*\*.zip | Select-Object -First 1).FullName; Expand-Archive $zip $loose
$there = (Get-ChildItem $loose -Recurse -Filter viareto-cli.exe | Select-Object -First 1).FullName; "  $there"; Doctor $there @() $false
"== installed, not the default, not running"; $p = Start-Process msiexec -ArgumentList "/i `"$msi`" /qn /l*v `"$PWD\pics\install.txt`"" -PassThru; Wait-End $p a; $cli = "$folder\viareto-cli.exe"; Quit
Doctor $cli @("--test-link") $true; Edges
"== running"; Start-Process "$folder\viareto.exe" -ArgumentList "--resident"; Start-Sleep 5; Doctor $cli @() $false
Choice; Start-Process "ms-settings:defaultapps?registeredAppUser=Viareto"; Start-Sleep 7; Default; Start-Sleep 5; Screen "chosen"; Choice; Get-Process SystemSettings -ErrorAction SilentlyContinue | Stop-Process -Force
"== the default and running, with a test link"; Doctor $cli @("--test-link") $true; Edges; Get-ChildItem $env:LOCALAPPDATA\Viareto -Recurse | ForEach-Object { "    $($_.FullName)" }
"== the application starts for the link"; Quit; Doctor $cli @() $false; Doctor $cli @("--test-link") $true | Select-Object -Last 3; Edges; "  $(@(Get-Process viareto -ErrorAction SilentlyContinue).Count) viareto"
"== a damaged file of settings"; Quit; Settings '{ "schema_version": 1, "primary": '; Doctor $cli @() $false
"== a newer file"; Settings '{ "schema_version": 99 }'; Doctor $cli @() $false
"== a browser that is gone, a rule for a profile that is gone"; Settings '{"schema_version":1,"primary":{"type":"browser","browser":"Gone"},"rules":[{"id":"a","name":"Work","matchers":[{"type":"domain","values":["a.example"]}],"target":{"type":"browser","browser":"Google Chrome","profile":"Profile 9"}}]}'; Doctor $cli @() $false
"== the program's entry in the registry is gone"; Settings $good; 
reg export HKCU\Software\RegisteredApplications pics\registered.reg /y | Out-Null; Remove-ItemProperty HKCU:\Software\RegisteredApplications Viareto -ErrorAction SilentlyContinue; Doctor $cli @() $false; reg import pics\registered.reg 2>&1 | Out-Null
"== the page in the settings"; [IO.File]::WriteAllText("$data\memory.json", '{"welcomed":true,"settings_page":"diagnostics"}', $utf8); Quit; Start-Process "$folder\viareto.exe"; Start-Sleep 8
$process = Get-Process viareto | Select-Object -First 1; $w = Wait-Window $process.Id "*"; "  window '$($w.Current.Name)'"; Shoot-Window $w "page"
function Texts($what) { foreach ($e in $w.FindAll($Scope::Descendants, [System.Windows.Automation.Condition]::TrueCondition)) { $c = $e.Current; if ($c.Name -and $c.Name -match $what -and $c.ControlType.ProgrammaticName -match "Text|Button|Group|Pane|ListItem") { "    $($c.ControlType.ProgrammaticName -replace 'ControlType.','') '$($c.Name)' $($c.AutomationId) $($c.FullDescription)" } } }
Texts "."
Press-Key $w "send-test-link"; Start-Sleep 6; Shoot-Window $w "tested"; Texts "test link|came from|The link"; Edges
"== the page with a problem"
Settings '{"schema_version":1,"primary":{"type":"browser","browser":"Gone"}}'; Start-Sleep 2; Press-Key $w "check-again"; Start-Sleep 4; Shoot-Window $w "problem"; Texts "problem|installed"
$look = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"; Set-ItemProperty $look AppsUseLightTheme 0; Start-Sleep 3; Shoot-Window $w "problem-dark"; Set-ItemProperty $look AppsUseLightTheme 1; Start-Sleep 2
Press-Key $w "fix/browsers"; Start-Sleep 3; Shoot-Window $w "browsers"
"== a contrast theme"
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class Contrast {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] public struct H { public int Size, Flags; public string Scheme; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)] public static extern bool SystemParametersInfo(uint what, uint size, ref H to, uint how);
  public static bool On() { var h = new H(); h.Size = Marshal.SizeOf(typeof(H)); h.Flags = 1; h.Scheme = "High Contrast Black"; return SystemParametersInfo(0x43, (uint)h.Size, ref h, 2); }
}
"@
Press-Key $w "diagnostics"; [Contrast]::On(); Start-Sleep 5; Shoot-Window $w "contrast"
"== the program was moved away"; Quit; Move-Item $folder "$folder-moved"; Doctor "$folder-moved\viareto-cli.exe" @() $false
