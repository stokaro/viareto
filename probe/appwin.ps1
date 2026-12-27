# A page in an app window of every browser that is there, on a disposable machine of GitHub Actions.
New-Item pics -ItemType Directory -Force | Out-Null; cargo build -q -p viareto-cli; cargo build -q -p viareto-system --example open
choco install brave vivaldi opera -y --no-progress 2>&1 | Select-Object -Last 4
foreach ($b in "Microsoft\Edge") { $k = "HKLM:\Software\Policies\$b"; New-Item $k -Force | Out-Null; Set-ItemProperty $k HideFirstRunExperience 1 -Type DWord }
Get-Process WWAHost, CloudExperienceHostBroker, UserOOBEBroker, brave, vivaldi, opera -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
node --version; node probe/appwin.mjs
exit 0
