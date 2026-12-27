# Policies in the registry, written by hand and by the editor for group policies.
$ErrorActionPreference = "Continue"
New-Item -ItemType Directory -Force pics | Out-Null
$c = "target\debug\viareto-cli.exe"
function Say($t) { ""; "== $t" }
Get-Process WWAHost -ErrorAction SilentlyContinue | Stop-Process -Force
Say "nobody manages it"; & $c policies
$key = "HKLM:\Software\Policies\Stokaro\Viareto"
New-Item $key -Force | Out-Null
$json = & $c policies --template json | ConvertFrom-Json
$lines = ((ConvertTo-Json $json.Settings -Depth 9) -split "`r?`n")
New-ItemProperty $key Settings -PropertyType MultiString -Value $lines -Force | Out-Null
New-ItemProperty $key Organization -PropertyType String -Value "From the registry" -Force | Out-Null
Say "written by hand"; & $c policies; "exit $LASTEXITCODE"
Remove-Item $key -Recurse -Force

Say "the editor"
$to = "C:\Windows\PolicyDefinitions"
Copy-Item release\policies\viareto.admx $to
New-Item -ItemType Directory -Force "$to\en-US" | Out-Null
Copy-Item release\policies\en-US\viareto.adml "$to\en-US"
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class Hand { [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h); [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n); }
"@
function Shoot($name) {
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $p = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($p); $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size); $p.Save("$pwd\pics\$name.png"); $g.Dispose(); $p.Dispose()
}
$A = [System.Windows.Automation.AutomationElement]; $T = [System.Windows.Automation.TreeScope]
function Named($from, $name, $type) {
  for ($i = 0; $i -lt 40; $i++) {
    $all = $from.FindAll($T::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
    foreach ($e in $all) { if ($e.Current.Name -like $name -and (!$type -or $e.Current.ControlType.ProgrammaticName -eq "ControlType.$type")) { return $e } }
    Start-Sleep -Milliseconds 500
  }
  Write-Output "MISSING $name" | Out-Host
}
Start-Process mmc.exe gpedit.msc
Start-Sleep 12
$root = $A::RootElement
$editor = Get-Process mmc | Select-Object -First 1
[Hand]::ShowWindow($editor.MainWindowHandle, 3) | Out-Null
[Hand]::SetForegroundWindow($editor.MainWindowHandle) | Out-Null
function Keys($keys, $wait = 700) { [System.Windows.Forms.SendKeys]::SendWait($keys); Start-Sleep -Milliseconds $wait }
Keys "{DOWN}"; Keys "a"; Shoot "1-templates"
Keys "{RIGHT}" 8000; Shoot "2-open"
Keys "viareto" 3000; Shoot "3-viareto"
Keys "{TAB}" 1500; Keys "{DOWN}" 1000; Shoot "4-list"
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class Mouse { [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y); [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, UIntPtr e);
  public static void Click(int x, int y) { SetCursorPos(x, y); mouse_event(2, 0, 0, 0, UIntPtr.Zero); mouse_event(4, 0, 0, 0, UIntPtr.Zero); } }
"@
function Dialog { $d = $A::FocusedElement; $walk = [System.Windows.Automation.TreeWalker]::ControlViewWalker
  while ($d -and $d.Current.ControlType -ne [System.Windows.Automation.ControlType]::Window) { $d = $walk.GetParent($d) }; $d }
$rules = (ConvertTo-Json @($json.Rules) -Depth 9) -replace "(?<!`r)`n", "`r`n"
Keys "%a" 1500; Keys "e" 6000
for ($n = 0; $n -lt 10; $n++) {
  $d = Dialog; $title = $d.Current.Name; $short = $title -replace "\W", ""; "dialog '$title'"
  if ($title -eq "Allow scripts") { Keys "%d" 1000; Shoot "5-$short"; Keys "%a" 2000 }
  $text = if ($title -like "Name of*") { "Example Corp" } elseif ($title -like "Rules of*") { $rules } else { $null }
  if ($text) {
    Keys "%e" 1500; Shoot "5-$short"
    $r = $d.Current.BoundingRectangle
    foreach ($y in 300, 320, 340) { [Mouse]::Click([int]$r.X + 120, [int]$r.Y + $y); Start-Sleep -Milliseconds 300 }
    Set-Clipboard $text; Keys "^a"; Keys "^v" 2000; Shoot "6-$short"; Keys "%a" 2500; Shoot "7-$short"
  }
  Keys "%n" 2500
}
Shoot "8-after"
Say "what the editor has written"; reg query "HKLM\Software\Policies\Stokaro\Viareto" /s
& $c policies; "exit $LASTEXITCODE"
& $c rules list; & $c rules test "https://wiki.corp.example/"
& $c rules import nothing 2>&1 | Out-Null
Say "the CLI cannot change it"
'{"schema_version": 2}' | Out-File -Encoding ascii empty.json; & $c settings import empty.json; "exit $LASTEXITCODE"
