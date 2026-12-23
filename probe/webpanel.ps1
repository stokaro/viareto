# Web apps of Chrome and Edge: from the panel of the real application and through the real launcher.
$ErrorActionPreference = "Continue"
$all = Get-Content probe\pictures.ps1 -Raw
Invoke-Expression $all.Substring(0, $all.IndexOf("cargo build -q"))
New-Item site\app, demo -ItemType Directory -Force | Out-Null
'<!doctype html><title>Page other</title>' | Set-Content site\other.html
'<!doctype html><title>Chat start</title><link rel="manifest" href="/app/manifest.json">' | Set-Content site\app\index.html
'<!doctype html><title>Chat room 7</title><link rel="manifest" href="/app/manifest.json">' | Set-Content site\app\room7.html
'{"name":"Test Chat","short_name":"Chat","start_url":"/app/index.html","scope":"/app/","display":"standalone","icons":[{"src":"/app/192.png","sizes":"192x192","type":"image/png"},{"src":"/app/512.png","sizes":"512x512","type":"image/png"}]}' | Set-Content site\app\manifest.json
foreach ($n in 192, 512) { $b = New-Object Drawing.Bitmap $n, $n; $g = [Drawing.Graphics]::FromImage($b); $g.Clear([Drawing.Color]::Teal); $b.Save("$PWD\site\app\$n.png", [Drawing.Imaging.ImageFormat]::Png) }
$server = Start-Process python -ArgumentList "-m", "http.server", "8080", "--bind", "127.0.0.1", "--directory", "site" -PassThru -WindowStyle Hidden -RedirectStandardError site.log -RedirectStandardOutput site.out
cargo build -q -p viareto -p viareto-cli 2>&1 | ForEach-Object { "$_" }
$program = (Resolve-Path target\debug\viareto.exe).Path; $cli = (Resolve-Path target\debug\viareto-cli.exe).Path
$env:VIARETO_DATA_DIR = (Resolve-Path demo).Path; $utf8 = New-Object System.Text.UTF8Encoding $false
$edge = "C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"; $chrome = "C:\Program Files\Google\Chrome\Application\chrome.exe"
foreach ($key in "HKLM:\SOFTWARE\Policies\Microsoft\Edge", "HKLM:\SOFTWARE\Policies\Google\Chrome") { New-Item $key -Force | Out-Null; Set-ItemProperty $key HideFirstRunExperience 1 -Type DWord
  Set-ItemProperty $key StartupBoostEnabled 0 -Type DWord; Set-ItemProperty $key BackgroundModeEnabled 0 -Type DWord
  Set-ItemProperty $key WebAppInstallForceList '[{"url":"http://localhost:8080/app/index.html","default_launch_container":"window","create_desktop_shortcut":true}]' }
