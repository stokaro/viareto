New-Item -ItemType Directory -Force pics | Out-Null
"with the change"
cargo test -p viareto-system --all-features --test launch_windows 2>&1 | ForEach-Object { "$_" }
$code = $LASTEXITCODE
"without the change"
$file = "crates\system\src\windows\mod.rs"
(Get-Content $file -Raw).Replace("    ffi::keep_streams();`n", "") | Set-Content -NoNewline $file
cargo test -p viareto-system --all-features --test launch_windows 2>&1 | ForEach-Object { "$_" }
"without it the test ends with $LASTEXITCODE"
exit $code
