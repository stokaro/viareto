New-Item -ItemType Directory -Force pics | Out-Null
$code = 0
cargo test -p viareto --all-features --test application 2>&1 | ForEach-Object { "$_" }
if ($LASTEXITCODE) { $code = $LASTEXITCODE }
# Into a file: a browser that Viareto started would keep a pipe open.
# Only the script itself is waited for, and for ten minutes at most.
$shots = Start-Process powershell -ArgumentList "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "probe/pictures.ps1" -PassThru -NoNewWindow -RedirectStandardOutput pics\pictures.txt -RedirectStandardError pics\pictures-errors.txt
if (-not $shots.WaitForExit(600000)) { "the pictures take too long"; Stop-Process -Id $shots.Id -Force }
Get-Content pics\pictures.txt, pics\pictures-errors.txt
$env:VIARETO_TEST_PICTURES = "$PWD\pics"
cargo test -p viareto-platform-windows --all-features --no-fail-fast 2>&1 | ForEach-Object { "$_" }
if ($LASTEXITCODE) { $code = $LASTEXITCODE }
exit $code