function Quit { Get-Process msedge, chrome -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 4 }
function Web-Apps { (New-Object -ComObject Shell.Application).NameSpace("shell:AppsFolder").Items() | Where-Object { $_.Path -match "_crx_" } }
$script:before = 0
function New-Pages { Start-Sleep 1; $all = @(Get-Content site.log | Select-String 'GET (\S+html\S*)' | ForEach-Object { $_.Matches[0].Groups[1].Value }); "    asked: $(($all | Select-Object -Skip $script:before) -join ' ')"; $script:before = $all.Count }
function Titles { Get-Process chrome, msedge, firefox -ErrorAction SilentlyContinue | Where-Object MainWindowTitle | ForEach-Object { "    $($_.ProcessName) '$($_.MainWindowTitle)'" } }
"== rights"
for ($n = 0; $n -lt 6 -and @(Web-Apps).Count -lt 2; $n++) { Quit; foreach ($b in $edge, $chrome) { Start-Process $b -ArgumentList "--no-first-run", "--no-default-browser-check", "about:blank" }; for ($i = 0; $i -lt 16 -and @(Web-Apps).Count -lt 2; $i++) { Start-Sleep 5 } }
"starts: $n"; Web-Apps | ForEach-Object { "  $($_.Name) | $($_.Path)" }; Start-Sleep 5; New-Pages
Quit; Get-Process firefox -ErrorAction SilentlyContinue | Stop-Process -Force
"== the panel"
[IO.File]::WriteAllText("$env:VIARETO_DATA_DIR\settings.json", '{"schema_version":1,"links":{"expand":false}}', $utf8)
[IO.File]::WriteAllText("$env:VIARETO_DATA_DIR\memory.json", '{"welcomed":true}', $utf8)
(New-Object -ComObject Shell.Application).MinimizeAll()
$app = Start-Process $program -PassThru -RedirectStandardError "$PWD\pics\said.txt"
$window = Wait-Window $app.Id "*Settings*"; Press-Key $window "rules"; Start-Sleep 1; Press-Key $window "rule-add"; Start-Sleep 2
$editor = Windows-Of $app.Id | Where-Object { $_.Current.Name -like "*Rule*" } | Select-Object -First 1
$Item = New-Object System.Windows.Automation.PropertyCondition $A::ControlTypeProperty, ([System.Windows.Automation.ControlType]::ListItem)
$round = 0
$webs = @(Web-Apps); foreach ($wanted in @(@{ Name = "Google Chrome" }) + $webs + @(@{ Name = "Google Chrome" }, @{ Name = "Character Map" })) { $round++
  "  round ${round}: $($wanted.Name)"
  $box = Find $editor $A::AutomationIdProperty "target"
  $box.GetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern).Expand(); Start-Sleep 1
  $entry = Find $A::RootElement $A::NameProperty "Another App$([char]0x2026)"; if ($entry) { Use $entry }; Start-Sleep 5
  $kind = New-Object System.Windows.Automation.PropertyCondition $A::NameProperty, "Choose the app that opens the links."
  $panel = $A::RootElement.FindFirst($Scope::Descendants, $kind); if (-not $panel) { "  no panel; $($entry.Current.Name)"; Shoot "round-$round" 0 0 $screen.Width $screen.Height; continue }
  "  panel '$($panel.Current.Name)'"; if ($round -eq 1) { Shoot "panel" 0 0 $screen.Width $screen.Height }
  [void][Win]::SetForegroundWindow([IntPtr]$panel.Current.NativeWindowHandle); Start-Sleep 1
  [System.Windows.Forms.SendKeys]::SendWait("+{TAB}"); Start-Sleep 1; "  focus: $($A::FocusedElement.Current.ClassName) '$($A::FocusedElement.Current.Name)'"
  [System.Windows.Forms.SendKeys]::SendWait($wanted.Name.ToLower()); Start-Sleep 2
  if ($round -eq 3) { [System.Windows.Forms.SendKeys]::SendWait("{DOWN}"); Start-Sleep 1 }
  "  chosen: $($A::FocusedElement.Current.ClassName) '$($A::FocusedElement.Current.Name)'"
  Shoot "chosen-$round" 0 0 $screen.Width $screen.Height
  [System.Windows.Forms.SendKeys]::SendWait("{ENTER}"); Start-Sleep 3
  $value = $editor.FindFirst($Scope::Descendants, (New-Object System.Windows.Automation.PropertyCondition $A::AutomationIdProperty, "target"))
  "  target: $($value.GetCurrentPattern([System.Windows.Automation.SelectionPattern]::Pattern).Current.GetSelection() | ForEach-Object { $_.Current.Name })"
  $text = New-Object System.Windows.Automation.PropertyCondition $A::ControlTypeProperty, ([System.Windows.Automation.ControlType]::Text)
  $editor.FindAll($Scope::Descendants, $text) | ForEach-Object { $_.Current.Name } | Where-Object { $_ -match "app|site" } | ForEach-Object { "    text: $_" }
  $left = $A::RootElement.FindFirst($Scope::Descendants, $kind); if ($left) { "  the panel is still there: $($left.Current.Name)"; Shoot "left-$round" 0 0 $screen.Width $screen.Height; [void][Win]::SetForegroundWindow([IntPtr]$left.Current.NativeWindowHandle); [System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1; [System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1 }
  Shoot-Window $editor "editor-$round" }
[System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1
Stop-Process -Id $app.Id -Force; Get-Content pics\said.txt
"== a shortcut on the desktop"; foreach ($f in Get-ChildItem ([Environment]::GetFolderPath("Desktop")) -Filter "*Chat*.lnk") { $i = (New-Object -ComObject Shell.Application).NameSpace($f.DirectoryName).ParseName($f.Name); foreach ($p in "System.AppUserModel.ID", "System.Link.TargetParsingPath", "System.Link.Arguments") { "  $($f.Name) $p = $($i.ExtendedProperty($p))" } }
Stop-Process -Id $server.Id
exit 0
