# Containers of Firefox with the package of the extension, on a disposable machine of GitHub Actions.
New-Item pics, esr -ItemType Directory -Force | Out-Null; cargo xtask windows-runtime | Select-Object -Last 1; cargo build -q -p viareto -p viareto-cli; cargo xtask extension | Select-Object -Last 1
Get-Process WWAHost, CloudExperienceHostBroker, UserOOBEBroker -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
curl.exe -fsSL -o esr/f.exe "https://download.mozilla.org/?product=firefox-esr-latest-ssl&os=win64&lang=en-US"; Start-Process (Resolve-Path esr/f.exe) -ArgumentList "/S", "/InstallDirectoryPath=C:\FirefoxESR" -Wait
(Get-Item C:\FirefoxESR\firefox.exe).VersionInfo.ProductVersion
node --version; node probe/box.mjs C:\FirefoxESR\firefox.exe
exit 0
