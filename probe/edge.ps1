# Web apps of Edge and Chrome with different switches, and empty private windows.
$ErrorActionPreference = "Continue"
function Site { New-Item site\app -ItemType Directory -Force | Out-Null
  foreach ($n in "one", "two", "three", "four", "five", "six") { "<!doctype html><title>Page $n</title>" | Set-Content "site\$n.html" }
  '<!doctype html><title>Chat start</title><link rel="manifest" href="/app/manifest.json">' | Set-Content site\app\index.html
  '<!doctype html><title>Chat room 7</title><link rel="manifest" href="/app/manifest.json">' | Set-Content site\app\room7.html
  '{"name":"Test Chat","short_name":"Chat","start_url":"/app/index.html","scope":"/app/","display":"standalone","shortcuts":[{"name":"Room 7","url":"/app/room7.html"}],"icons":[{"src":"/app/192.png","sizes":"192x192","type":"image/png"},{"src":"/app/512.png","sizes":"512x512","type":"image/png"}]}' | Set-Content site\app\manifest.json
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
foreach ($key in "HKLM:\SOFTWARE\Policies\Microsoft\Edge") { New-Item $key -Force | Out-Null; Set-ItemProperty $key HideFirstRunExperience 1 -Type DWord
  Set-ItemProperty $key StartupBoostEnabled 0 -Type DWord; Set-ItemProperty $key BackgroundModeEnabled 0 -Type DWord
  Set-ItemProperty $key WebAppInstallForceList '[{"url":"http://localhost:8080/app/index.html","default_launch_container":"window","create_desktop_shortcut":false}]' }
"== rights"; Get-Process msedge -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2
$edge = "C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"
"  $((Get-Item $edge).VersionInfo.ProductVersion)"
function Quit { Get-Process msedge -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 4 }
$menu = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs"
for ($n = 0; $n -lt 4 -and -not $file; $n++) {
  Quit; Start-Process $edge -ArgumentList "--no-first-run", "about:blank"
  for ($i = 0; $i -lt 12; $i++) { Start-Sleep 5; $file = Get-ChildItem $menu -Recurse -Filter "*.lnk" | Where-Object { $_.Name -match "Chat|localhost" } | Select-Object -First 1; if ($file) { break } } }
"  start $n, after $($i * 5) s: $($file.FullName)"
if (-not $file) { Asked; "  no web app"; Stop-Process -Id $server.Id; exit 0 }
$l = (New-Object -ComObject WScript.Shell).CreateShortcut($file.FullName); "  $($l.TargetPath)"; "  $($l.Arguments)"
$id = "mngddbpmggnankblpddpmdlnkjlkeolh"; $proxy = $l.TargetPath; $where = "--profile-directory=Default --app-id=$id"; $switch = "--app-launch-url-for-shortcuts-menu-item"
$script:before = 0
function New-Pages { Start-Sleep 1; $all = @(Get-Content site.log | Select-String 'GET (\S+html\S*)' | ForEach-Object { $_.Matches[0].Groups[1].Value }); "  asked: $(($all | Select-Object -Skip $script:before) -join ' ')"; $script:before = $all.Count }
function Attempt($what, $arguments, $program = $proxy) { "== $what"; Start-Process $program -ArgumentList $arguments; Start-Sleep 7; Titles; New-Pages }
function Jumps { Get-ChildItem "$env:APPDATA\Microsoft\Windows\Recent\CustomDestinations" -ErrorAction SilentlyContinue | ForEach-Object { $text = [Text.Encoding]::Unicode.GetString([IO.File]::ReadAllBytes($_.FullName)); $odd = [Text.Encoding]::Unicode.GetString(([IO.File]::ReadAllBytes($_.FullName) | Select-Object -Skip 1)); foreach ($t in $text, $odd) { [regex]::Matches($t, '--[ -~]*app-id[ -~]*') | ForEach-Object { "  jump list: $($_.Value)" } } } }
New-Pages; Jumps
Attempt "it runs, just installed" "$where $switch=$page`?1"
Quit; Start-Process $edge -ArgumentList "--no-first-run", "about:blank"; Start-Sleep 15
Attempt "it runs after a new start" "$where $switch=$page`?2"
Attempt "it runs, once more" "$where $switch=$page`?3"
Attempt "it runs, with the first page as app-url" "$where --app-url=$b/app/index.html $switch=$page`?4 --app-launch-source=4"
Attempt "it runs, the switch before the app" "$switch=$page`?5 $where"
Attempt "it runs, the program itself" "$where $switch=$page`?6" $edge
foreach ($source in 1, 2, 5, 6, 7, 8, 10, 12, 14, 16) { Attempt "it runs, source $source" "$where $switch=$page`?s$source --app-launch-source=$source" }
Jumps
Quit; Attempt "closed" "$where $switch=$page`?7"; Attempt "only the app runs" "$where $switch=$page`?8"
Start-Process $edge -ArgumentList "about:blank"; Start-Sleep 5; Attempt "the app runs, then the browser" "$where $switch=$page`?9"
"== the first line of Edge's processes"; Get-CimInstance Win32_Process -Filter "name='msedge.exe'" | Where-Object { $_.CommandLine -notmatch "--type=" } | ForEach-Object { "  $($_.CommandLine)" }
Stop-Process -Id $server.Id
exit 0
