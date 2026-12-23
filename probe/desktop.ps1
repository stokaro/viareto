New-Item -ItemType Directory -Force pics | Out-Null
$code = 0
cargo test -p viareto --all-features --test application 2>&1 | ForEach-Object { "$_" }
if ($LASTEXITCODE) { $code = $LASTEXITCODE }
# Into a file: a browser that Viareto started would keep a pipe open.
powershell -NoProfile -ExecutionPolicy Bypass -File probe/pictures.ps1 > pics\pictures.txt 2>&1
Get-Content pics\pictures.txt
$env:VIARETO_TEST_PICTURES = "$PWD\pics"
cargo test -p viareto-platform-windows --all-features --no-fail-fast 2>&1 | ForEach-Object { "$_" }
if ($LASTEXITCODE) { $code = $LASTEXITCODE }
exit $code
