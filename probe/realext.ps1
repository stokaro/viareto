# The extension with the running application, on a disposable machine of GitHub Actions.
New-Item pics -ItemType Directory -Force | Out-Null; cargo build -q -p viareto -p viareto-cli -p xtask; cargo xtask windows-runtime | Select-Object -Last 1
Get-Process WWAHost, CloudExperienceHostBroker, UserOOBEBroker -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
node --version; node probe/real.mjs
foreach ($k in "Google\Chrome", "Chromium", "Microsoft\Edge", "Mozilla") { $p = "HKCU:\Software\$k\NativeMessagingHosts\com.stokaro.viareto"; "$k -> $((Get-ItemProperty $p -ErrorAction SilentlyContinue).'(default)')" }
Get-Content "$env:LOCALAPPDATA\Viareto\hosts\chromium.json" -ErrorAction SilentlyContinue
exit 0
