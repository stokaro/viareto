# The files that the other routers write themselves, read by viareto-cli import. On a disposable machine of GitHub Actions.
New-Item pics, t -ItemType Directory -Force | Out-Null; $ProgressPreference = "SilentlyContinue"; cargo build -q -p viareto-cli; $V = "$PWD\target\debug\viareto-cli.exe"; $env:VIARETO_DATA_DIR = "$PWD\t\data"
& $V browsers | Select-Object -First 12
gh release download -R mortenn/BrowserPicker -p "*ortable.zip" -D t\bp; Get-ChildItem t\bp | ForEach-Object Name; Expand-Archive (Get-ChildItem t\bp\*.zip | Select-Object -First 1).FullName t\bpx
gh release download -R mortenn/BrowserPicker -p "BrowserPicker.msi" -D t\bp; $m = Get-ChildItem t\bp\BrowserPicker.msi -ErrorAction SilentlyContinue; if ($m) { Start-Process msiexec -ArgumentList "/i `"$($m.FullName)`" /qn" -Wait; "msi installed" }
$exe = @(Get-ChildItem "$env:ProgramFiles\BrowserPicker", "${env:ProgramFiles(x86)}\BrowserPicker", t\bpx -Recurse -Filter BrowserPicker.exe -ErrorAction SilentlyContinue | ForEach-Object FullName); $exe
foreach ($e in $exe) { $p = Start-Process $e -PassThru; Start-Sleep 20; $p | Stop-Process -Force -ErrorAction SilentlyContinue }
$f = "$env:LOCALAPPDATA\BrowserPicker\settings.json"; if (-not (Test-Path $f)) { $own = Get-ChildItem t\bpx -Recurse -Filter settings.json | Select-Object -First 1; "the portable one: $($own.FullName)"; if ($own) { New-Item (Split-Path $f) -ItemType Directory -Force | Out-Null; Copy-Item $own.FullName $f } }
"== Browser Picker"; Get-Content $f -Raw -ErrorAction SilentlyContinue | ForEach-Object { $_.Substring(0, [Math]::Min(2600, $_.Length)) }
& $V import --from browser-picker --dry-run; "exit $LASTEXITCODE"
$d = Get-Content $f -Raw | ConvertFrom-Json; $names = @($d.BrowserList | ForEach-Object Id); "ids: $($names -join '; ')"
$d.Defaults = @([pscustomobject]@{ Type = "Hostname"; Pattern = "example.com"; Browser = ($names | Where-Object { $_ -match "Edge" } | Select-Object -First 1) }, [pscustomobject]@{ Type = "Prefix"; Pattern = "https://example.com/team/"; Browser = ($names | Where-Object { $_ -match "Firefox" } | Select-Object -First 1); PrivateMode = $true }, [pscustomobject]@{ Type = "Default"; Pattern = ""; Browser = ($names | Where-Object { $_ -match "Chrome" } | Select-Object -First 1) })
$d | ConvertTo-Json -Depth 9 | Set-Content $f -Encoding utf8
& $V import --from browser-picker --primary --list; "exit $LASTEXITCODE"
foreach ($l in "https://b.example.com/", "https://example.com/team/x", "https://example.net/") { & $V route $l }
gh release download -R Browsers-software/browsers -p "*windows*x64*" -D t\br; Get-ChildItem t\br | ForEach-Object Name
$z = Get-ChildItem t\br | Where-Object Name -notmatch "sha" | Select-Object -First 1; if ($z.Extension -eq ".zip") { Expand-Archive $z.FullName t\brx } else { Start-Process $z.FullName -ArgumentList "/VERYSILENT /SUPPRESSMSGBOXES" -Wait }
$b = Get-ChildItem t\brx, "$env:LOCALAPPDATA\Programs", "$env:ProgramFiles" -Recurse -Filter browsers.exe -ErrorAction SilentlyContinue | Select-Object -First 1; "$($b.FullName)"
if ($b) { $p = Start-Process $b.FullName -ArgumentList "https://example.com/" -PassThru; Start-Sleep 20; $p | Stop-Process -Force -ErrorAction SilentlyContinue }
"== Browsers"; Get-ChildItem "$env:LOCALAPPDATA\software.Browsers" -Recurse -Depth 2 -ErrorAction SilentlyContinue | ForEach-Object FullName; Get-Content "$env:LOCALAPPDATA\software.Browsers\config\config.json" -ErrorAction SilentlyContinue | Out-String | ForEach-Object { $_.Substring(0, [Math]::Min(1500, $_.Length)) }
& $V import --from browsers --dry-run; "exit $LASTEXITCODE"
exit 0
