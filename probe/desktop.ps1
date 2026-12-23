New-Item -ItemType Directory -Force pics | Out-Null
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
function Shoot($name) {
  $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $bitmap = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
  $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
  $graphics.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
  $bitmap.Save("$PWD\pics\$name.png")
}
$exe = "$PWD\probe\spike\target\release\winspike.exe"
$folder = Split-Path $exe
$files = Get-ChildItem $folder -File -Recurse -Include *.dll, *.exe, *.pri, *.mui, *.winmd | Where-Object FullName -notmatch '\\(build|deps|examples|incremental)\\'
"program: $((Get-Item $exe).Length) bytes, beside it: $($files.Count) files, $([math]::Round(($files | Measure-Object Length -Sum).Sum / 1MB, 1)) MB"
# What is in front of the desktop of a fresh machine.
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$root = [System.Windows.Automation.AutomationElement]::RootElement
$all = [System.Windows.Automation.Condition]::TrueCondition
function Windows { $root.FindAll('Children', $all) | ForEach-Object { "window: '$($_.Current.Name)' $($_.Current.ClassName) $((Get-Process -Id $_.Current.ProcessId).Name)" } }
Windows
# The questions of the first start are answered as a user would do it.
foreach ($i in 1..12) {
  $button = $null
  foreach ($name in 'Next', 'Accept') {
    $condition = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::NameProperty), $name
    foreach ($window in $root.FindAll('Children', $all)) {
      if ($window.Current.ClassName -ne 'Shell_TrayWnd') { $found = $window.FindFirst('Descendants', $condition); if ($found) { $button = $found } }
    }
  }
  if (-not $button) { break }
  "pressing $($button.Current.Name)"
  try { $button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke() } catch { "$_" }
  Start-Sleep 2
}
(New-Object -ComObject Shell.Application).MinimizeAll()
Windows
Start-Sleep 2
foreach ($theme in 1, 0) {
  Set-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize AppsUseLightTheme $theme
  $p = Start-Process $exe -PassThru -NoNewWindow -RedirectStandardOutput "pics\show$theme.txt" -RedirectStandardError "pics\err$theme.txt"
  Start-Sleep 12
  Shoot "show$theme"
  "exited: $($p.HasExited) $($p.ExitCode)"
  if (-not $p.HasExited) { "memory: $([math]::Round((Get-Process -Id $p.Id).WorkingSet64 / 1MB)) MB"; Stop-Process -Id $p.Id }
  Start-Sleep 1
  Get-Content "pics\show$theme.txt", "pics\err$theme.txt"
}
foreach ($i in 1..3) {
  $p = Start-Process $exe -ArgumentList time -PassThru -NoNewWindow -RedirectStandardOutput "pics\time$i.txt"
  if ($i -eq 1) { Start-Sleep -Milliseconds 2500; Shoot "time" }
  if (-not $p.WaitForExit(60000)) { "it hangs"; Stop-Process -Id $p.Id }
  Get-Content "pics\time$i.txt"
}
