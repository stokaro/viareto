# Where each edition of Slack keeps what it knows of its workspaces, without an account.
New-Item pics, t -ItemType Directory -Force | Out-Null; $ProgressPreference = "SilentlyContinue"
function Found($name, $folders) {
  "== $name"
  foreach ($folder in $folders) {
    if (-not (Test-Path $folder)) { "  no $folder"; continue }
    "  $folder"; "    " + ((Get-ChildItem $folder -Force | Select-Object -First 40 -ExpandProperty Name) -join " ")
    Get-ChildItem $folder -Recurse -Force -Filter root-state.json -ErrorAction SilentlyContinue | ForEach-Object {
      "  $($_.FullName) $($_.Length)"
      $v = Get-Content $_.FullName -Raw | ConvertFrom-Json
      "    top: " + (($v.PSObject.Properties.Name | Sort-Object) -join ", ")
      "    workspaces: $($v.workspaces.GetType().Name) $(@($v.workspaces.PSObject.Properties).Count)"
    }
  }
}
(Get-CimInstance Win32_OperatingSystem).Caption
$arch = if ($env:PROCESSOR_ARCHITECTURE -eq "ARM64") { "arm64" } else { "x64" }
Invoke-WebRequest "https://slack.com/ssb/download-win64" -OutFile t\slack.exe; (Get-Item t\slack.exe).Length; (Get-Item t\slack.exe).VersionInfo.ProductVersion
Start-Process t\slack.exe -ArgumentList "/S"; Start-Sleep 60
Get-ChildItem "$env:LOCALAPPDATA\slack" -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Name
$exe = "$env:LOCALAPPDATA\slack\slack.exe"; if ((Test-Path $exe) -and -not (Get-Process slack -ErrorAction SilentlyContinue)) { Start-Process $exe; Start-Sleep 30 }
Found "the installer for one user" @("$env:APPDATA\Slack")
Get-Process slack -ErrorAction SilentlyContinue | Stop-Process -Force
foreach ($url in "https://slack.com/ssb/download-win64-msix", "https://slack.com/ssb/download-win-$arch-msix", "https://slack.com/api/desktop.latestRelease?platform=win64&variant=msix&redirect=true") {
  try { $r = Invoke-WebRequest $url -OutFile t\slack.msix -PassThru; "$url $((Get-Item t\slack.msix).Length) $($r.Headers.'Content-Type')"; if ((Get-Item t\slack.msix).Length -gt 1mb) { break } } catch { "$url $($_.Exception.Message)" }
}
try { Add-AppxPackage t\slack.msix -ErrorAction Stop } catch { "$($_.Exception.Message)".Substring(0, 300) }
Get-AppxPackage *slack* | Format-List Name, PackageFamilyName, Version, Architecture
$p = Get-AppxPackage *slack* | Select-Object -First 1
if ($p) {
  $id = (Get-AppxPackageManifest $p).Package.Applications.Application.Id | Select-Object -First 1
  Start-Process "shell:AppsFolder\$($p.PackageFamilyName)!$id"; Start-Sleep 45
  Found "the package" @("$env:LOCALAPPDATA\Packages\$($p.PackageFamilyName)\LocalCache\Roaming\Slack", "$env:LOCALAPPDATA\Packages\$($p.PackageFamilyName)\LocalState", "$env:APPDATA\Slack")
  Get-ChildItem "$env:LOCALAPPDATA\Packages\$($p.PackageFamilyName)" -Recurse -Force -Filter root-state.json -ErrorAction SilentlyContinue | Select-Object -ExpandProperty FullName
  Get-Process slack -ErrorAction SilentlyContinue | Select-Object -First 2 -ExpandProperty Path
}
try { winget show --id 9WZDNCRDK3WP --source msstore --accept-source-agreements 2>&1 | Select-Object -First 8 } catch { "$_" }
exit 0
