New-Item -ItemType Directory -Force pics | Out-Null
(New-Object -ComObject Shell.Application).MinimizeAll()
cargo test -p viareto --all-features --no-fail-fast 2>&1 | ForEach-Object { "$_" }
$code = $LASTEXITCODE
powershell -NoProfile -ExecutionPolicy Bypass -File probe/pictures.ps1 2>&1 | ForEach-Object { "$_" }
$env:VIARETO_TEST_PICTURES = "$PWD\pics"
cargo test -p viareto-platform-windows --all-features --no-fail-fast 2>&1 | ForEach-Object { "$_" }
if ($LASTEXITCODE) { $code = $LASTEXITCODE }
exit $code
