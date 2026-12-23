# The script editor in pictures, and links of services in their real apps.
$ErrorActionPreference = "Continue"
$all = Get-Content probe\pictures.ps1 -Raw
Invoke-Expression $all.Substring(0, $all.IndexOf("cargo build -q"))
cargo build -q -p viareto -p viareto-cli 2>&1 | ForEach-Object { "$_" }
$program = (Resolve-Path target\debug\viareto.exe).Path; $cli = (Resolve-Path target\debug\viareto-cli.exe).Path
$utf8 = New-Object System.Text.UTF8Encoding $false
$theme = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"
"== rights"
(New-Object -ComObject Shell.Application).MinimizeAll()
$env:VIARETO_DATA_DIR = "$PWD\demo"; New-Item demo -ItemType Directory -Force | Out-Null
[IO.File]::WriteAllText("$PWD\demo\memory.json", '{"welcomed":true}', $utf8)
[IO.File]::WriteAllText("$PWD\demo\settings.json", @'
{"schema_version":1,"primary":{"type":"prompt"},"links":{"expand":false,"run_script":true,"script":"// Read the wiki on the mirror.\nif ($.url.hostname === 'wiki.example') {\n  $.url.hostname = 'mirror.example'\n  console.log('moved', $.url.pathname)\n}\n"}}
'@, $utf8)
foreach ($look in "light", "dark") {
  $light = [int]($look -eq "light"); Set-ItemProperty $theme AppsUseLightTheme $light; Set-ItemProperty $theme SystemUsesLightTheme $light
  $none = [IntPtr]::Zero; [void][Win]::SendMessageTimeout([IntPtr]0xFFFF, 0x1A, [IntPtr]::Zero, 'ImmersiveColorSet', 2, 2000, [ref]$none); Start-Sleep 2
  $app = Start-Process $program -PassThru -RedirectStandardError "$PWD\pics\said-$look.txt"
  $window = Wait-Window $app.Id "*Settings*"; Press-Key $window "links"; Start-Sleep 1; Press-Key $window "script"; Start-Sleep 3
  $editor = Windows-Of $app.Id | Where-Object { $_.Current.Name -like "*Script*" } | Select-Object -First 1
  if (-not $editor) { Press-Key $window "edit-script"; Start-Sleep 3; $editor = Windows-Of $app.Id | Where-Object { $_.Current.Name -like "*Script*" } | Select-Object -First 1 }
  "  windows: $((Windows-Of $app.Id | ForEach-Object { "'$($_.Current.Name)'" }) -join ', ')"
  if ($editor) { $field = Find $editor $A::AutomationIdProperty "test-link"
    $field.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue("https://wiki.example/start"); Start-Sleep 1
    Press-Key $editor "run"; Start-Sleep 2; Shoot-Window $editor "script-$look" }
  Stop-Process -Id $app.Id -Force; Get-Content "pics\said-$look.txt" }
"== apps"
[IO.File]::WriteAllText("$PWD\demo\settings.json", '{"schema_version":1,"links":{"expand":false}}', $utf8)
foreach ($id in "Zoom.Zoom", "SlackTechnologies.Slack", "Discord.Discord", "Telegram.TelegramDesktop", "Microsoft.Teams") {
  $job = Start-Job { param($id) winget install --id $id -e --silent --accept-package-agreements --accept-source-agreements --disable-interactivity 2>&1 | Select-Object -Last 2 } -ArgumentList $id
  if (Wait-Job $job -Timeout 300) { "  $id`: $((Receive-Job $job) -join ' ')" } else { "  $id`: too slow"; Stop-Job $job } }
Start-Sleep 5; Get-Process zoom*, slack*, discord*, telegram*, ms-teams* -ErrorAction SilentlyContinue | Stop-Process -Force
$n = 0
foreach ($case in @("zoom*", "https://zoom.us/j/12345?pwd=abc"), @("slack*", "https://app.slack.com/client/T00000000/C00000000"), @("discord*", "https://discord.com/invite/discord-testers"), @("telegram*", "https://t.me/telegram"), @("ms-teams*", "https://teams.microsoft.com/l/chat/0/0?users=someone@example.com"), @("WinStore*", "https://apps.microsoft.com/detail/9wzdncrfj3tj")) { $n++
  "-- $($case[0]) $($case[1])"; & $cli route $case[1]; & $cli open $case[1] 2>&1 | ForEach-Object { "$_" }; Start-Sleep 20
  $running = Get-CimInstance Win32_Process | Where-Object { $_.Name -like "$($case[0].TrimEnd('*'))*" }
  $running | ForEach-Object { $_.CommandLine } | Where-Object { $_ -match '[a-z-]+:/' } | Select-Object -Unique -First 3 | ForEach-Object { "    started with: $($_.Substring(0, [Math]::Min(220, $_.Length)))" }
  Get-Process | Where-Object MainWindowTitle | ForEach-Object { "    window: $($_.ProcessName) '$($_.MainWindowTitle)'" }
  Shoot "app-$n" 0 0 $screen.Width $screen.Height
  Get-Process $case[0] -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 3 }
exit 0
