# The case of the message on a machine that has not shown one yet.
$sed = "C:\Program Files\Git\usr\bin\sed.exe"
$test = "crates/platform-windows/tests/shell.rs"
& $sed -i 's/bench.wait_for_focus("CommandButton_100");/println!("focus: {:?}", bench.probe.focused());/' $test
cargo test -q -p viareto-platform-windows --all-features --test shell --no-run 2>&1 | ForEach-Object { "$_" }
(New-Object -ComObject Shell.Application).MinimizeAll()
for ($at = 1; $at -le 3; $at++) {
  $said = cargo test -q -p viareto-platform-windows --all-features --test shell -- "a message is read" 2>&1 | ForEach-Object { "$_" }
  "cold ${at}: " + (($said | Select-String 'focus: |ok: |FAILED|left:|error\[|panicked') -join ' | ')
}
exit 0
