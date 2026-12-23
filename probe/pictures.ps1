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

$theme = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"
(New-Object -ComObject Shell.Application).MinimizeAll()
foreach ($look in "light", "dark") {
  $light = [int]($look -eq "light")
  Set-ItemProperty $theme AppsUseLightTheme $light
  Set-ItemProperty $theme SystemUsesLightTheme $light
  $none = [IntPtr]::Zero
  [void][Win]::SendMessageTimeout([IntPtr]0xFFFF, 0x1A, [IntPtr]::Zero, 'ImmersiveColorSet', 2, 2000, [ref]$none)
  Start-Sleep -Seconds 1
  # The first start.
  $env:VIARETO_DATA_DIR = "$PWD\fresh-$look"
  New-Item -ItemType Directory -Force $env:VIARETO_DATA_DIR | Out-Null
  $first = Start-Process $program -PassThru
  $welcome = Wait-Window $first.Id "*Viareto*"
  if ($welcome) { Shoot-Window $welcome "welcome-$look" }
  Stop-Process -Id $first.Id -Force; $first.WaitForExit()

  $env:VIARETO_DATA_DIR = $data
  $app = Start-Process $program -PassThru -RedirectStandardError "$PWD\pics\said-$look.txt"
  $window = Wait-Window $app.Id "*Settings*"
  if ($window) {
    foreach ($page in "general", "browsers", "picker", "links", "apps", "rules", "shortcuts", "advanced") {
      Press-Key $window $page
      Start-Sleep -Milliseconds 700
      Shoot-Window $window "settings-$page-$look"
    }
    Press-Key $window "general"
    Start-Sleep -Milliseconds 400
    [void][Win]::SetForegroundWindow([IntPtr]$window.Current.NativeWindowHandle)
    Start-Sleep -Milliseconds 300
    Hold @(0x11, 0x46)
    Start-Sleep -Milliseconds 500
    [System.Windows.Forms.SendKeys]::SendWait("remove")
    Start-Sleep -Milliseconds 700
    Shoot-Window $window "settings-search-$look"
    Hold @(0x28); Start-Sleep -Milliseconds 200; Hold @(0x0D)
    Start-Sleep -Milliseconds 900
    $now = $A::FocusedElement.Current
    "found: '$($now.Name)' $($now.AutomationId)"
    Shoot-Window $window "settings-found-$look"
    Press-Key $window "rules"
    Start-Sleep -Milliseconds 500
    $line = Find $window $A::NameProperty "Work in Chrome"
    $is = New-Object System.Windows.Automation.PropertyCondition $A::ControlTypeProperty, ([System.Windows.Automation.ControlType]::ListItem)
    foreach ($item in $window.FindAll($Scope::Descendants, $is)) { if ($item.Current.Name -like "*Work in Chrome*") { Use $item; break } }
    Start-Sleep -Milliseconds 400
    Press-Key $window "rule-edit"
    Start-Sleep -Milliseconds 900
    $editor = Windows-Of $app.Id | Where-Object { $_.Current.Name -like "*Rule*" } | Select-Object -First 1
    if ($editor) { Shoot-Window $editor "rule-editor-$look"; Press-Key $editor "cancel" } else { "no editor" }
    Start-Sleep -Milliseconds 400
    $window.GetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern).Close()
  }
  Start-Sleep -Milliseconds 700
  # The picker, for a link of the third rule.
  [void][Win]::SetCursorPos(690, 60)
  & $program --open-link "https://video.example/watch?v=1" | Out-Null
  Start-Sleep -Milliseconds 1800
  Windows-Of $app.Id | ForEach-Object { "window '$($_.Current.Name)' $($_.Current.ClassName) $($_.Current.BoundingRectangle)" }
  $picker = Windows-Of $app.Id | Where-Object { $_.Current.BoundingRectangle.Width -gt 50 -and -not $_.Current.IsOffscreen } | Select-Object -First 1
  if ($picker) { $b = $picker.Current.BoundingRectangle; Shoot "picker-$look" ([int]$b.Left - 40) ([int]$b.Top - 40) ([int]$b.Right + 40) ([int]$b.Bottom + 40) } else { "no picker" }
  Shoot "picker-screen-$look" 0 0 $screen.Width $screen.Height
  Hold @(0x1B)
  Start-Sleep -Milliseconds 700
  # The menu, with the shortcut of the settings.
  [void][Win]::SetCursorPos(420, 240)
  Hold @(0x11, 0x12, 0x4D)
  Start-Sleep -Milliseconds 1500
  Shoot "menu-$look" 0 0 $screen.Width $screen.Height
  foreach ($name in "History", "Log") {
    $item = Find $A::RootElement $A::NameProperty $name
    if ($item) { Use $item }
    $list = Wait-Window $app.Id "*$name*"
    if ($list -and $name -eq 'Log') {
      & $program --open-link 'https://video.example/watch?v=2&utm_source=mail' | Out-Null
      Start-Sleep -Milliseconds 1200; Hold @(0x1B); Start-Sleep -Milliseconds 700
    }
    if ($list) { Shoot-Window $list "$($name.ToLower())-$look"; $list.GetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern).Close() }
    Start-Sleep -Milliseconds 600
    [void][Win]::SetCursorPos(420, 240)
    Hold @(0x11, 0x12, 0x4D)
    Start-Sleep -Milliseconds 1200
  }
  Hold @(0x1B)
  Start-Sleep -Milliseconds 300
  $memory = Get-Process -Id $app.Id
  "memory: $([int]($memory.PrivateMemorySize64 / 1MB)) MB private, $([int]($memory.WorkingSet64 / 1MB)) MB working set"
  [void][Win]::SendMessage([Win]::FindWindow("ViaretoTray", [IntPtr]::Zero), 0x16, [IntPtr]1, [IntPtr]::Zero)
  if (-not $app.WaitForExit(10000)) { "it does not end"; Stop-Process -Id $app.Id -Force }
  "ended with $($app.ExitCode)"
}

