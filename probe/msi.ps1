# The installer the way a person uses it, on a disposable Windows: with its windows, from Settings, with the question.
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
"== install with windows"
$at = Get-Date; $p = Start-Process msiexec -ArgumentList "/i `"$msi`" /l*v `"$PWD\pics\install.txt`"" -PassThru
Start-Sleep 2; Screen "a1-progress"; Start-Sleep 3; Screen "a2-progress"; Wait-End $p a
Start-Sleep 8; Screen "a3-started"; Tops; Get-Process viareto | ForEach-Object { "  $($_.Path)" }
"== Start menu entry and installed apps"
Start-Process "ms-settings:appsfeatures"; Start-Sleep 8; Search "Viareto"; Start-Sleep 3; Screen "b1-installed-apps"
Start-Process "ms-settings:defaultapps?registeredAppUser=Viareto"; Start-Sleep 6; Screen "b2-default-apps"
Get-Process SystemSettings -ErrorAction SilentlyContinue | Stop-Process -Force
"== the choice of the user"
function Choice { "  http goes to $((Get-ItemProperty HKCU:\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\http\UserChoice -ErrorAction SilentlyContinue).ProgId), .html to $((Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.html\UserChoice -ErrorAction SilentlyContinue).ProgId)" }
Choice; Start-Process "ms-settings:defaultapps?registeredAppUser=Viareto"; Start-Sleep 6; Default; Start-Sleep 5; Screen "b3-chosen"; Choice
Get-Process SystemSettings -ErrorAction SilentlyContinue | Stop-Process -Force
"== an update with windows while it runs"
$first = "$PWD\first.msi"; Copy-Item $msi $first
cargo xtask package *> pics\package.txt; $msi = (Get-ChildItem target\package\*\*.msi).FullName; $ids = (Get-Process viareto).Id
$p = Start-Process msiexec -ArgumentList "/i `"$msi`" /l*v `"$PWD\pics\again.txt`"" -PassThru
Start-Sleep 3; Screen "c1-again"; Tops; Wait-End $p c; Start-Sleep 6; Choice; Screen "c3-after"; "  before $ids, now $((Get-Process viareto -ErrorAction SilentlyContinue).Id) $((Get-CimInstance Win32_Process -Filter "Name='viareto.exe'").CommandLine)"
"== remove as Settings does"
Set-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" Viareto "`"$folder\viareto.exe`" --resident"
$entry = Get-ChildItem HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall, HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall | Get-ItemProperty | Where-Object DisplayName -eq Viareto
$entry | Format-List DisplayName, DisplayVersion, Publisher, DisplayIcon, UninstallString, InstallLocation, EstimatedSize, WindowsInstaller, PSPath | Out-String
$p = Start-Process msiexec -ArgumentList "/X$($entry.PSChildName) /l*v `"$PWD\pics\remove.txt`"" -PassThru; Start-Sleep 6; Screen "d1-sure"; Tops
function Press($name) { $is = New-Object System.Windows.Automation.PropertyCondition $A::NameProperty, $name; foreach ($w in $A::RootElement.FindAll($Scope::Children, [System.Windows.Automation.Condition]::TrueCondition)) { $b = $w.FindFirst($Scope::Descendants, $is); if ($b) { "  pressing $name in '$($w.Current.Name)' of $((Get-Process -Id $w.Current.ProcessId).ProcessName)"; Use $b; return } }; "  no button $name" }
Click-On "Yes"; Start-Sleep 7; Screen "d2-question"; Tops
Click-On "Delete Everything"; Wait-End $p d; Screen "d4-after"
Choice; Start-Process "https://a.example/after-removal"; Start-Sleep 8; Screen "d5-link-after"; Tops
"  left: $(Test-Path $folder) $(Test-Path $env:APPDATA\Viareto) $(Test-Path $env:LOCALAPPDATA\Viareto) run '$((Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Run).Viareto)'"
Start-Process "ms-settings:defaultapps?registeredAppUser=Viareto"; Start-Sleep 5; Screen "e1-default-apps-after"
Copy-Item target\package\*\* pics\ -Include *.json, *.sha256
"== /passive does not ask"
$p = Start-Process msiexec -ArgumentList "/i `"$msi`" /qn" -PassThru; Wait-End $p p1; New-Item "$env:APPDATA\Viareto" -ItemType Directory -Force | Out-Null; Set-Content "$env:APPDATA\Viareto\settings.json" '{ "schema_version": 1 }'
Start-Process "$folder\viareto.exe" --resident; Start-Sleep 5; $was = (Get-Process viareto).Id; $p = Start-Process msiexec -ArgumentList "/i `"$first`" /passive" -PassThru; Wait-End $p p3; Start-Sleep 5; "  before $was, now $((Get-Process viareto -ErrorAction SilentlyContinue).Id), version of the program $((Get-Item $folder\viareto.exe).LastWriteTime)"
$msi = $first; $p = Start-Process msiexec -ArgumentList "/x `"$msi`" /passive" -PassThru; Wait-End $p p2; "  left: $(Test-Path $folder) $(Test-Path $env:APPDATA\Viareto)"
"== a user without rights"
Copy-Item $msi C:\Users\Public\v.msi; $secret = ConvertTo-SecureString ("Aa1!" + [guid]::NewGuid()) -AsPlainText -Force
New-LocalUser trial -Password $secret | Out-Null; Add-LocalGroupMember Users trial -ErrorAction SilentlyContinue
$p = Start-Process msiexec -Credential (New-Object PSCredential "trial", $secret) -LoadUserProfile -WorkingDirectory C:\Users\Public -ArgumentList "/i C:\Users\Public\v.msi /qn /l*v C:\Users\Public\std.txt" -PassThru; [void]$p.Handle; $p.WaitForExit(120000) | Out-Null; "  ended $($p.ExitCode)"
Get-ChildItem C:\Users\trial\AppData\Local\Programs\Viareto -Name | Select-Object -First 5; Copy-Item C:\Users\Public\std.txt pics\; Get-LocalGroupMember Administrators | ForEach-Object { "  administrator $($_.Name)" }
exit 0
