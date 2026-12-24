# The app that the real Viareto names for links from real apps.
$ErrorActionPreference = "Continue"
$all = Get-Content probe\pictures.ps1 -Raw
Invoke-Expression $all.Substring(0, $all.IndexOf("cargo build -q"))
"== rights"
$source = @'
using System; using System.Collections.Generic; using System.Diagnostics; using System.IO; using System.Runtime.InteropServices; using System.Text;
static class Recorder {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct Entry { public uint size, usage, id; public IntPtr heap; public uint module, threads, parent; public int priority; public uint flags; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 260)] public string file; }
  [DllImport("kernel32.dll", SetLastError = true)] static extern IntPtr CreateToolhelp32Snapshot(uint flags, uint id);
  [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern bool Process32FirstW(IntPtr snapshot, ref Entry entry);
  [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern bool Process32NextW(IntPtr snapshot, ref Entry entry);
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint id);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr window, StringBuilder text, int most);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr window, StringBuilder text, int most);
  [DllImport("user32.dll")] static extern short GetAsyncKeyState(int key);
  [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint access, bool inherit, uint id);
  [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern int GetPackageFamilyName(IntPtr process, ref uint length, StringBuilder name);
  [DllImport("kernel32.dll")] static extern bool GetProcessTimes(IntPtr process, out long created, out long ended, out long kernel, out long user);
  [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
  static string Package(uint id) { IntPtr p = OpenProcess(0x1000, false, id); if (p == IntPtr.Zero) return " (no access)"; uint n = 300; var t = new StringBuilder(300); int r = GetPackageFamilyName(p, ref n, t); CloseHandle(p); return r == 0 ? " [" + t + "]" : ""; }
  static long Born(uint id) { IntPtr p = OpenProcess(0x1000, false, id); if (p == IntPtr.Zero) return 0; long a, b, c, d; GetProcessTimes(p, out a, out b, out c, out d); CloseHandle(p); return a; }
  static void Main(string[] all) {
    IntPtr front = GetForegroundWindow(); uint owner; GetWindowThreadProcessId(front, out owner);
    var held = new List<string>(); foreach (var k in new[] { Tuple.Create(16, "shift"), Tuple.Create(17, "control"), Tuple.Create(18, "alt"), Tuple.Create(91, "win") }) if (GetAsyncKeyState(k.Item1) < 0) held.Add(k.Item2);
    var parents = new Dictionary<uint, Entry>(); IntPtr s = CreateToolhelp32Snapshot(2, 0); var e = new Entry(); e.size = (uint)Marshal.SizeOf(typeof(Entry));
    if (Process32FirstW(s, ref e)) do { parents[e.id] = e; } while (Process32NextW(s, ref e));
    var chain = new List<string>(); uint at = (uint)Process.GetCurrentProcess().Id;
    for (int i = 0; i < 7; i++) { Entry own; if (!parents.TryGetValue(at, out own)) break; uint up = own.parent; Entry parent; if (up == 0 || !parents.TryGetValue(up, out parent)) { chain.Add("gone"); break; } if (Born(up) > Born(at)) { chain.Add("another program with this number"); break; } chain.Add(parent.file + Package(up)); at = up; }
    var title = new StringBuilder(200); GetWindowTextW(front, title, 200); var kind = new StringBuilder(200); GetClassNameW(front, kind, 200);
    string name = parents.ContainsKey(owner) ? parents[owner].file + Package(owner) : "none";
    File.AppendAllText(Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "got.txt"), "    link: " + string.Join(" ", all) + "\n      parents: " + string.Join(" < ", chain) + "\n      in front: " + name + " '" + title + "' " + kind + "\n      keys: " + (held.Count == 0 ? "none" : string.Join(",", held)) + "\n");
  }
}
'@
New-Item t -ItemType Directory -Force | Out-Null
$utf8 = New-Object System.Text.UTF8Encoding $false
[IO.File]::WriteAllText("$PWD\t\recorder.cs", $source, $utf8)
$csc = Get-ChildItem C:\Windows\Microsoft.NET\Framework*\v4.0.30319\csc.exe | Select-Object -Last 1
& $csc.FullName /nologo /target:winexe /out:t\recorder.exe t\recorder.cs 2>&1 | ForEach-Object { "$_" }
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class Mouse { [DllImport("user32.dll")] public static extern void mouse_event(uint flags, int x, int y, uint data, UIntPtr extra);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr window, int how); [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow(); }
"@
$got = "$PWD\t\got.txt"; $script:seen = 0
function New-Links($wait = 5) { Start-Sleep $wait; $lines = @(); if (Test-Path $got) { $lines = @(Get-Content $got | Where-Object { $_ -match '^    link:' }) }; if ($lines.Count -eq $script:seen) { "    got nothing"; return }; $lines[$script:seen..($lines.Count - 1)]; $script:seen = $lines.Count
  $last = (Get-Content "$PWD\demo\history.json" -Raw | ConvertFrom-Json).links[0]; "    source: $($last.source.confidence) $($last.source.id) ($($last.source.name)) for $($last.link)" }
