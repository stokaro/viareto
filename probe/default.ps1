# Runs the real application with settings for a demonstration, uses its
# windows through UI Automation and takes pictures of them.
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
$settings = @{
  schema_version = 1
  primary = @{ type = "browser"; browser = $edge }
  alternative = @{ type = "prompt" }
  links = @{ expand = $false }
  history = @{ keep = $true }
  shortcuts = @{ menu = @{ modifiers = @("control", "alt"); key = "KeyM" } }
  rules = @(
    @{ id = "a"; name = "Work in Chrome"; target = @{ type = "browser"; browser = $chrome; profile = "Profile 1" }
       matchers = @(@{ type = "domain"; values = @("example.com", "example.org") }, @{ type = "regex"; values = @("^github\.com/example/") }) },
    @{ id = "b"; name = "Bank in a private window"; target = @{ type = "private"; app = $firefox }
       matchers = @(@{ type = "hostname"; values = @("bank.example") }) },
    @{ id = "c"; name = "Ask for videos"; target = @{ type = "prompt" }
       matchers = @(@{ type = "domain"; values = @("video.example") }) }
  )
}
$utf8 = New-Object System.Text.UTF8Encoding $false
[IO.File]::WriteAllText("$data\settings.json", ($settings | ConvertTo-Json -Depth 9), $utf8)
$hour = 3600000
$start = [DateTimeOffset]::Now.ToUnixTimeMilliseconds() - 30 * $hour
$links = @("https://example.com/handbook", "https://example.org/roadmap", "https://github.com/example/tools/pulls", "https://news.example/today", "https://docs.example/start", "https://shop.example/cart")
$entries = @(); $n = 0
foreach ($link in $links) {
  $n++; $inWork = $n -le 3
  $target = @{ type = "browser"; browser = $edge }; $name = "Microsoft Edge"
  if ($inWork) { $target = @{ type = "browser"; browser = $chrome; profile = "Profile 1" }; $name = "Google Chrome (Work)" }
  $entries += @{ id = $n; opened = $start + $n * 5 * $hour; link = $link; target = $target; name = $name }
}
[IO.File]::WriteAllText("$data\history.json", (@{ links = $entries[($entries.Count - 1)..0] } | ConvertTo-Json -Depth 9), $utf8)
[IO.File]::WriteAllText("$data\memory.json", '{"welcomed":true}', $utf8)
& $cli history --json | Select-Object -First 8


function Tree($element, $depth) {
  if ($depth -gt 14) { return }
  $c = $element.Current
  $name = $c.Name -replace "\s+", " "
  if ($name) { ("  " * $depth) + "$($c.ControlType.ProgrammaticName -replace 'ControlType.','') '$name' $($c.AutomationId)" }
  $walker = [System.Windows.Automation.TreeWalker]::ControlViewWalker
  $child = $walker.GetFirstChild($element)
  while ($child) { Tree $child ($depth + 1); $child = $walker.GetNextSibling($child) }
}
function Choices($when) {
  foreach ($scheme in "http", "https") {
    $key = "HKCU:\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\$scheme"
    $old = (Get-ItemProperty "$key\UserChoice" -ErrorAction SilentlyContinue).ProgId
    $new = (Get-ItemProperty "$key\UserChoiceLatest\ProgId" -ErrorAction SilentlyContinue).ProgId
    "${when}: $scheme is '$old', latest '$new'"
  }
  $said = & $cli default-browser 2>&1 | Out-String
  "${when}: cli says: $($said.Trim() -replace '\s+', ' ')"
}
function History-Now($when) {
  $links = (Get-Content "$data\history.json" -Raw | ConvertFrom-Json).links
  "${when}: $($links.Count) links; newest: $($links[0].link) from '$($links[0].arrived)' in $($links[0].name)"
}
(New-Object -ComObject Shell.Application).MinimizeAll()
Choices "before"
History-Now "before"
$app = Start-Process $program -PassThru -RedirectStandardError "$PWD\pics\said.txt"
$window = Wait-Window $app.Id "*Settings*"
Press-Key $window "become-default"
Start-Sleep -Seconds 8
Shoot "default-page" 0 0 $screen.Width $screen.Height
$is = New-Object System.Windows.Automation.PropertyCondition $A::NameProperty, "Settings"
$page = $A::RootElement.FindFirst($Scope::Children, $is)
if ($page) {
  # The button that Windows 11 has for the whole browser.
  $all = New-Object System.Windows.Automation.PropertyCondition $A::ControlTypeProperty, ([System.Windows.Automation.ControlType]::Button)
  $button = $page.FindAll($Scope::Descendants, $all) | Where-Object { $_.Current.AutomationId -like "*DefaultBrowser*_Button" } | Select-Object -First 1
  if ($button) { "pressing '$($button.Current.Name)'"; Use $button } else { "no button for the default" }
  Start-Sleep -Seconds 5
  $again = $A::RootElement.FindFirst($Scope::Children, $is)
  if ($again) { Tree $again 0 | Select-Object -First 60 }
  Shoot "default-chosen" 0 0 $screen.Width $screen.Height
} else { "no page of Windows" }
Choices "after"
Shoot-Window $window "settings-after"
if ($window) { $window.GetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern).Close() }

# A click in another app: Windows finds the program for the link.
Start-Process "https://example.com/from-windows?utm_source=mail"
Start-Sleep -Seconds 6
History-Now "running"
Shoot "opened-running" 0 0 $screen.Width $screen.Height
# The same without an application that runs, and two links at once.
[void][Win]::SendMessage([Win]::FindWindow("ViaretoTray", [IntPtr]::Zero), 0x16, [IntPtr]1, [IntPtr]::Zero)
if (-not $app.WaitForExit(10000)) { "it does not end" }
Start-Process "https://example.org/one"; Start-Process "https://example.org/two"
Start-Sleep -Seconds 8
History-Now "started by a link"
"programs: " + (@(Get-Process viareto -ErrorAction SilentlyContinue).Count)
Start-Process "viareto:open?url=https%3A%2F%2Fexample.org%2Fcommand"
Start-Sleep -Seconds 4
History-Now "a command"
# And back.
& $cli default-browser remove 2>&1 | ForEach-Object { "$_" }
Choices "removed"
"left: " + ((Get-ChildItem HKCU:\Software\Classes | Where-Object { $_.PSChildName -like "viareto*" }).PSChildName -join ', ') + ' ' + (Test-Path HKCU:\Software\Clients\StartMenuInternet\Viareto)
Start-Process "https://example.org/without"
Start-Sleep -Seconds 5
Shoot "without" 0 0 $screen.Width $screen.Height
History-Now "removed"
exit 0
