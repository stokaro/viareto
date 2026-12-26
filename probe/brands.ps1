# The extension in the browsers of several makers, on a disposable machine of GitHub Actions.
New-Item pics -ItemType Directory -Force | Out-Null; cargo xtask windows-runtime | Select-Object -Last 1; cargo build -q -p viareto -p viareto-cli
choco install brave vivaldi -y --no-progress 2>&1 | Select-Object -Last 4
foreach ($b in "Google\Chrome", "Microsoft\Edge", "BraveSoftware\Brave", "Vivaldi") { $k = "HKLM:\Software\Policies\$b"; New-Item $k -Force | Out-Null; Set-ItemProperty $k HideFirstRunExperience 1 -Type DWord }
Get-Process WWAHost, CloudExperienceHostBroker, UserOOBEBroker, brave, vivaldi -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Get-ChildItem "$env:LOCALAPPDATA\Vivaldi\Application", "C:\Program Files\Vivaldi\Application", "C:\Program Files\BraveSoftware\Brave-Browser\Application" -Filter *.exe -ErrorAction SilentlyContinue | ForEach-Object { $_.FullName }
node --version; node probe/brands.mjs
exit 0