(New-Object -ComObject Shell.Application).MinimizeAll()
cargo build -q -p viareto -p viareto-cli 2>&1 | ForEach-Object { "$_" }
$program = (Resolve-Path target\debug\viareto.exe).Path; $cli = (Resolve-Path target\debug\viareto-cli.exe).Path
$env:VIARETO_DATA_DIR = "$PWD\demo"; New-Item demo -ItemType Directory -Force | Out-Null
[IO.File]::WriteAllText("$PWD\demo\memory.json", '{"welcomed":true}', $utf8); [IO.File]::WriteAllText("$PWD\demo\settings.json", '{"schema_version":1,"history":{"keep":true},"links":{"expand":false},"primary":{"type":"browser","browser":"Probe"}}', $utf8)
$k = "HKCU:\Software\Clients\StartMenuInternet\Probe"; New-Item "$k\Capabilities\URLAssociations", "$k\shell\open\command" -Force | Out-Null; Set-ItemProperty $k '(default)' "Probe"; Set-ItemProperty "$k\Capabilities" ApplicationName "Probe"
Set-ItemProperty "$k\Capabilities\URLAssociations" http ProbeHTML; Set-ItemProperty "$k\Capabilities\URLAssociations" https ProbeHTML; Set-ItemProperty "$k\shell\open\command" '(default)' "`"$PWD\t\recorder.exe`""
Set-ItemProperty HKCU:\Software\RegisteredApplications Probe "Software\Clients\StartMenuInternet\Probe\Capabilities"; New-Item HKCU:\Software\Classes\ProbeHTML\shell\open\command -Force | Out-Null; Set-ItemProperty HKCU:\Software\Classes\ProbeHTML\shell\open\command '(default)' "`"$PWD\t\recorder.exe`" `"%1`""
Start-Sleep 2
& $cli default-browser set 2>&1 | ForEach-Object { "  $_" }; Start-Sleep 8
$is = New-Object System.Windows.Automation.PropertyCondition $A::NameProperty, "Settings"
$page = $A::RootElement.FindFirst($Scope::Children, $is)
if ($page) { $buttons = New-Object System.Windows.Automation.PropertyCondition $A::ControlTypeProperty, ([System.Windows.Automation.ControlType]::Button)
  $button = $page.FindAll($Scope::Descendants, $buttons) | Where-Object { $_.Current.AutomationId -like "*DefaultBrowser*_Button" } | Select-Object -First 1
  if ($button) { Use $button } else { "  no button" }; Start-Sleep 4 }
