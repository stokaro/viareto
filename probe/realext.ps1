# The extension with the running application, on a disposable machine of GitHub Actions.
New-Item pics -ItemType Directory -Force | Out-Null; cargo xtask windows-runtime | Select-Object -Last 1; cargo build -q -p viareto -p viareto-cli
foreach ($b in "Google\Chrome", "Microsoft\Edge") { $k = "HKLM:\Software\Policies\$b"; New-Item $k -Force | Out-Null; Set-ItemProperty $k HideFirstRunExperience 1 -Type DWord }
Get-Process WWAHost, CloudExperienceHostBroker, UserOOBEBroker -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
node --version; node probe/real.mjs
foreach ($k in "Google\Chrome", "Chromium", "Microsoft\Edge", "Mozilla") { $p = "HKCU:\Software\$k\NativeMessagingHosts\com.stokaro.viareto"; "$k -> $((Get-ItemProperty $p -ErrorAction SilentlyContinue).'(default)')" }
Get-Content "$env:LOCALAPPDATA\Viareto\hosts\chromium.json" -ErrorAction SilentlyContinue
exit 0
