# Local pages from the Explorer with Viareto as the default browser of a disposable Windows.
$ErrorActionPreference = "Continue"
$all = Get-Content probe\pictures.ps1 -Raw
Invoke-Expression $all.Substring(0, $all.IndexOf("cargo build -q"))
"== rights"
$utf8 = New-Object System.Text.UTF8Encoding $false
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
"  choices:"; foreach ($e in ".htm", ".html", ".xhtml", ".xht", ".shtml") { "    $e $((Get-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\$e\UserChoice" -ErrorAction SilentlyContinue).ProgId)" }
foreach ($b in "Google\Chrome", "Microsoft\Edge") { $k = "HKLM:\Software\Policies\$b"; New-Item $k -Force | Out-Null; Set-ItemProperty $k HideFirstRunExperience 1 -Type DWord; Set-ItemProperty $k BackgroundModeEnabled 0 -Type DWord; Set-ItemProperty $k StartupBoostEnabled 0 -Type DWord }
New-Item pages, private -ItemType Directory -Force | Out-Null
$P = "$PWD\pages\z$([char]0x142)oty $([char]0x672c) #1 100%.html"; $X = "$PWD\pages\second page.xhtml"; $V = "$PWD\private\a & b.html"
[IO.File]::WriteAllText($P, "<title>Gold page</title><p>text", $utf8); [IO.File]::WriteAllText($V, "<title>Private page</title><p>text", $utf8)
[IO.File]::WriteAllText($X, '<html xmlns="http://www.w3.org/1999/xhtml"><head><title>Second page</title></head><body/></html>', $utf8)
$json = @{ schema_version = 1; links = @{ expand = $false }; history = @{ keep = $true }; primary = @{ type = "browser"; browser = "Google Chrome" }; rules = @(@{ id = "a"; name = "Private"; matchers = @(@{ type = "prefix"; values = @("$PWD\private\") }); target = @{ type = "browser"; browser = "Microsoft Edge" } }) } | ConvertTo-Json -Depth 8
[IO.File]::WriteAllText("$PWD\demo\settings.json", $json, $utf8); & $cli browsers
$own = "$env:APPDATA\Viareto"; "  own folder $own, there: $(Test-Path $own)"; Get-ChildItem $env:APPDATA, $env:LOCALAPPDATA -Filter '*iareto*' | ForEach-Object { "  $($_.FullName)" }
New-Item $own -ItemType Directory -Force | Out-Null; Copy-Item demo\settings.json, demo\memory.json $own
function Titles { Start-Sleep 7; Get-Process chrome, msedge, viareto -ErrorAction SilentlyContinue | Where-Object MainWindowTitle | ForEach-Object { "    $($_.ProcessName) '$($_.MainWindowTitle)'" }; $script:n++; Shoot "$($script:n)-screen" 0 0 $screen.Width $screen.Height; Get-Process chrome, msedge -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2 }
$script:n = 1
"== HTML from the Explorer, nothing runs"; & explorer.exe $P; Titles
"== XHTML"; & explorer.exe $X; Titles
"== a rule"; & explorer.exe $V; Titles
Get-Process viareto -ErrorAction SilentlyContinue | Stop-Process -Force; $env:VIARETO_DATA_DIR = $own; $app = Start-Process $program -ArgumentList "--resident" -PassThru; Start-Sleep 4
"== HTML, Viareto runs"; & explorer.exe $P; Titles
"== a file that is not there"; & $program --open-link "$PWD\pages\gone page.html"; Titles
"== a file link"; & $program --open-link "file:///$($V.Replace('\', '/').Replace(' ', '%20'))"; Titles
"== an XHTML page that the user gives to Viareto"; Set-ItemProperty (New-Item "HKCU:\Software\Classes\.xhtml" -Force).PSPath '(default)' 'ViaretoHTML'; Start-Process $X; Titles
"== the history"; Get-Content "$own\history.json"
"== the command line"; & $cli route $P --json
Stop-Process -Id $app.Id -Force; & $cli default-browser remove; & $cli default-browser
Get-Content "$own\history.json"
