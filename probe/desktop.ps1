New-Item -ItemType Directory -Force pics | Out-Null
powershell -NoProfile -ExecutionPolicy Bypass -File probe/default.ps1 2>&1 | ForEach-Object { "$_" }
$code = 0
cargo test -p viareto --all-features --test application 2>&1 | ForEach-Object { "$_" }
if ($LASTEXITCODE) { $code = $LASTEXITCODE }
$env:VIARETO_TEST_PICTURES = "$PWD\pics"
cargo test -p viareto-platform-windows --all-features --no-fail-fast 2>&1 | ForEach-Object { "$_" }
if ($LASTEXITCODE) { $code = $LASTEXITCODE }
exit $code
