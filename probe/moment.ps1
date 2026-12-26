# The running browser, the one used last and a short list, on a disposable Windows.
$ErrorActionPreference = "Continue"
$title = Get-Content probe\title.ps1 -Raw
Invoke-Expression $title.Substring(0, $title.IndexOf('New-Item -ItemType Directory -Force C:\trial'))
Add-Type -Name Front -Namespace Try -MemberDefinition '[DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow(); [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr w, out uint p);'
function Front { $w = [Try.Front]::GetForegroundWindow(); $p = [uint32]0; [void][Try.Front]::GetWindowThreadProcessId($w, [ref]$p); "    in front: $((Get-Process -Id $p -ErrorAction SilentlyContinue).ProcessName)" }
New-Item -ItemType Directory -Force C:\trial | Out-Null; $got = "C:\trial\got.txt"; [IO.File]::WriteAllText($got, "", $utf8)
foreach ($n in "one", "two", "three") {
  Add-Type -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms, System.Drawing -OutputAssembly "C:\trial\$n.exe" -TypeDefinition ('using System.Windows.Forms; public class P { [System.STAThread] public static void Main(string[] a) { if (a.Length == 0) { var f = new Form { Text = "Window of ' + $n + '", Width = 600, Height = 300 }; f.Shown += (s, e) => f.Activate(); Application.Run(f); return; } if (a[0] == "hide") { System.Threading.Thread.Sleep(600000); return; } using (var m = new System.Threading.Mutex(false, "Trial")) { m.WaitOne(); System.IO.File.AppendAllText(@"C:\trial\got.txt", "' + $n + ' " + string.Join(" ", a) + "\r\n"); m.ReleaseMutex(); } } }')
  $key = "HKCU:\Software\Clients\StartMenuInternet\Test $n"; New-Item "$key\shell\open\command" -Force | Out-Null; Set-Item $key "Test $n"; Set-Item "$key\shell\open\command" "`"C:\trial\$n.exe`""
}
[IO.File]::WriteAllText("$data\memory.json", '{"welcomed":true}', $utf8)
function Got { @(Get-Content $got) }
function New-Got($g) { $watch = [Diagnostics.Stopwatch]::StartNew(); while ($watch.Elapsed.TotalSeconds -lt 12 -and (Got).Count -le $g) { Start-Sleep -Milliseconds 50 }; Got | Select-Object -Skip $g | ForEach-Object { "    $_" } }
function B($id) { '{"type":"browser","browser":"' + $id + '"}' }
$all = '"among":[' + (B "Test one") + ',' + (B "Test two") + '],"otherwise":' + (B "Test three")
"== installed"; $p = Start-Process msiexec -ArgumentList "/i `"$msi`" /qn" -PassThru; Wait-End $p a; Quit; $cli = "$folder\viareto-cli.exe"
& $cli browsers | ForEach-Object { "  $_" }
$ids = (& $cli browsers --json | ConvertFrom-Json); $ids = @($ids.browsers | ForEach-Object { $_.id } | Where-Object { $_ -match "Edge|Chrome|Firefox" }); "  real: $($ids -join ', ')"
$real = '"among":[' + (($ids | ForEach-Object { B $_ }) -join ",") + '],"otherwise":' + (B "Test three")
Settings ('{"schema_version":1,"primary":{"type":"running",' + $all + '},"links":{"expand":false},"history":{"keep":true},"rules":[' +
  '{"id":"l","name":"Last","matchers":[{"type":"domain","values":["last.example"]}],"target":{"type":"last-used",' + $all + '}},' +
  '{"id":"r","name":"Real","matchers":[{"type":"domain","values":["real.example"]}],"target":{"type":"running",' + $real + '}},' +
  '{"id":"q","name":"Real last","matchers":[{"type":"domain","values":["reallast.example"]}],"target":{"type":"last-used",' + $real + '}},' +
  '{"id":"s","name":"Short","matchers":[{"type":"domain","values":["short.example"]}],"target":{"type":"shortlist","among":[' + (B "Test two") + ',' + (B "Gone") + ']}}]}')
$err = "$PWD\pics\stderr.txt"; $app = Start-Process "$folder\viareto.exe" -ArgumentList "--resident" -PassThru -RedirectStandardError $err; Start-Sleep 5
function Send($want, $url) { $g = (Got).Count; "  want ${want}:"; Start-Process "$folder\viareto.exe" -ArgumentList $url; New-Got $g; Start-Sleep -Milliseconds 500 }
function Win($n) { $p = Start-Process "C:\trial\$n.exe" -PassThru; $watch = [Diagnostics.Stopwatch]::StartNew(); while ($watch.Elapsed.TotalSeconds -lt 40) { $p.Refresh(); if ($p.MainWindowHandle -ne 0) { break }; Start-Sleep -Milliseconds 100 }; "    a window after $($watch.ElapsedMilliseconds) ms"; Start-Sleep 2; Set-Variable "w_$n" $p -Scope Script; Front }
function Shut($n) { Stop-Process -Id (Get-Variable "w_$n" -Scope Script).Value.Id -Force; Start-Sleep 1 }
"== no window"; Send three "https://run.example/1"; Send three "https://last.example/1"; Send two "https://short.example/1"
"== one runs without a window"; $h = Start-Process C:\trial\one.exe -ArgumentList hide -PassThru; Start-Sleep 1; Send three "https://run.example/2"
"== a window of two"; Win two; Send two "https://run.example/3"; Send two "https://last.example/3"
"== a window of one in front"; Win one; Send one "https://run.example/4"; Send one "https://last.example/4"
"== minimized"; (New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 2; Send one "https://run.example/5"
"== a new window of two in front"; Shut two; Win two; Send one "https://run.example/6"; Send two "https://last.example/6"
"== all closed"; Shut one; Shut two; Send three "https://run.example/7"; Send two "https://last.example/7"
"== real browsers"
function Route($want) { "  want $want"; & $cli route "https://real.example/" | Select-Object -Last 1 | ForEach-Object { "  $_" } }
Get-Process msedge, chrome, firefox -ErrorAction SilentlyContinue | Group-Object ProcessName | ForEach-Object { "  runs already: $($_.Name) $($_.Count)" }
Route "Test three"
Start-Process msedge -ArgumentList "--no-startup-window", "--win-session-start", "--no-first-run"; Start-Sleep 6; "  Edge without a window: $(@(Get-Process msedge -ErrorAction SilentlyContinue).Count) processes"; Route "Test three"
Start-Process msedge -ArgumentList "--no-first-run", "https://a.example/"; Start-Sleep 8; Front; Route "Microsoft Edge"
Start-Process "$folder\viareto.exe" -ArgumentList "https://reallast.example/1"; Start-Sleep 5
if ($ids -match "Firefox") { Start-Process firefox -ArgumentList "about:blank"; Start-Sleep 12; Front; Start-Process "$folder\viareto.exe" -ArgumentList "https://reallast.example/2"; Start-Sleep 5 }
$h = Get-Content "$data\history.json" -Raw | ConvertFrom-Json; $h.links | Select-Object -First 3 | ForEach-Object { "    " + ($_ | ConvertTo-Json -Compress -Depth 6) }
Screen "browsers"; Start-Process "$folder\viareto.exe"; Start-Sleep 5; Click-On "Browsers"; Start-Sleep 2; Screen "settings"
Get-Content $err -ErrorAction SilentlyContinue
Quit; Get-Process msedge, firefox, one, two, three -ErrorAction SilentlyContinue | Stop-Process -Force; $p = Start-Process msiexec -ArgumentList "/x `"$msi`" /qn" -PassThru; Wait-End $p b
