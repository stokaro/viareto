# The storage folder of Slack for Windows, and the edition of the store.
New-Item pics, t -ItemType Directory -Force | Out-Null; $ProgressPreference = "SilentlyContinue"
winget --version
winget install --id 9WZDNCRDK3WP --source msstore --accept-source-agreements --accept-package-agreements --disable-interactivity 2>&1 | Select-Object -Last 6
Get-AppxPackage *slack* | Format-List Name, PackageFamilyName, Version, Architecture
$p = Get-AppxPackage *slack* | Select-Object -First 1
if ($p) {
  $id = (Get-AppxPackageManifest $p).Package.Applications.Application.Id | Select-Object -First 1
  Start-Process "shell:AppsFolder\$($p.PackageFamilyName)!$id"; Start-Sleep 60
  $home1 = "$env:LOCALAPPDATA\Packages\$($p.PackageFamilyName)"
  Get-ChildItem $home1 -Recurse -Force -Directory -Filter storage -ErrorAction SilentlyContinue | Select-Object -ExpandProperty FullName
  Test-Path "$env:APPDATA\Slack"
  Get-Process slack -ErrorAction SilentlyContinue | Select-Object -First 2 -ExpandProperty Path
  Get-ChildItem "$home1\LocalCache\Roaming\Slack\storage" -Force -ErrorAction SilentlyContinue | Format-Table Name, Length
}
exit 0
