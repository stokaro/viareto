# Viareto with a made-up list of workspaces in each edition of Slack for Windows.
New-Item pics, t, t\data -ItemType Directory -Force | Out-Null; $ProgressPreference = "SilentlyContinue"
$state = \'{"settings":{"token":"SECRET"},"workspaces":{"T06AGC46Q":{"domain":"acme","id":"T06AGC46Q","name":"Acme Inc.","order":0,"token":"SECRET"},"E1":{"domain":"acme-org","id":"E1","name":"Org"}}}'
cargo build -q -p viareto-cli; $cli = "target\debug\viareto-cli.exe"; $env:VIARETO_DATA_DIR = "$PWD\t\data"; [IO.File]::WriteAllText("$PWD\t\data\settings.json", '{"schema_version":2,"links":{"expand":false}}')
function Ask { foreach ($l in "https://acme.slack.com/archives/C07345NC8/p1794187000000100?thread_ts=1794186944.520669&cid=C07345NC8", "https://stranger.slack.com/archives/C07345NC8") { & $cli route --offline $l 2>&1 | Select-Object -Last 3 | ForEach-Object { "    $_" } }; & $cli doctor 2>$null | Select-String -Context 0, 2 workspaces | ForEach-Object { "    $_" } }
function Put($folder) { New-Item "$folder\storage" -ItemType Directory -Force | Out-Null; [IO.File]::WriteAllText("$folder\storage\root-state.json", $state) }
Invoke-WebRequest "https://slack.com/ssb/download-win64" -OutFile t\slack.exe; Start-Process t\slack.exe -ArgumentList "/S"; Start-Sleep 60
Get-Process slack -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 3
"== the installer for one user"; Ask; Put "$env:APPDATA\Slack"; Ask
Remove-Item "$env:APPDATA\Slack\storage\root-state.json"
if (Get-Command winget -ErrorAction SilentlyContinue) {
  winget install --id 9WZDNCRDK3WP --source msstore --accept-source-agreements --accept-package-agreements --disable-interactivity 2>&1 | Select-Object -Last 1
  $p = Get-AppxPackage *slack* | Select-Object -First 1
  if ($p) { "== the store"; Put "$env:LOCALAPPDATA\Packages\$($p.PackageFamilyName)\LocalCache\Roaming\Slack"; Ask }
}
exit 0
