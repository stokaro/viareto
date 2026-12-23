# Web apps of Edge and Chrome with different switches, and empty private windows.
$ErrorActionPreference = "Continue"
function Site { New-Item site\app -ItemType Directory -Force | Out-Null
  foreach ($n in "one", "two", "three", "four", "five", "six") { "<!doctype html><title>Page $n</title>" | Set-Content "site\$n.html" }
  '<!doctype html><title>Chat start</title><link rel="manifest" href="/app/manifest.json">' | Set-Content site\app\index.html
  '<!doctype html><title>Chat room 7</title><link rel="manifest" href="/app/manifest.json">' | Set-Content site\app\room7.html
  '{"name":"Test Chat","short_name":"Chat","start_url":"/app/index.html","scope":"/app/","display":"standalone","icons":[{"src":"/app/192.png","sizes":"192x192","type":"image/png"},{"src":"/app/512.png","sizes":"512x512","type":"image/png"}]}' | Set-Content site\app\manifest.json
  Add-Type -AssemblyName System.Drawing
  foreach ($n in 192, 512) { $b = New-Object Drawing.Bitmap $n, $n; $g = [Drawing.Graphics]::FromImage($b); $g.Clear([Drawing.Color]::Teal); $b.Save("$PWD\site\app\$n.png", [Drawing.Imaging.ImageFormat]::Png) } }
Site
$server = Start-Process python -ArgumentList "-m", "http.server", "8080", "--bind", "127.0.0.1", "--directory", "site" -PassThru -WindowStyle Hidden -RedirectStandardError site.log -RedirectStandardOutput site.out
function Shown($name) { Get-Process $name -ErrorAction SilentlyContinue | Where-Object MainWindowTitle | ForEach-Object { "  $($_.Id) '$($_.MainWindowTitle)' $($_.Path)" } }
function Lines($name) { Get-CimInstance Win32_Process -Filter "name='$name.exe'" | Where-Object { $_.CommandLine -notmatch "contentproc|--type=" } | ForEach-Object { "  $($_.ProcessId) $($_.CommandLine)" } }
function Stored0 { foreach ($p in "$env:LOCALAPPDATA\Packages\$($package.PackageFamilyName)", "$env:APPDATA\Mozilla") { Get-ChildItem $p -Recurse -Filter profiles.ini -ErrorAction SilentlyContinue | ForEach-Object { "  $($_.FullName)"; (Get-Content $_.FullName | Select-String "^Path|^\[Install").Line | ForEach-Object { "    $_" } } } }
function Seen { Start-Sleep 1; "  asked: $((Get-Content site.log | Select-String 'GET (\S+html\S*)' | ForEach-Object { $_.Matches[0].Groups[1].Value }) -join ' ')" }


$b = "http://localhost:8080"; $page = "$b/app/room7.html"
function Titles { Get-Process firefox, chrome, msedge -ErrorAction SilentlyContinue | Where-Object MainWindowTitle | ForEach-Object { "  $($_.ProcessName) '$($_.MainWindowTitle)'" } }
function Asked { Start-Sleep 1; "  asked: $((Get-Content site.log | Select-String 'GET (\S+html\S*)' | ForEach-Object { $_.Matches[0].Groups[1].Value }) -join ' ')" }
$cli = (Resolve-Path target\debug\viareto-cli.exe).Path
New-Item demo -ItemType Directory -Force | Out-Null; $env:VIARETO_DATA_DIR = (Resolve-Path demo).Path
[IO.File]::WriteAllText("$env:VIARETO_DATA_DIR\settings.json", '{"schema_version":1,"links":{"expand":false}}')
"== rights"
foreach ($p in "C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe", "C:\Program Files\Google\Chrome\Application\chrome.exe") { "  $((Get-Item $p).VersionInfo.ProductVersion) $p" }
foreach ($key in "HKLM:\SOFTWARE\Policies\Google\Chrome", "HKLM:\SOFTWARE\Policies\Microsoft\Edge") { New-Item $key -Force | Out-Null; Set-ItemProperty $key HideFirstRunExperience 1 -Type DWord }
foreach ($browser in @("Google Chrome", "chrome"), @("Microsoft Edge", "msedge"), @("Mozilla Firefox", "firefox")) {
  "== $($browser[0]), an empty private window, closed"; & $cli start --app $browser[0] --private; Start-Sleep 12; Titles
  "== $($browser[0]), an ordinary one"; & $cli open --app $browser[0] "$b/one.html"; Start-Sleep 5; Titles
  "== $($browser[0]), an empty private window, it runs"; & $cli start --app $browser[0] --private; Start-Sleep 5; Titles
  Get-Process $browser[1] -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 3 }
foreach ($key in "HKLM:\SOFTWARE\Policies\Google\Chrome", "HKLM:\SOFTWARE\Policies\Microsoft\Edge") {
  Set-ItemProperty $key WebAppInstallForceList '[{"url":"http://localhost:8080/app/index.html","default_launch_container":"window","create_desktop_shortcut":false}]' }
$edge = "C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"
Start-Process $edge -ArgumentList "--no-first-run", "about:blank"
for ($i = 0; $i -lt 24; $i++) { Start-Sleep 5; $file = Get-ChildItem "$env:APPDATA\Microsoft\Windows\Start Menu\Programs" -Recurse -Filter "*.lnk" | Where-Object { $_.Name -match "Chat|localhost" } | Select-Object -First 1; if ($file) { break } }
"  after $($i * 5) s: $($file.FullName)"
$l = (New-Object -ComObject WScript.Shell).CreateShortcut($file.FullName); "  $($l.TargetPath)"; "  $($l.Arguments)"
Get-ChildItem "$env:LOCALAPPDATA\Microsoft\Edge\User Data" -Directory | Where-Object { Test-Path "$($_.FullName)\Preferences" } | ForEach-Object { "  profile $($_.Name)" }
$id = "mngddbpmggnankblpddpmdlnkjlkeolh"; $proxy = $l.TargetPath
$profile0 = if ($l.Arguments -match '--profile-directory=("[^"]+"|\S+)') { $Matches[0] }
function Attempt($what, $arguments, $program = $proxy) { "== $what"; Start-Process $program -ArgumentList $arguments; Start-Sleep 7; Titles; Asked }
foreach ($state in "it runs", "closed") {
  if ($state -eq "closed") { }
  foreach ($case in @(
    @("the switch at the end of its own arguments", "$($l.Arguments) --app-launch-url-for-shortcuts-menu-item=$page`?own-$($state[0])"),
    @("the switch without app-url and source", "$profile0 --app-id=$id --app-launch-url-for-shortcuts-menu-item=$page`?plain-$($state[0])"),
    @("the switch without app-url", "$profile0 --app-id=$id --app-launch-url-for-shortcuts-menu-item=$page`?source-$($state[0]) --app-launch-source=4"),
    @("the switch and app-url without the source", "$profile0 --app-id=$id --app-url=$b/app/index.html --app-launch-url-for-shortcuts-menu-item=$page`?url-$($state[0])"),
    @("the program itself", "$profile0 --app-id=$id --app-launch-url-for-shortcuts-menu-item=$page`?itself-$($state[0])", $edge))) {
    if ($state -eq "closed") { Get-Process msedge -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 3 }
    if ($case.Count -gt 2) { Attempt "$state, $($case[0])" $case[1] $case[2] } else { Attempt "$state, $($case[0])" $case[1] } } }
Stop-Process -Id $server.Id
exit 0