# A file with rules, opened the way of the Explorer.
if ($env:VIARETO_TRY_ALL -and (Select-String -Quiet 'ViaretoRules' crates\system\src\windows\registration.rs)) {
  $env:VIARETO_DATA_DIR = "$PWD\rulesdemo"
  New-Item -ItemType Directory -Force $env:VIARETO_DATA_DIR | Out-Null
  [IO.File]::WriteAllText("$env:VIARETO_DATA_DIR\memory.json", '{"welcomed":true}', $utf8)
  $file = "$PWD\My Rules.viareto-rules"
  & $cli rules export $file 2>&1 | ForEach-Object { "$_" }
  [IO.File]::WriteAllText($file, '{"format":"viareto-rules","version":1,"rules":[{"id":"a","name":"Work","target":{"type":"prompt"},"matchers":[{"type":"domain","values":["example.com"]}]},{"id":"b","name":"Videos","target":{"type":"prompt"},"matchers":[{"type":"domain","values":["video.example"]}]}]}', $utf8)
  & $cli default-browser set 2>&1 | ForEach-Object { "$_" }
  Start-Sleep -Seconds 3
  Get-Process SystemSettings -ErrorAction SilentlyContinue | Stop-Process -Force
  "class: $((Get-ItemProperty 'HKCU:\Software\Classes\.viareto-rules').'(default)')"
  foreach ($time in "first", "second") {
    Invoke-Item $file
    Start-Sleep -Seconds 4
    $running = Get-Process viareto -ErrorAction SilentlyContinue
    "programs: $(@($running).Count)"
    $window = Wait-Window $running[0].Id "*Settings*"
    if ($window) {
      $rule = Find $window $A::NameProperty "Work"
      "rule in the preview: $([bool]$rule)"
      Shoot-Window $window "rule-file-$time"
      Press-Key $window "cancel"
      Start-Sleep -Milliseconds 500
      $window.GetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern).Close()
    }
  }
  [void][Win]::SendMessage([Win]::FindWindow("ViaretoTray", [IntPtr]::Zero), 0x16, [IntPtr]1, [IntPtr]::Zero)
  Start-Sleep -Seconds 2
  & $cli default-browser remove 2>&1 | ForEach-Object { "$_" }
  "left: $(Test-Path 'HKCU:\Software\Classes\.viareto-rules') $(Test-Path 'HKCU:\Software\Classes\ViaretoRules')"
}

