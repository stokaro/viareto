New-Item -ItemType Directory -Force pics | Out-Null
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
function Shoot($name) {
  $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $bitmap = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
  $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
  $graphics.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
  $bitmap.Save("$PWD\pics\$name.png")
}
(New-Object -ComObject Shell.Application).MinimizeAll()
cargo test -p viareto --all-features --no-fail-fast 2>&1 | ForEach-Object { "$_" }
$code = $LASTEXITCODE
Shoot "end"
$test = "crates/platform-windows/tests/shell.rs"
foreach ($round in "waits", "hurries") {
  if ($round -eq "hurries") { & "C:\Program Files\Git\usr\bin\sed.exe" -i '/CommandButton_100/d' $test }
  for ($at = 1; $at -le 20; $at++) {
    $said = cargo test -q -p viareto-platform-windows --all-features --test shell -- "a message is read" 2>&1 | ForEach-Object { "$_" }
    "$round ${at}: " + (($said | Select-String 'ok: |FAILED|left:|error\[|panicked') -join ' | ')
  }
}
exit $code
