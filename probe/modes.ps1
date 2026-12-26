# Modes, their schedule, a browser for a while and focus sessions, on a disposable Windows.
$ErrorActionPreference = "Continue"
$title = Get-Content probe\title.ps1 -Raw
Invoke-Expression $title.Substring(0, $title.IndexOf('New-Item -ItemType Directory -Force C:\trial'))
New-Item -ItemType Directory -Force C:\trial | Out-Null; $got = "C:\trial\got.txt"; [IO.File]::WriteAllText($got, "", $utf8)
"== focus sessions of this Windows"; "  $([Environment]::OSVersion.Version)"
try { $class = [Windows.UI.Shell.FocusSessionManager, Windows.UI.Shell, ContentType = WindowsRuntime]; "  supported: $($class::IsSupported())"; $manager = $class::GetDefault(); "  active: $($manager.IsFocusActive)" } catch { "  no class: $($_.Exception.Message)"; $manager = $null }
Get-AppxPackage Microsoft.WindowsAlarms | ForEach-Object { "  clock: $($_.Name) $($_.Version)" }
foreach ($n in "one", "two", "three") {
  Add-Type -OutputType WindowsApplication -OutputAssembly "C:\trial\$n.exe" -TypeDefinition ('public class P { public static void Main(string[] a) { using (var m = new System.Threading.Mutex(false, "Trial")) { m.WaitOne(); System.IO.File.AppendAllText(@"C:\trial\got.txt", "' + $n + ' " + string.Join(" ", a) + "\r\n"); m.ReleaseMutex(); } } }')
  $key = "HKCU:\Software\Clients\StartMenuInternet\Test $n"; New-Item "$key\shell\open\command" -Force | Out-Null; Set-Item $key "Test $n"; Set-Item "$key\shell\open\command" "`"C:\trial\$n.exe`""
}
New-Item -ItemType Directory -Force $data | Out-Null; [IO.File]::WriteAllText("$data\memory.json", '{"welcomed":true}', $utf8)
function Got { @(Get-Content $got) }
function New-Got($g) { $watch = [Diagnostics.Stopwatch]::StartNew(); while ($watch.Elapsed.TotalSeconds -lt 12 -and (Got).Count -le $g) { Start-Sleep -Milliseconds 50 }; Got | Select-Object -Skip $g | ForEach-Object { "    $_" } }
function B($id) { '{"type":"browser","browser":"' + $id + '"}' }
"== installed"; $p = Start-Process msiexec -ArgumentList "/i `"$msi`" /qn" -PassThru; Wait-End $p a; Quit; $cli = "$folder\viareto-cli.exe"
$soon = (Get-Date).AddMinutes(4); $then = $soon.AddMinutes(2); "  now $(Get-Date -Format HH:mm:ss), the schedule of Home: $($soon.ToString('HH:mm')) to $($then.ToString('HH:mm'))"
$days = '["monday","tuesday","wednesday","thursday","friday","saturday","sunday"]'
Settings ('{"schema_version":2,"primary":' + (B "Test one") + ',"links":{"expand":false},"history":{"keep":true},"modes":[' +
  '{"id":"w","name":"Work","primary":' + (B "Test two") + ',"focus_session":true},' +
  '{"id":"h","name":"Home","primary":' + (B "Test three") + ',"schedule":[{"days":' + $days + ',"from":"' + $soon.ToString('HH:mm') + '","to":"' + $then.ToString('HH:mm') + '"}]}],' +
  '"rules":[{"id":"r","name":"Only at work","modes":["w"],"matchers":[{"type":"domain","values":["rule.example"]}],"target":' + (B "Test three") + '}]}')
& $cli mode list | ForEach-Object { "  $_" }
$err = "$PWD\pics\stderr.txt"; $app = Start-Process "$folder\viareto.exe" -ArgumentList "--resident" -PassThru -RedirectStandardError $err; Start-Sleep 5
$script:n = 0
function Send($want, $url = "https://a.example/") { $g = (Got).Count; $script:n++; "  want ${want}:"; Start-Process "$folder\viareto.exe" -ArgumentList "$url$($script:n)"; New-Got $g }
function Mode { & $cli mode | ForEach-Object { "    $_" } }
"== the default mode"; Mode; Send one; Send one "https://rule.example/"
"== switched by the command line"; & $cli mode set work | Out-Null; Mode; Send two; Send three "https://rule.example/"
& $cli mode set default | Out-Null
"== a browser for a while"; & $cli primary set --browser "Test three" --for 1 | ForEach-Object { "    $_" }; Send three; Start-Sleep 62; Send one
"== the schedule"; $left = ($soon.Date.AddHours($soon.Hour).AddMinutes($soon.Minute) - (Get-Date)).TotalSeconds; "  $left s before it"; if ($left -gt 0) { Start-Sleep ($left + 1) }; Mode; Send three
$left = ($then.Date.AddHours($then.Hour).AddMinutes($then.Minute) - (Get-Date)).TotalSeconds; if ($left -gt 0) { Start-Sleep ($left + 1) }; Mode; Send one
"== a focus session"
function Active { if ($manager) { try { "    active: $($manager.IsFocusActive)" } catch { "    $($_.Exception.Message)" } } }
Active; Start-Process "ms-clock:"; Start-Sleep 12; Screen "clock"
foreach ($w in $A::RootElement.FindAll($Scope::Children, [System.Windows.Automation.Condition]::TrueCondition)) { if ($w.Current.Name -match "Clock|Alarm") { All-Of $w "  " | Select-Object -First 90 } }
function Press-Like($like) { $kinds = New-Object System.Windows.Automation.PropertyCondition $A::ControlTypeProperty, ([System.Windows.Automation.ControlType]::Button); foreach ($w in $A::RootElement.FindAll($Scope::Children, [System.Windows.Automation.Condition]::TrueCondition)) { foreach ($b in $w.FindAll($Scope::Descendants, $kinds)) { if ($b.Current.Name -match $like) { Write-Host "  pressing '$($b.Current.Name)' in '$($w.Current.Name)'"; Use $b | Out-Host; return } } }; Write-Host "  no button like $like" }
Press-Like "^Get started$"; Start-Sleep 3
Press-Like "Start focus|Start a focus|Focus session"; Start-Sleep 5; Screen "session"; Active; Mode; Send two
if ($manager -and -not $manager.IsFocusActive) {
  "== from the calendar"; Press-Center; Start-Sleep 4; Screen "center"
  Press-Like "^Focus|Start focus"; Start-Sleep 5; Screen "center2"; Active; Mode; Send two
}
if ($manager -and $manager.IsFocusActive) {
  "== it ends"; Press-Like "End session|Stop|End focus|Pause"; Start-Sleep 4; Active
  if ($manager.IsFocusActive) { Press-Center; Start-Sleep 4; Press-Like "End session|Stop|End focus"; Start-Sleep 4; Active }
  Mode; Send one
}
"== the windows"; Get-Process Time -ErrorAction SilentlyContinue | ForEach-Object { "  $($_.ProcessName)" }
Start-Process "$folder\viareto.exe"; Start-Sleep 5; Click-On "Modes"; Start-Sleep 2; Screen "modes"
Click-On "Home"; Start-Sleep 1; Click-On ("Edit" + [char]0x2026); Start-Sleep 2; Screen "mode"
Get-Content $err -ErrorAction SilentlyContinue
Quit; $p = Start-Process msiexec -ArgumentList "/x `"$msi`" /qn" -PassThru; Wait-End $p b
