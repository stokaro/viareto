# What the screen reader NVDA says in the windows of Viareto.
$ErrorActionPreference = "Continue"
$all = Get-Content probe\pictures.ps1 -Raw
Invoke-Expression $all.Substring(0, $all.IndexOf("cargo build -q"))
cargo build -q -p viareto -p viareto-cli 2>&1 | ForEach-Object { "$_" }
$program = (Resolve-Path target\debug\viareto.exe).Path; $cli = (Resolve-Path target\debug\viareto-cli.exe).Path
$utf8 = New-Object System.Text.UTF8Encoding $false
"== rights"
winget install --id NVAccess.NVDA -e --silent --accept-package-agreements --accept-source-agreements --disable-interactivity 2>&1 | Select-Object -Last 1
$nvda = @("$env:ProgramFiles\NVDA\nvda.exe", "${env:ProgramFiles(x86)}\NVDA\nvda.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1; "  $nvda $((Get-Item $nvda).VersionInfo.ProductVersion)"
Get-Process nvda* -ErrorAction SilentlyContinue | Stop-Process -Force
New-Item nv, demo -ItemType Directory -Force | Out-Null
[IO.File]::WriteAllText("$PWD\nv\nvda.ini", "schemaVersion = 13`r`n[general]`r`n`tshowWelcomeDialogAtStartup = False`r`n[speech]`r`n`tsynth = silence`r`n[update]`r`n`tautoCheck = False`r`n`tstartupNotification = False`r`n`tallowUsageStats = False`r`n`taskedAllowUsageStats = True`r`n[braille]`r`n`tdisplay = noBraille`r`n", $utf8)
$log = "$PWD\pics\nvda.log"
$env:VIARETO_DATA_DIR = "$PWD\demo"
[IO.File]::WriteAllText("$PWD\demo\memory.json", '{"welcomed":true}', $utf8)
$now = [DateTimeOffset]::Now.ToUnixTimeMilliseconds()
$edge = ((& $cli browsers --json | Out-String) | ConvertFrom-Json).browsers | Where-Object { $_.id -match 'Edge' } | Select-Object -First 1
[IO.File]::WriteAllText("$PWD\demo\settings.json", (@{ schema_version = 1; primary = @{ type = "prompt" }; shortcuts = @{ menu = @{ modifiers = @("control", "alt"); key = "KeyM" } }; links = @{ expand = $false }; history = @{ keep = $true }; rules = @(@{ id = "a"; name = "Work"; target = @{ type = "browser"; browser = $edge.id }; matchers = @(@{ type = "domain"; values = @("example.com") }) }, @{ id = "b"; name = "Ask for videos"; target = @{ type = "prompt" }; matchers = @(@{ type = "domain"; values = @("video.example") }) }) } | ConvertTo-Json -Depth 9), $utf8)
[IO.File]::WriteAllText("$PWD\demo\history.json", (@{ links = @(@{ id = 2; opened = $now - 60000; link = "https://news.example/today"; target = @{ type = "browser"; browser = $edge.id }; name = "Microsoft Edge" }, @{ id = 1; opened = $now - 90000000; link = "https://docs.example/start"; target = @{ type = "browser"; browser = $edge.id }; name = "Microsoft Edge" }) } | ConvertTo-Json -Depth 9), $utf8)
$app = Start-Process $program -ArgumentList "--resident" -PassThru -RedirectStandardError "$PWD\pics\said.txt"; Start-Sleep 6
Start-Process $nvda -ArgumentList "--minimal --config-path=`"$PWD\nv`" --log-file=`"$log`" --log-level=12"; Start-Sleep 12
function Lines { try { $stream = [IO.File]::Open($log, 'Open', 'Read', 'ReadWrite'); $reader = New-Object IO.StreamReader $stream; $text = $reader.ReadToEnd(); $reader.Close(); $text -split "`r?`n" } catch { @() } }
$script:seen = (Lines).Count; "  the log has $($script:seen) lines"
function Said($what) { $now = Lines; "-- $what"; for ($i = $script:seen; $i -lt $now.Count; $i++) { if ($now[$i] -match '^Speaking (.*)$') { "    " + ($Matches[1] -replace "LangChangeCommand \([^)]*\),? ?|CancellableSpeech \([^)]*\),? ?|EndUtteranceCommand\(\),? ?", '') } }; $script:seen = $now.Count }
function Press($key, $wait = 1300) { [System.Windows.Forms.SendKeys]::SendWait($key); Start-Sleep -Milliseconds $wait }
function Tour($name, $key, $count) { Said "$name opens"; foreach ($i in 1..$count) { Press $key }; Said "$name, $count times $key" }
Start-Process $program -ArgumentList "--open-link https://news.example/today"; Start-Sleep 4; Tour "the picker" "{RIGHT}" 3; Press "{ESC}"; Said "Escape"
Start-Process $program -ArgumentList "--open-link"; Start-Sleep 5; Tour "the settings" "{TAB}" 7
$window = Wait-Window $app.Id "Settings*"; Press-Key $window "rules"; Start-Sleep 2; Tour "the page Rules" "{TAB}" 8
foreach ($name in "History", "Log") {
  Press "{ESC}"; Hold @(0x11, 0x12, 0x4D); Start-Sleep -Milliseconds 1200; Said "the menu opens"
  $menu = Find $A::RootElement $A::NameProperty $name; if ($menu) { $menu.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke() }; Start-Sleep 2
  if ($name -eq "Log") { Start-Process $program -ArgumentList "--open-link https://video.example/watch?utm_source=mail"; Start-Sleep 3; Press "{ESC}"; $w = Wait-Window $app.Id "Log*"; if ($w) { [void][Win]::SetForegroundWindow([IntPtr]$w.Current.NativeWindowHandle) }; Start-Sleep 1 }
  Tour "the window $name" "{TAB}" 5; Press "{DOWN}"; Press "{DOWN}"; Said "$name, twice down"; Tour "$name again" "{TAB}" 4
}
Stop-Process -Id $app.Id -Force
$env:VIARETO_DATA_DIR = "$PWD\fresh"; New-Item fresh -ItemType Directory -Force | Out-Null
$app = Start-Process $program -PassThru; Start-Sleep 8; Tour "the welcome window" "{TAB}" 8; Stop-Process -Id $app.Id -Force
Get-Process nvda* | Stop-Process -Force; Get-Content pics\said.txt
exit 0
