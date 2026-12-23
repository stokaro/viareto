New-Item -ItemType Directory -Force pics | Out-Null
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
function Shoot($name) {
  $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $bitmap = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
  $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
  $graphics.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
  $bitmap.Save("$PWD\pics\$name.png")
}
$theme = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"
(New-Object -ComObject Shell.Application).MinimizeAll()
$env:VIARETO_TEST_PICTURES = "$PWD\pics"
if ($env:ONLY) { cargo test -p viareto-platform-windows --all-features --test shell -- $env:ONLY 2>&1 | ForEach-Object { "$_" }; exit 0 }
cargo test -p viareto-platform-windows --all-features --no-fail-fast 2>&1 | ForEach-Object { "$_" }
$code = $LASTEXITCODE
Shoot "end"
foreach ($look in "light", "dark") {
  $light = [int]($look -eq "light")
  Set-ItemProperty $theme AppsUseLightTheme $light
  Set-ItemProperty $theme SystemUsesLightTheme $light
  cargo test -q -p viareto-platform-windows --all-features --test shell -- pictures "$PWD\pics" $look 2>&1 | ForEach-Object { "$_" }
}
exit $code
