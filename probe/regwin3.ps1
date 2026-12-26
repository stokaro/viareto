# Installs browsers one after another, starts each, and says the name of its registration, its version and where it keeps its profiles.
New-Item pics, t -ItemType Directory -Force | Out-Null; $ProgressPreference = "SilentlyContinue"; (Get-CimInstance Win32_OperatingSystem).Caption
function Names { foreach ($r in "HKLM:\SOFTWARE\Clients\StartMenuInternet", "HKLM:\SOFTWARE\WOW6432Node\Clients\StartMenuInternet", "HKCU:\SOFTWARE\Clients\StartMenuInternet") { Get-ChildItem $r -ErrorAction SilentlyContinue | ForEach-Object { $p = (Get-ItemProperty "$($_.PSPath)\shell\open\command" -ErrorAction SilentlyContinue)."(default)"; "$($r.Substring(0, 4)) $($_.PSChildName)|$p" } } }
function Lists { foreach ($r in $env:LOCALAPPDATA, $env:APPDATA) { cmd /c "dir /s /b /a `"$r\Local State`" `"$r\profiles.ini`" 2>nul" } }
function Packages { Get-AppxPackage | ForEach-Object PackageFamilyName }
foreach ($p in "firefox-nightly-latest-ssl", "firefox-beta-latest-ssl", "firefox-nightly-msix-latest-ssl", "firefox-devedition-msix-latest-ssl", "firefox-beta-msix-latest-ssl", "firefox-msix-latest-ssl") {
  $n0 = @(Names); $p0 = @(Packages); $l0 = @(Lists); $lang = if ($p -match "msix") { "multi" } else { "en-US" }; $file = if ($p -match "msix") { "t\$p.msix" } else { "t\$p.exe" }
  try { Invoke-WebRequest "https://download.mozilla.org/?product=$p&os=win64&lang=$lang" -OutFile $file } catch { "$p | not there: $($_.Exception.Message)"; continue }
  if ($p -match "msix") { try { Add-AppxPackage $file -ErrorAction Stop } catch { "$p | not installed: $("$($_.Exception.Message)".Substring(0, 160))"; continue } } else { Start-Process $file -ArgumentList "/S" -Wait }
  Start-Sleep 3; $new = @(Names | Where-Object { $_ -notin $n0 }); $pack = @(Packages | Where-Object { $_ -notin $p0 }); $caps = @(Get-Item "HKCU:\SOFTWARE\RegisteredApplications" -ErrorAction SilentlyContinue | ForEach-Object { $_.Property } | Where-Object { $_ -match "Firefox|Mozilla" })
  $app = if ($pack) { $m = Get-AppxPackage | Where-Object PackageFamilyName -eq $pack[0]; $id = (Get-AppxPackageManifest $m).Package.Applications.Application.Id | Select-Object -First 1; Start-Process "shell:AppsFolder\$($pack[0])!$id"; "$($pack[0])!$id" }
  for ($i = 0; $i -lt 10; $i++) { Start-Sleep 2; $l1 = @(Lists | Where-Object { $_ -notin $l0 }); if ($l1) { break } }
  if ($pack) { $l1 += @(cmd /c "dir /s /b /a `"$env:LOCALAPPDATA\Packages\$($pack[0])\profiles.ini`" 2>nul") }
  "$p | $($new -join '; ') | $app | | $(($l1 | ForEach-Object { $_.Replace($env:LOCALAPPDATA, '%LOCALAPPDATA%').Replace($env:APPDATA, '%APPDATA%') }) -join '; ')"; Get-Process firefox -ErrorAction SilentlyContinue | Stop-Process -Force
}
exit 0
