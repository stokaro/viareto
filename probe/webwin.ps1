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
$open = "http://localhost:8080"
foreach ($app in Web-Apps) {
  "== $($app.Name) $($app.Path)"; $browser = if ($app.Path -match "Edge") { $edge } else { $chrome }
  [IO.File]::WriteAllText("$env:VIARETO_DATA_DIR\settings.json", (@{ schema_version = 1; links = @{ expand = $false }; rules = @(@{ id = "a"; name = "chat"; target = @{ type = "app"; app = $app.Path }; matchers = @(@{ type = "prefix"; values = @("$open/", "http://127.0.0.1:8080/") }) }) } | ConvertTo-Json -Depth 9), $utf8)
  "  route"; & $cli route "$open/app/room7.html" 2>&1 | ForEach-Object { "    $_" }
  foreach ($state in "closed", "running", "again") {
    Quit; if ($state -ne "closed") { Start-Process $browser -ArgumentList "--no-first-run", "--no-default-browser-check", "about:blank"; Start-Sleep 6 }; New-Pages
    foreach ($k in 1..3) { "  ${state}: a page $k"; & $cli open "$open/app/room7.html?$state-$k" 2>&1 | ForEach-Object { "    $_" }; Start-Sleep 6; New-Pages }
    "  ${state}: two at once"; & $cli open "$open/app/room7.html?two-$state" "$open/app/room7.html?three-$state" 2>&1 | ForEach-Object { "    $_" }; Start-Sleep 6; New-Pages; Titles
    "  ${state}: outside of the app"; & $cli open "$open/other.html?$state" 2>&1 | ForEach-Object { "    $_" }; Start-Sleep 6; New-Pages; Titles
    "  ${state}: another site"; & $cli open "http://127.0.0.1:8080/other.html?site-$state" 2>&1 | ForEach-Object { "    $_" }; Start-Sleep 6; New-Pages; Titles
    "  ${state}: start"; & $cli start --app $app.Path 2>&1 | ForEach-Object { "    $_" }; Start-Sleep 5; New-Pages } }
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
foreach ($wanted in @(Web-Apps) + @(@{ Name = "Google Chrome" }, @{ Name = "Calculator" }, @{ Name = "Character Map" })) { $round++
  "  round ${round}: $($wanted.Name)"
  $box = Find $editor $A::AutomationIdProperty "target"
  $box.GetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern).Expand(); Start-Sleep 1
  $entry = Find $A::RootElement $A::NameProperty "Another App$([char]0x2026)"; if ($entry) { Use $entry }; Start-Sleep 5
  $kind = New-Object System.Windows.Automation.PropertyCondition $A::ClassNameProperty, "#32770"
  $panel = $A::RootElement.FindFirst($Scope::Descendants, $kind); if (-not $panel) { "  no panel"; Shoot "round-$round" 0 0 $screen.Width $screen.Height; continue }
  "  panel '$($panel.Current.Name)'"; if ($round -eq 1) { Shoot "panel" 0 0 $screen.Width $screen.Height }
  $list = $panel.FindFirst($Scope::Descendants, (New-Object System.Windows.Automation.PropertyCondition $A::ClassNameProperty, "UIItemsView"))
  $found = @($panel.FindAll($Scope::Descendants, $Item) | Where-Object { $_.Current.Name -eq $wanted.Name })
  "  entries with the name: $($found.Count)"
  # Two apps can have one name: each round takes its own.
  $at = if ($found.Count -gt 1 -and $round -eq 2) { 1 } else { 0 }
  if ($found) { $found[$at].GetCurrentPattern([System.Windows.Automation.ScrollItemPattern]::Pattern).ScrollIntoView(); Use $found[$at]; Start-Sleep 1; Shoot "chosen-$round" 0 0 $screen.Width $screen.Height }
  $button = Find $panel $A::NameProperty "Choose"; if ($button) { Use $button }; Start-Sleep 3
  $value = $editor.FindFirst($Scope::Descendants, (New-Object System.Windows.Automation.PropertyCondition $A::AutomationIdProperty, "target"))
  "  target: $($value.GetCurrentPattern([System.Windows.Automation.SelectionPattern]::Pattern).Current.GetSelection() | ForEach-Object { $_.Current.Name })"
  $text = New-Object System.Windows.Automation.PropertyCondition $A::ControlTypeProperty, ([System.Windows.Automation.ControlType]::Text)
  $editor.FindAll($Scope::Descendants, $text) | ForEach-Object { $_.Current.Name } | Where-Object { $_ -match "app|site" } | ForEach-Object { "    text: $_" }
  Shoot-Window $editor "editor-$round" }
Stop-Process -Id $app.Id -Force; Get-Content pics\said.txt
Stop-Process -Id $server.Id
exit 0
