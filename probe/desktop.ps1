New-Item -ItemType Directory -Force pics | Out-Null
powershell -NoProfile -ExecutionPolicy Bypass -File probe/default.ps1 2>&1 | ForEach-Object { "$_" }
$env:VIARETO_TEST_PICTURES = "$PWD\pics"
cargo test -p viareto-platform-windows --all-features --no-fail-fast 2>&1 | ForEach-Object { "$_" }
exit $LASTEXITCODE
