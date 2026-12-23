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
(New-Object -ComObject Shell.Application).MinimizeAll()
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
