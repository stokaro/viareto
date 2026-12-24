# Runs the real application with settings for a demonstration, uses its
# windows through UI Automation and takes pictures of the editor with apps.
New-Item -ItemType Directory -Force pics | Out-Null
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes, WindowsBase
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Win {
  [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
  [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr window, int what, out Rect to, int size);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessageTimeout(IntPtr window, uint message, IntPtr wide, string text, uint how, uint wait, out IntPtr result);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string kind, IntPtr title);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr window, uint message, IntPtr wide, IntPtr long_);
  [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
}
"@
[void][Win]::SetProcessDPIAware()
$A = [System.Windows.Automation.AutomationElement]
$Scope = [System.Windows.Automation.TreeScope]
$screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
"screen $screen"

function Shoot($name, $left, $top, $right, $bottom) {
  $left = [Math]::Max(0, $left); $top = [Math]::Max(0, $top)
  $right = [Math]::Min($screen.Width, $right); $bottom = [Math]::Min($screen.Height, $bottom)
  $bitmap = New-Object System.Drawing.Bitmap ($right - $left), ($bottom - $top)
  $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
  $graphics.CopyFromScreen($left, $top, 0, 0, $bitmap.Size)
  $bitmap.Save("$PWD\pics\$name.png")
  "shot $name"
}
function Windows-Of($id) {
  $is = New-Object System.Windows.Automation.PropertyCondition $A::ProcessIdProperty, $id
  $A::RootElement.FindAll($Scope::Children, $is)
}
function Wait-Window($id, $title) {
  for ($at = 0; $at -lt 80; $at++) {
    foreach ($window in Windows-Of $id) { if ($window.Current.Name -like $title) { return $window } }
    Start-Sleep -Milliseconds 250
  }
  "NO WINDOW $title; there are: " + ((Windows-Of $id | ForEach-Object { "'$($_.Current.Name)' $($_.Current.ClassName)" }) -join ', ') | Out-Host
}
function Find($window, $property, $value) {
  for ($at = 0; $at -lt 20; $at++) {
    $is = New-Object System.Windows.Automation.PropertyCondition $property, $value
    $found = $window.FindFirst($Scope::Descendants, $is)
    if ($found) { return $found }
    Start-Sleep -Milliseconds 250
  }
  "NOT FOUND $value" | Out-Host
}
function Use($element) {
  $all = $element.GetSupportedPatterns() | ForEach-Object { $_.ProgrammaticName }
  if ($all -contains 'SelectionItemPatternIdentifiers.Pattern') { $element.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern).Select() }
  elseif ($all -contains 'InvokePatternIdentifiers.Pattern') { $element.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke() }
  else { "cannot use $($element.Current.Name): $all" | Out-Host }
}
function Press-Key($window, $key) { $e = Find $window $A::AutomationIdProperty $key; if ($e) { Use $e } }
function Shoot-Window($window, $name) {
  $handle = [IntPtr]$window.Current.NativeWindowHandle
  [void][Win]::SetForegroundWindow($handle)
  [void][Win]::SetCursorPos($screen.Width - 2, 2)
  Start-Sleep -Milliseconds 900
  $r = New-Object Win+Rect
  [void][Win]::DwmGetWindowAttribute($handle, 9, [ref]$r, 16)
  Shoot $name $r.Left $r.Top $r.Right $r.Bottom
}
function Hold($keys) {
  foreach ($key in $keys) { [Win]::keybd_event($key, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 30 }
  foreach ($key in $keys[($keys.Count - 1)..0]) { [Win]::keybd_event($key, 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 30 }
}

cargo build -q -p viareto -p viareto-cli 2>&1 | ForEach-Object { "$_" }
$program = (Resolve-Path target\debug\viareto.exe).Path
$cli = (Resolve-Path target\debug\viareto-cli.exe).Path

# Two profiles for a demonstration, if Chrome has never run here.
$state = "$env:LOCALAPPDATA\Google\Chrome\User Data"
if (-not (Test-Path "$state\Local State")) {
  foreach ($p in "Default", "Profile 1") { New-Item -ItemType Directory -Force "$state\$p" | Out-Null; '{}' | Set-Content "$state\$p\Preferences" }
  '{"profile":{"info_cache":{"Default":{"name":"Personal"},"Profile 1":{"name":"Work"}}}}' | Set-Content -Encoding ascii "$state\Local State"
}
$data = "$PWD\demo"; $env:VIARETO_DATA_DIR = $data
New-Item -ItemType Directory -Force $data | Out-Null
$browsers = (& $cli browsers --json | Out-String)
$browsers | Out-File pics\browsers.json -Encoding utf8
$ids = ($browsers | ConvertFrom-Json).browsers | ForEach-Object { $_.id }
"browsers: $($ids -join ', ')"
$edge = $ids | Where-Object { $_ -match 'Edge' } | Select-Object -First 1
$chrome = $ids | Where-Object { $_ -match 'Chrome' } | Select-Object -First 1
$firefox = $ids | Where-Object { $_ -match 'Firefox' } | Select-Object -First 1
if (-not $chrome) { $chrome = $edge }
if (-not $firefox) { $firefox = $edge }
$panel = "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel"
$settings = @{ schema_version = 1; primary = @{ type = "browser"; browser = $edge }; links = @{ expand = $false }
  rules = @(
    @{ id = "a"; name = "Work in Chrome"; target = @{ type = "browser"; browser = $chrome; profile = "Profile 1" }
       matchers = @(@{ type = "domain"; values = @("example.com", "example.org") }); sources = @(@{ app = "explorer.exe"; label = "Windows Explorer" }, @{ app = $panel; label = "Settings" }) },
    @{ id = "b"; name = "Bank in a private window"; target = @{ type = "private"; app = $firefox }; matchers = @(@{ type = "hostname"; values = @("bank.example") }) }
  ) }
$utf8 = New-Object System.Text.UTF8Encoding $false
[IO.File]::WriteAllText("$data\settings.json", ($settings | ConvertTo-Json -Depth 9), $utf8)
[IO.File]::WriteAllText("$data\memory.json", '{"welcomed":true}', $utf8)
$theme = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"
(New-Object -ComObject Shell.Application).MinimizeAll()
[Win]::keybd_event(27, 0, 0, [UIntPtr]::Zero); [Win]::keybd_event(27, 0, 2, [UIntPtr]::Zero); Start-Sleep 1
foreach ($look in "light", "dark") {
  $light = [int]($look -eq "light")
  Set-ItemProperty $theme AppsUseLightTheme $light; Set-ItemProperty $theme SystemUsesLightTheme $light
  $none = [IntPtr]::Zero
  [void][Win]::SendMessageTimeout([IntPtr]0xFFFF, 0x1A, [IntPtr]::Zero, 'ImmersiveColorSet', 2, 2000, [ref]$none)
  Start-Sleep 1
  $app = Start-Process $program -PassThru -RedirectStandardError "$PWD\pics\said-$look.txt"
  $window = Wait-Window $app.Id "*Settings*"
  Press-Key $window "rules"; Start-Sleep 1
  $is = New-Object System.Windows.Automation.PropertyCondition $A::ControlTypeProperty, ([System.Windows.Automation.ControlType]::ListItem)
  foreach ($item in $window.FindAll($Scope::Descendants, $is)) { if ($item.Current.Name -like "*Work in Chrome*") { Use $item; break } }
  Start-Sleep -Milliseconds 400
  Shoot-Window $window "rules-$look"
  Press-Key $window "rule-edit"; Start-Sleep 1
  $editor = Windows-Of $app.Id | Where-Object { $_.Current.Name -like "*Rule*" } | Select-Object -First 1
  if ($editor) {
    Shoot-Window $editor "editor-top-$look"
    $all = $editor.FindAll($Scope::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
    foreach ($e in $all) { if ($e.GetSupportedPatterns().ProgrammaticName -contains 'ScrollPatternIdentifiers.Pattern') {
      $scroll = $e.GetCurrentPattern([System.Windows.Automation.ScrollPattern]::Pattern)
      if ($scroll.Current.VerticallyScrollable) { "can scroll: $($e.Current.ClassName), view $($scroll.Current.VerticalViewSize)"; $scroll.SetScrollPercent(-1, 48); Start-Sleep 2; $scroll.SetScrollPercent(-1, 48); Start-Sleep 1; "now at $($scroll.Current.VerticalScrollPercent)" } } }
    Start-Sleep 1; Shoot-Window $editor "editor-$look"
  } else { "no editor" }
  Stop-Process -Id $app.Id -Force; $app.WaitForExit()
}
exit 0