# Private and new windows of the real browsers.
if ($env:VIARETO_TRY_ALL -and (Select-String -Quiet 'if takes.new_window' apps\viareto\src\app\editor.rs)) {
  $env:VIARETO_DATA_DIR = "$PWD\privdemo"
  New-Item -ItemType Directory -Force $env:VIARETO_DATA_DIR, "$PWD\www" | Out-Null
  [IO.File]::WriteAllText("$env:VIARETO_DATA_DIR\memory.json", '{"welcomed":true}', $utf8)
  foreach ($page in "private-1", "private-2", "tab", "new") { "<title>Page $page</title><h1>$page</h1>" | Set-Content "www\$page.html" }
  $server = Start-Process python -ArgumentList "-m", "http.server", "8000", "--bind", "127.0.0.1", "--directory", "$PWD\www" -PassThru -WindowStyle Hidden
  New-Item -Force HKLM:\SOFTWARE\Policies\Microsoft\Edge | Out-Null
  Set-ItemProperty HKLM:\SOFTWARE\Policies\Microsoft\Edge HideFirstRunExperience 1 -Type DWord
  if (Test-Path "$env:LOCALAPPDATA\Google\Chrome\User Data") { New-Item -ItemType File -Force "$env:LOCALAPPDATA\Google\Chrome\User Data\First Run" | Out-Null }
  function Titles { $A::RootElement.FindAll($Scope::Children, [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -like '*Page *' -or $_.Current.Name -match 'Edge|Chrome|Firefox' } | ForEach-Object { "    '$($_.Current.Name)'" } }
  foreach ($pair in @("msedge", $edge), @("chrome", $chrome), @("firefox", $firefox)) {
    $name, $id = $pair
    "=== $name $id"
    Get-Process $name -ErrorAction SilentlyContinue | Stop-Process -Force
    Start-Sleep -Seconds 2
    $at = "http://localhost:8000"
    $rules = @{ schema_version = 1; links = @{ expand = $false }; rules = @(
      @{ id = "a"; name = "p"; target = @{ type = "private"; app = $id }; matchers = @(@{ type = "prefix"; values = @("$at/private") }) },
      @{ id = "b"; name = "n"; new_window = $true; target = @{ type = "browser"; browser = $id }; matchers = @(@{ type = "prefix"; values = @("$at/new") }) },
      @{ id = "c"; name = "t"; target = @{ type = "browser"; browser = $id }; matchers = @(@{ type = "prefix"; values = @("$at/") }) }) }
    [IO.File]::WriteAllText("$env:VIARETO_DATA_DIR\settings.json", ($rules | ConvertTo-Json -Depth 9), $utf8)
    foreach ($step in @("private-1", 14), @("tab", 8), @("new", 6), @("private-2", 6)) {
      Start-Process $program -ArgumentList "--open-link", "$at/$($step[0]).html"
      Start-Sleep -Seconds $step[1]
      "  $($step[0])"
      Titles
      if ($step[0] -like "private*") { Shoot "private-$name-$($step[0])" 0 0 $screen.Width $screen.Height }
    }
    [void][Win]::SendMessage([Win]::FindWindow("ViaretoTray", [IntPtr]::Zero), 0x16, [IntPtr]1, [IntPtr]::Zero)
    Get-Process $name -ErrorAction SilentlyContinue | Stop-Process -Force
    Start-Sleep -Seconds 1
  }
  Stop-Process -Id $server.Id -Force
}

# A browser that runs is brought to the front.
if (Select-String -Quiet 'fn bring_forward' crates\system\src\windows\ffi.rs) {
  Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class Front {
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr window, int how);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr window, StringBuilder text, int length);
  public static string Title() { var text = new StringBuilder(300); GetWindowText(GetForegroundWindow(), text, 300); return text.ToString(); }
}
"@
  $env:VIARETO_DATA_DIR = "$PWD\frontdemo"
  New-Item -ItemType Directory -Force $env:VIARETO_DATA_DIR | Out-Null
  [IO.File]::WriteAllText("$env:VIARETO_DATA_DIR\memory.json", '{"welcomed":true}', $utf8)
  New-Item -Force HKLM:\SOFTWARE\Policies\Microsoft\Edge | Out-Null
  Set-ItemProperty HKLM:\SOFTWARE\Policies\Microsoft\Edge HideFirstRunExperience 1 -Type DWord
  function Count-Windows($match) { @($A::RootElement.FindAll($Scope::Children, [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -match $match }) }
  foreach ($row in @("msedge", $edge, "Edge"), @("chrome", $chrome, "Chrome"), @("firefox", $firefox, "Firefox")) {
    $name, $id, $match = $row
    "=== $name to the front"
    Get-Process $name -ErrorAction SilentlyContinue | Stop-Process -Force
    [IO.File]::WriteAllText("$env:VIARETO_DATA_DIR\settings.json", (@{ schema_version = 1; primary = @{ type = "browser"; browser = $id } } | ConvertTo-Json -Depth 9), $utf8)
    $app = Start-Process $program -ArgumentList "--resident" -PassThru
    Start-Sleep -Seconds 3
    Start-Process $program -ArgumentList "--open-link", "viareto:start"
    Start-Sleep -Seconds 12
    $first = Count-Windows $match
    "  windows: $($first.Count), in front '$([Front]::Title())'"
    foreach ($window in $first) { [void][Front]::ShowWindow([IntPtr]$window.Current.NativeWindowHandle, 6) }
    Start-Sleep -Seconds 1
    "  minimized, in front '$([Front]::Title())'"
    Start-Process $program -ArgumentList "--open-link", "viareto:start"
    Start-Sleep -Seconds 4
    "  again: $((Count-Windows $match).Count), in front '$([Front]::Title())'"
    [void][Win]::SendMessage([Win]::FindWindow("ViaretoTray", [IntPtr]::Zero), 0x16, [IntPtr]1, [IntPtr]::Zero)
    Start-Sleep -Seconds 1
    Get-Process $name -ErrorAction SilentlyContinue | Stop-Process -Force
  }
}
exit 0