& $cli default-browser 2>&1 | ForEach-Object { "  $_" }
Get-Process SystemSettings -ErrorAction SilentlyContinue | Stop-Process -Force
& $cli browsers 2>&1 | Select-Object -First 12 | ForEach-Object { "  $_" }
Start-Process $program "--resident"; Start-Sleep 6
"== programs without a click"
"  Start-Process"; Start-Process "https://a.example/start-process"; New-Links
"  cmd start"; cmd /c start "" "https://a.example/cmd"; New-Links
"  explorer.exe"; explorer.exe "https://a.example/explorer"; New-Links
"  rundll32"; rundll32 url.dll,FileProtocolHandler "https://a.example/rundll"; New-Links
"  python"; python -c "import webbrowser; webbrowser.open('https://a.example/python')"; New-Links
"  a task without a window"; schtasks /create /tn sender /sc once /st 23:59 /f /tr "cmd /c start https://a.example/task" | Out-Null; schtasks /run /tn sender | Out-Null; New-Links 6; schtasks /delete /tn sender /f | Out-Null
"  Windows.System.Launcher"; powershell -NoProfile -Command "[void][Windows.System.Launcher,Windows.System,ContentType=WindowsRuntime]; `$x = [Windows.System.Launcher]::LaunchUriAsync([Uri]'https://a.example/launcher'); Start-Sleep 3; `$x.Status" 2>&1 | ForEach-Object { "    $_" }; New-Links
# Real apps
New-Item t\files -ItemType Directory -Force | Out-Null; $files = "$PWD\t\files"
function Page($link) { "<html><body>" + (("<p><a href=`"$link`" style=`"font-size:40px`">A long line of text that is one link, from the left to the right side of the page</a></p>") * 20) + "</body></html>" }
$mail = "From: A <a@a.example>`r`nTo: B <b@b.example>`r`nSubject: Links`r`nDate: Thu, 24 Dec 2026 10:00:00 +0000`r`nMessage-ID: <1@a.example>`r`nMIME-Version: 1.0`r`nContent-Type: text/html; charset=utf-8`r`n`r`n" + (Page "https://a.example/mail")
[IO.File]::WriteAllText("$files\mail.eml", $mail, $utf8); [IO.File]::WriteAllText("$files\office.html", (Page "https://a.example/office"), $utf8)
[IO.File]::WriteAllText("$files\link.url", "[InternetShortcut]`r`nURL=https://a.example/file`r`n", $utf8)
[IO.File]::WriteAllText("$files\lines.cmd", "@echo off`r`ncls`r`nfor /l %%i in (1,1,40) do echo https://a.example/terminal/a/long/address/that/is/easy/to/hit/with/the/pointer`r`npause > nul`r`n", $utf8)
$objects = @("<</Type/Catalog/Pages 2 0 R>>", "<</Type/Pages/Kids[3 0 R]/Count 1>>", "<</Type/Page/Parent 2 0 R/MediaBox[0 0 600 800]/Annots[4 0 R]>>", "<</Type/Annot/Subtype/Link/Rect[0 0 600 800]/Border[0 0 5]/A<</S/URI/URI(https://a.example/pdf)>>>>")
$pdf = "%PDF-1.4`n"; $places = @(); for ($i = 0; $i -lt 4; $i++) { $places += $pdf.Length; $pdf += "$($i+1) 0 obj$($objects[$i])endobj`n" }; $table = $pdf.Length; $pdf += "xref`n0 5`n0000000000 65535 f `n"; foreach ($p in $places) { $pdf += "{0:D10} 00000 n `n" -f $p }; $pdf += "trailer<</Size 5/Root 1 0 R>>`nstartxref`n$table`n%%EOF"
[IO.File]::WriteAllText("$files\page.pdf", $pdf, [Text.Encoding]::ASCII)
$codes = @{ shift = 16; control = 17; alt = 18; win = 91 }
function Try-Click($process, $title, $fx, $fy, $keys = @(), $count = 1, $button = "left") {
  $p = Get-Process $process -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 -and $_.MainWindowTitle -like $title } | Select-Object -First 1
  if (-not $p) { "    $process has no window '$title'; there are: $((Get-Process | Where-Object MainWindowTitle | ForEach-Object { "$($_.ProcessName) '$($_.MainWindowTitle)'" }) -join ', ')"; return }
  $h = $p.MainWindowHandle; [void][Mouse]::ShowWindow($h, 9); [void][Win]::SetForegroundWindow($h); Start-Sleep -Milliseconds 700
  if ([Mouse]::GetForegroundWindow() -ne $h) { [Win]::keybd_event(18, 0, 0, [UIntPtr]::Zero); [Win]::keybd_event(18, 0, 2, [UIntPtr]::Zero); [void][Win]::SetForegroundWindow($h); Start-Sleep -Milliseconds 500 }
  $r = New-Object Win+Rect; [void][Win]::DwmGetWindowAttribute($h, 9, [ref]$r, 16)
  $x = [int]($r.Left + ($r.Right - $r.Left) * $fx); $y = [int]($r.Top + ($r.Bottom - $r.Top) * $fy)
  "    $($p.ProcessName) '$($p.MainWindowTitle)', keys $($keys -join '+')"
  [void][Win]::SetCursorPos($x, $y); Start-Sleep -Milliseconds 500
  foreach ($k in $keys) { [Win]::keybd_event($codes[$k], 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 120 }
  [void][Win]::SetCursorPos($x + 2, $y); Start-Sleep -Milliseconds 400
  for ($i = 0; $i -lt $count; $i++) { [Mouse]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 50; [Mouse]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60 }
  Start-Sleep -Milliseconds 900
  foreach ($k in $keys) { [Win]::keybd_event($codes[$k], 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60 }
  New-Links }
"== the file manager"; explorer.exe "$files\link.url"; New-Links
"== apps"
foreach ($id in "Mozilla.Thunderbird", "SlackTechnologies.Slack", "Element.Element", "SumatraPDF.SumatraPDF", "TheDocumentFoundation.LibreOffice", "Microsoft.WindowsTerminal") {
  $job = Start-Job { param($id) winget install --id $id -e --silent --accept-package-agreements --accept-source-agreements --disable-interactivity 2>&1 | Select-Object -Last 1 } -ArgumentList $id
  if (Wait-Job $job -Timeout 400) { "  $id`: $((Receive-Job $job) -join ' ')" } else { "  $id`: too slow"; Stop-Job $job } }
Start-Sleep 5; Get-Process slack*, discord*, element* -ErrorAction SilentlyContinue | Stop-Process -Force
(New-Object -ComObject Shell.Application).MinimizeAll()
function Program($name) { Get-ChildItem "$env:ProgramFiles", "${env:ProgramFiles(x86)}", "$env:LOCALAPPDATA" -Recurse -Filter $name -ErrorAction SilentlyContinue -Depth 5 | Select-Object -First 1 }
$bird = Program "thunderbird.exe"; $office = Program "swriter.exe"; $sumatra = Program "SumatraPDF.exe"; $slack = Program "slack.exe"; $element = Program "Element.exe"
"  $($bird.FullName) | $($office.FullName) | $($sumatra.FullName) | $($slack.FullName) | $($element.FullName)"
function Look($name) { Shoot $name 0 0 $screen.Width $screen.Height }
"== Terminal"; Start-Process wt.exe -ArgumentList "cmd /c `"$files\lines.cmd`"" ; Start-Sleep 8; Look "01-terminal"; Try-Click WindowsTerminal "*" 0.2 0.5 @("control")
"  a command in it"; Start-Process wt.exe -ArgumentList "cmd /k start https://a.example/in-terminal"; New-Links 8; Start-Process wt.exe -ArgumentList "powershell -NoExit -Command Start-Process https://a.example/in-powershell"; New-Links 9
if ($sumatra) { "== SumatraPDF"; Start-Process $sumatra.FullName "`"$files\page.pdf`""; Start-Sleep 6; Look "02-pdf"; Try-Click SumatraPDF* "*" 0.5 0.6 }
if ($bird) { "== Thunderbird"; Start-Process $bird.FullName "`"$files\mail.eml`""; Start-Sleep 25; Look "03-mail"; Try-Click thunderbird "*" 0.4 0.7 }
if ($office) { "== LibreOffice"; Start-Process $office.FullName "--norestore `"$files\office.html`""; Start-Sleep 30; Look "04-office"; Try-Click soffice* "*" 0.4 0.6 @("control") }
if ($slack) { "== Slack"; Start-Process $slack.FullName; Start-Sleep 25; Look "05-slack"; Try-Click slack "*" 0.244 0.652; Look "05-slack-after" }
"== Settings"; Start-Process "ms-settings:about"; Start-Sleep 8; $w = $A::RootElement.FindFirst($Scope::Children, $is); if ($w) { $one = $w.FindAll($Scope::Descendants, [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -eq "Microsoft Services Agreement" } | Select-Object -First 1; if ($one) { Use $one; New-Links 6 } else { "    no link" } }
Get-Process SystemSettings -ErrorAction SilentlyContinue | Stop-Process -Force
"== Notepad"; [IO.File]::WriteAllText("$files\note.md", ("[A long line of text that is one link](https://a.example/notepad) " * 30), $utf8); Start-Process notepad "`"$files\note.md`""; Start-Sleep 8; Look "06-notepad"; Try-Click notepad* "*" 0.4 0.4 @("control"); Look "06-notepad-after"
if ($element) { "== Element"; Start-Process $element.FullName; Start-Sleep 25; Look "07-element"; Try-Click Element "*" 0.315 0.945 }
"== without the application"; Get-Process viareto -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2
"  Start-Process"; Start-Process "https://a.example/cold"; New-Links 8; if ($sumatra) { Get-Process viareto -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2; Try-Click SumatraPDF* "*" 0.5 0.6; New-Links 5 }
"== the time"
Add-Content crates\system\src\windows\source.rs @'

#[cfg(test)]
mod stages {
    #[test]
    fn stages() {
        use super::*;
        use std::time::Instant;
        let system = System::default();
        for _ in 0..4 {
            let a = Instant::now(); let processes = ffi::Processes::now();
            let b = Instant::now(); let parent = processes.parent(std::process::id());
            let c = Instant::now(); let program = programs::sender(parent, &|id| processes.program(id)).unwrap();
            let d = Instant::now(); let all = system.registered().len();
            let e = Instant::now(); let words = ffi::description(&program.path);
            let f = Instant::now(); let front = ffi::program_in_front(&programs::is_desktop);
            let g = Instant::now();
            println!("list {:?}, parent {:?}, sender {:?}, {all} registered {:?}, description {words:?} {:?}, front {front:?} {:?}", b - a, c - b, d - c, e - d, f - e, g - f);
        }
    }
}
'@
cargo test -q --release -p viareto-system --lib stages -- --nocapture 2>&1 | ForEach-Object { "$_" } | Where-Object { $_ -match "list|error" } | Select-Object -Last 6
cargo test -q --release -p viareto-system --test source -- --nocapture 2>&1 | ForEach-Object { "$_" } | Where-Object { $_ } | Select-Object -Last 5
exit 0
