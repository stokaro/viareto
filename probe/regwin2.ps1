# Installs browsers one after another, starts each, and says the name of its registration, its version and where it keeps its profiles.
New-Item pics, t -ItemType Directory -Force | Out-Null; $ProgressPreference = "SilentlyContinue"; (Get-CimInstance Win32_OperatingSystem).Caption
function Names { foreach ($r in "HKLM:\SOFTWARE\Clients\StartMenuInternet", "HKLM:\SOFTWARE\WOW6432Node\Clients\StartMenuInternet", "HKCU:\SOFTWARE\Clients\StartMenuInternet") { Get-ChildItem $r -ErrorAction SilentlyContinue | ForEach-Object { $p = (Get-ItemProperty "$($_.PSPath)\shell\open\command" -ErrorAction SilentlyContinue)."(default)"; "$($r.Substring(0, 4)) $($_.PSChildName)|$p" } } }
function Lists { foreach ($r in $env:LOCALAPPDATA, $env:APPDATA) { cmd /c "dir /s /b /a `"$r\Local State`" `"$r\profiles.ini`" 2>nul" } }
function Packages { Get-AppxPackage | ForEach-Object PackageFamilyName }
foreach ($id in $env:IDS.Split(" ")) {
  $n0 = @(Names); $p0 = @(Packages); $l0 = @(Lists)
  $out = winget install --id $id --exact --source winget --accept-source-agreements --accept-package-agreements --disable-interactivity --silent 2>&1 | Out-String
  if ($LASTEXITCODE -ne 0) { "$id | not installed: $(($out -split "`n" | Where-Object { $_ -match '\w{4}' } | Select-Object -Last 1).Trim())"; continue }
  $version = ""; if ($out -match "Version (\S+)") { $version = $Matches[1] }
  Start-Sleep 5; $new = @(Names | Where-Object { $_ -notin $n0 }); $pack = @(Packages | Where-Object { $_ -notin $p0 })
  if (-not $version) { $version = (winget list --id $id --exact --disable-interactivity 2>$null | Select-Object -Last 1) -replace '\s+', ' ' }
  $l1 = @(Lists | Where-Object { $_ -notin $l0 -and $_ -notmatch 'Mozilla' })
  if (-not $l1 -and $new) {
    $exe = ($new[0] -split "\|", 2)[1]; if ($exe -match '^"([^"]+)"') { $exe = $Matches[1] }
    if (Test-Path $exe) { Start-Process $exe -ArgumentList "about:blank"; for ($i = 0; $i -lt 30; $i++) { Start-Sleep 2; $l1 = @(Lists | Where-Object { $_ -notin $l0 -and $_ -notmatch 'Mozilla' }); if ($l1) { break } } }
  }
  "$id | $($new -join '; ') | $($pack -join '; ') | $version | $(($l1 | ForEach-Object { $_.Replace($env:LOCALAPPDATA, '%LOCALAPPDATA%').Replace($env:APPDATA, '%APPDATA%') }) -join '; ')"
  if ($new) { $dir = Split-Path (($new[0] -split "\|", 2)[1] -replace '^"([^"]+)".*', '$1') -ErrorAction SilentlyContinue; Get-Process | Where-Object { $dir -and $_.Path -and $_.Path.StartsWith($dir) } | Stop-Process -Force -ErrorAction SilentlyContinue }
}
$n0 = @(Names); $l0 = @(Lists)
Invoke-WebRequest "https://go.microsoft.com/fwlink/?linkid=2084706&Channel=Canary&language=en" -OutFile t\canary.exe; Start-Process t\canary.exe; for ($i = 0; $i -lt 40; $i++) { Start-Sleep 5; $new = @(Names | Where-Object { $_ -notin $n0 }); $l1 = @(Lists | Where-Object { $_ -notin $l0 }); if ($new -and $l1) { break } }
"Edge Canary | $($new -join '; ') | | | $($l1 -join '; ')"
exit 0
