# What Windows says about a browser from a package, and how it starts with arguments.
$ErrorActionPreference = "Continue"
New-Item pics -ItemType Directory -Force | Out-Null
$version = (Invoke-RestMethod https://product-details.mozilla.org/1.0/firefox_versions.json).LATEST_FIREFOX_VERSION
$kind = if ($env:PROCESSOR_ARCHITECTURE -eq "ARM64" -or [Runtime.InteropServices.RuntimeInformation]::OSArchitecture -eq "Arm64") { "win64-aarch64" } else { "win64" }
$url = "https://archive.mozilla.org/pub/firefox/releases/$version/$kind/multi/Firefox%20Setup%20$version.msix"
"get $url"; curl.exe -sL -o firefox.msix $url
Add-AppxPackage -Path .\firefox.msix
$package = Get-AppxPackage *Firefox*; $package | Format-List Name, PackageFullName, PackageFamilyName, InstallLocation | Out-String -Width 250
$user = "$($package.PackageFamilyName)!App"
$program = Join-Path $package.InstallLocation "VFS\ProgramFiles\MozillaFirefox Package Root\firefox.exe"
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
function Stored { foreach ($p in "$env:LOCALAPPDATA\Packages\$($package.PackageFamilyName)", "$env:APPDATA\Mozilla") { Get-ChildItem $p -Recurse -Filter profiles.ini -ErrorAction SilentlyContinue | ForEach-Object { "  $($_.FullName)"; (Get-Content $_.FullName | Select-String "^Path|^\[Install").Line | ForEach-Object { "    $_" } } } }
function Seen { Start-Sleep 1; "  asked: $((Get-Content site.log | Select-String 'GET (\S+html\S*)' | ForEach-Object { $_.Matches[0].Groups[1].Value }) -join ' ')" }

"== rights"; icacls $package.InstallLocation; icacls "C:\Program Files\WindowsApps"
$cli = (Resolve-Path target\debug\viareto-cli.exe).Path
New-Item demo -ItemType Directory -Force | Out-Null; $env:VIARETO_DATA_DIR = (Resolve-Path demo).Path
$program = Join-Path $package.InstallLocation "VFS\ProgramFiles\MozillaFirefox Package Root\firefox.exe"
$other = "C:\Program Files\Mozilla Firefox\firefox.exe"
function Quit { Get-Process firefox -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 3 }
function Titles { Get-Process firefox -ErrorAction SilentlyContinue | Where-Object MainWindowTitle | ForEach-Object { "  $($_.Id) '$($_.MainWindowTitle)' $(if ($_.Path -eq $program) { 'package' } else { 'other' })" } }
function Asked { Start-Sleep 1; "  asked: $((Get-Content site.log | Select-String 'GET (\S+html\S*)' | ForEach-Object { $_.Matches[0].Groups[1].Value }) -join ' ')" }
$b = "http://localhost:8080"
"== the first start, for the profiles"
Start-Process $program -ArgumentList "$b/one.html"; Start-Sleep 15; Titles; Quit
Start-Process $program -ArgumentList '-CreateProfile', 'work'; Start-Sleep 5; Quit; Stored
"== the list"; & $cli browsers; & $cli browsers --json | Select-String "Mozilla" 
$list = (& $cli browsers --json | ConvertFrom-Json).browsers
$found = $list | Where-Object { $_.id -match "MozillaFirefox_" }; $found | ConvertTo-Json -Depth 5
$ids = $found.profiles | ForEach-Object { $_.id }; $work = $found.profiles | Where-Object { $_.name -eq "work" }; $first = $found.profiles | Where-Object { $_.name -match "release" }
$rules = @(
  @{ id = "a"; name = "private"; target = @{ type = "private"; app = $found.id }; matchers = @(@{ type = "prefix"; values = @("$b/two") }) },
  @{ id = "b"; name = "work"; target = @{ type = "browser"; browser = $found.id; profile = $work.id }; matchers = @(@{ type = "prefix"; values = @("$b/three", "$b/four") }) },
  @{ id = "c"; name = "release"; target = @{ type = "browser"; browser = $found.id; profile = $first.id }; matchers = @(@{ type = "prefix"; values = @("$b/five") }) })
$settings = @{ schema_version = 1; links = @{ expand = $false }; primary = @{ type = "browser"; browser = $found.id }; rules = $rules } | ConvertTo-Json -Depth 8
[IO.File]::WriteAllText("$env:VIARETO_DATA_DIR\settings.json", $settings)
function Open($what, $page, $wait) { "== $what"; & $cli open "$b/$page"; Start-Sleep $wait; Titles; Lines firefox; Asked }
Open "closed" "one.html?1" 10
Open "it runs" "one.html?2" 4
Open "private" "two.html" 5
Open "the profile release, it runs" "five.html" 5
Open "the profile work" "three.html" 10
Open "the profile work, it runs" "four.html" 5
Open "without a profile" "one.html?3" 5
"== start"; & $cli start; Start-Sleep 4; Titles
Quit
"== where the pages are"
foreach ($p in "$env:LOCALAPPDATA\Packages\$($package.PackageFamilyName)\LocalCache\Roaming\Mozilla\Firefox\Profiles", "$env:APPDATA\Mozilla\Firefox\Profiles") { Get-ChildItem $p -Directory -ErrorAction SilentlyContinue | ForEach-Object { $_.FullName; $file = Join-Path $_.FullName "places.sqlite"; if (Test-Path $file) { Copy-Item $file places.sqlite -Force; Copy-Item "$file-wal" places.sqlite-wal -Force -ErrorAction SilentlyContinue; python -c "import sqlite3; print('  ', [r[0] for r in sqlite3.connect('places.sqlite').execute('select url from moz_places') if '8080' in r[0]])"; Remove-Item places.sqlite* } } }
"== a user without the rights of an administrator"
"@echo off`r`nset VIARETO_DATA_DIR=$env:VIARETO_DATA_DIR`r`nwhoami /groups | findstr /i `"Administrators Mandatory`" > $PWD\user.log 2>&1`r`n`"$cli`" browsers >> $PWD\user.log 2>&1`r`n`"$cli`" open $b/six.html >> $PWD\user.log 2>&1" | Set-Content user.cmd -Encoding ascii
runas /trustlevel:0x20000 "cmd /c $PWD\user.cmd"; Start-Sleep 20; Get-Content user.log; Titles; Asked
Quit
"== beside the ordinary Firefox $(Test-Path $other)"
Start-Process $other -ArgumentList "$b/six.html?other"; Start-Sleep 12; Titles; Open "the packaged one while the other runs" "one.html?4" 10; & $cli browsers
Quit
"== Edge and its web app"
$key = "HKLM:\SOFTWARE\Policies\Microsoft\Edge"; New-Item $key -Force | Out-Null
Set-ItemProperty $key WebAppInstallForceList '[{"url":"http://localhost:8080/app/index.html","default_launch_container":"window","create_desktop_shortcut":false}]'
Set-ItemProperty $key HideFirstRunExperience 1 -Type DWord
$edge = "C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"; $proxy = "C:\Program Files (x86)\Microsoft\Edge\Application\msedge_proxy.exe"
Start-Process $edge -ArgumentList "--no-first-run", "about:blank"; Start-Sleep 30
$menu = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs"; $file = Get-ChildItem $menu -Recurse -Filter "Test Chat*.lnk" | Select-Object -First 1; "  $($file.FullName)"
$id = "mngddbpmggnankblpddpmdlnkjlkeolh"; $page = "$b/app/room7.html"
function Attempt($what, $arguments) { "== $what"; Start-Process $proxy -ArgumentList $arguments; Start-Sleep 5; Get-Process msedge -ErrorAction SilentlyContinue | Where-Object MainWindowTitle | ForEach-Object { "  '$($_.MainWindowTitle)'" }; Asked }
Attempt "app-url is the link" "--profile-directory=Default --app-id=$id --app-url=$page`?a"
Attempt "app-url is the link, with the source" "--profile-directory=Default --app-id=$id --app-url=$page`?b --app-launch-source=4"
Attempt "the switch without app-url" "--profile-directory=Default --app-id=$id --app-launch-url-for-shortcuts-menu-item=$page`?c"
Attempt "the switch, another source" "--profile-directory=Default --app-id=$id --app-launch-url-for-shortcuts-menu-item=$page`?d --app-launch-source=9"
Attempt "app" "--profile-directory=Default --app=$page`?e"
Stop-Process -Id $server.Id
exit 0
