# Modes, their schedule, a browser for a while and focus sessions, on a disposable Windows.
$ErrorActionPreference = "Continue"
$title = Get-Content probe\title.ps1 -Raw
Invoke-Expression $title.Substring(0, $title.IndexOf('New-Item -ItemType Directory -Force C:\trial'))
New-Item -ItemType Directory -Force C:\trial | Out-Null; $got = "C:\trial\got.txt"; [IO.File]::WriteAllText($got, "", $utf8)
"== focus sessions of this Windows"; "  $([Environment]::OSVersion.Version)"
try { [void][Windows.UI.Shell.FocusSessionManager, Windows.UI.Shell, ContentType = WindowsRuntime]; "  supported: $([Windows.UI.Shell.FocusSessionManager]::IsSupported())"; $manager = [Windows.UI.Shell.FocusSessionManager]::GetDefault(); "  active: $($manager.IsFocusActive)" } catch { "  no class: $($_.Exception.Message)"; $manager = $null }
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
"== the default mode"; Mode; Send one
"== a focus session"
function Active { if ($manager) { try { "    active: $($manager.IsFocusActive)" } catch { "    $($_.Exception.Message)" } } }
function Press-Like($like) { $kinds = New-Object System.Windows.Automation.PropertyCondition $A::ControlTypeProperty, ([System.Windows.Automation.ControlType]::Button); foreach ($w in $A::RootElement.FindAll($Scope::Children, [System.Windows.Automation.Condition]::TrueCondition)) { foreach ($b in $w.FindAll($Scope::Descendants, $kinds)) { if ($b.Current.Name -match $like) { Write-Host "  pressing '$($b.Current.Name)' in '$($w.Current.Name)'"; Use $b | Out-Host; return } } }; Write-Host "  no button like $like" }
function Tree { foreach ($w in $A::RootElement.FindAll($Scope::Children, [System.Windows.Automation.Condition]::TrueCondition)) { $n = ""; try { $n = (Get-Process -Id $w.Current.ProcessId).ProcessName } catch {}; if ($n -match "ShellExperienceHost|ShellHost|Time") { "  of ${n}:"; All-Of $w "    " | Select-Object -First 120 } } }
Active
"== an app starts it"; if ($manager) { try { $s = $manager.TryStartFocusSession(); "    '$($s.Id)'" } catch { "    $($_.Exception.Message)" } }; Start-Sleep 2; Active
"== do not disturb alone"; Press-Center; Start-Sleep 5; Screen "center"; Tree
Press-Like "not disturb"; Start-Sleep 3; Active; Press-Like "not disturb"; Start-Sleep 3
"== from the calendar"; Press-Like "^Focus|Start focus"; Start-Sleep 6; Screen "session"; Active; Tree; Mode; Send two
if ($manager -and $manager.IsFocusActive) {
  "== Viareto starts again during the session"; Quit; $app = Start-Process "$folder\viareto.exe" -ArgumentList "--resident" -PassThru -RedirectStandardError $err; Start-Sleep 5; Mode; Send two
  "== switched by hand"; & $cli mode set home | Out-Null; Mode; Send three; & $cli mode set work | Out-Null
  "== it ends"; Press-Center; Start-Sleep 5; Press-Like "End session|Stop focus|End focus|^End"; Start-Sleep 5; Screen "ended"; Active; Mode
}
Get-Process WindowsTerminal, wsl -ErrorAction SilentlyContinue | Stop-Process -Force
"== the windows"; Get-Process Time -ErrorAction SilentlyContinue | ForEach-Object { "  $($_.ProcessName)" }
Start-Process "$folder\viareto.exe"; Start-Sleep 5; Click-On "Modes"; Start-Sleep 2; Screen "modes"
Click-On "Home"; Start-Sleep 1; Click-On ("Edit" + [char]0x2026); Start-Sleep 2; Screen "mode"
Get-Content $err -ErrorAction SilentlyContinue
Quit; $p = Start-Process msiexec -ArgumentList "/x `"$msi`" /qn" -PassThru; Wait-End $p b
