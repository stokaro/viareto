# A rule that runs a program: in the editor, and with real scripts.
$ErrorActionPreference = "Continue"
$all = Get-Content probe\pictures.ps1 -Raw
Invoke-Expression $all.Substring(0, $all.IndexOf("cargo build -q"))
New-Item demo, "my scripts" -ItemType Directory -Force | Out-Null
cargo test -q -p viareto-system --lib automation 2>&1 | ForEach-Object { "$_" }
cargo test -q -p viareto-cli --test opening 2>&1 | ForEach-Object { "$_" }
cargo build -q -p viareto -p viareto-cli 2>&1 | ForEach-Object { "$_" }
$program = (Resolve-Path target\debug\viareto.exe).Path; $cli = (Resolve-Path target\debug\viareto-cli.exe).Path
$demo = (Resolve-Path demo).Path; $scripts = (Resolve-Path "my scripts").Path; $env:VIARETO_DATA_DIR = $demo; $utf8 = New-Object System.Text.UTF8Encoding $false
[IO.File]::WriteAllText("$scripts\save link.ps1", @'
Add-Type -Namespace N -Name C -MemberDefinition '[DllImport("kernel32.dll")] public static extern System.IntPtr GetConsoleWindow(); [DllImport("user32.dll")] public static extern bool IsWindowVisible(System.IntPtr w);'
$context = Get-Content -Raw -Encoding UTF8 -LiteralPath $args[0] | ConvertFrom-Json
$w = [N.C]::GetConsoleWindow()
Add-Content -Encoding UTF8 -LiteralPath "$PSScriptRoot\links.txt" -Value "$($context.link) | rule $($context.rule.name) | console $w visible $([N.C]::IsWindowVisible($w)) | in $PWD"
'@, $utf8)
[IO.File]::WriteAllText("$scripts\save link.cmd", "@echo off`r`n>>`"%~dp0links.txt`" echo cmd got %*`r`ncopy /y `"%~1`" `"%~dp0copy.json`" >nul`r`n", $utf8)
[IO.File]::WriteAllText("$scripts\fail.cmd", "@echo off`r`necho The list is full. 1>&2`r`nexit /b 7`r`n", $utf8)
function Rule($run, $arguments) { $t = @{ schema_version = 1; links = @{ expand = $false }; history = @{ keep = $true }; rules = @(@{ id = "a"; name = "Save"; matchers = @(@{ type = "domain"; values = @("save.example") }); target = @{ type = "automation"; run = $run; arguments = $arguments; confirmed = $true } }) }
  [IO.File]::WriteAllText("$demo\settings.json", ($t | ConvertTo-Json -Depth 8), $utf8) }
$link = 'https://save.example/$(calc)?a=1&calc&b=%PATH%&c=^|`id`'
"== PowerShell"; Rule "powershell.exe" @("-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "$scripts\save link.ps1", "{context}"); & $cli open $link 2>&1 | ForEach-Object { "$_" }; "exit $LASTEXITCODE"
"== a batch file"; Rule "$scripts\save link.cmd" @("{context}"); & $cli open $link 2>&1 | ForEach-Object { "$_" }; "exit $LASTEXITCODE"; Get-Content "$scripts\copy.json"
"== the file"; Get-Content "$scripts\links.txt"
"== it fails"; Rule "$scripts\fail.cmd" @("{context}"); & $cli open 'https://save.example/three' --json 2>&1 | ForEach-Object { "$_" }; "exit $LASTEXITCODE"
"== it is not there"; Rule "C:\no\such.exe" @("{context}"); & $cli open 'https://save.example/four' 2>&1 | ForEach-Object { "$_" }; "exit $LASTEXITCODE"
"left: $((Get-ChildItem $env:TEMP -Filter 'viareto-*.json').Count)"; icacls $env:TEMP
Start-Sleep 5; Get-Process msedge, chrome, firefox -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2
"== the editor"
[IO.File]::WriteAllText("$demo\memory.json", '{"welcomed":true}', $utf8)
foreach ($look in "light", "dark") {
  $value = [int]($look -eq "light"); foreach ($n in "AppsUseLightTheme", "SystemUsesLightTheme") { Set-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize $n $value -Type DWord }
  [IO.File]::WriteAllText("$demo\settings.json", '{"schema_version":1,"links":{"expand":false},"rules":[{"id":"a","name":"Save for later","enabled":false,"matchers":[{"type":"contains","values":["/articles/"]}],"target":{"type":"automation","run":"powershell.exe","arguments":["-NoProfile","-File","C:\\Scripts\\save-link.ps1","{context}"],"confirmed":false}}]}', $utf8)
  (New-Object -ComObject Shell.Application).MinimizeAll()
  $app = Start-Process $program -PassThru -RedirectStandardError "$PWD\pics\said.txt"
  $window = Wait-Window $app.Id "*Settings*"; Press-Key $window "rules"; Start-Sleep 1
  $Item = New-Object System.Windows.Automation.PropertyCondition $A::ControlTypeProperty, ([System.Windows.Automation.ControlType]::ListItem)
  $list = Find $window $A::AutomationIdProperty "rule-list"; $row = $list.FindFirst($Scope::Descendants, $Item); if ($row) { Use $row }; Start-Sleep 1; Shoot-Window $window "list-$look"
  Press-Key $window "rule-edit"; Start-Sleep 2
  $editor = Windows-Of $app.Id | Where-Object { $_.Current.Name -like "*Rule*" } | Select-Object -First 1
  Shoot-Window $editor "editor-$look"
  if ($look -eq "dark") {
    $allow = Find $editor $A::AutomationIdProperty "allow-automation"; $allow.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Toggle(); Start-Sleep 1
    Press-Key $editor "save"; Start-Sleep 2; "saved:"; Get-Content "$demo\settings.json"
  }
  Stop-Process -Id $app.Id -Force; Start-Sleep 2; Get-Content pics\said.txt }
