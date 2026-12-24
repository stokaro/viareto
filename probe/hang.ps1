# Starts Viareto many times, asks it to end as the installer does, and shows the threads of one that stays.
$ErrorActionPreference = "Stop"
New-Item -ItemType Directory pics -Force | Out-Null
$zip = (Get-ChildItem target\package\*\*.zip | Select-Object -First 1).FullName
Expand-Archive $zip C:\trial; $folder = (Get-ChildItem C:\trial)[0].FullName; $program = "$folder\viareto.exe"
$pdb = Get-ChildItem target -Recurse -Filter viareto.pdb | Select-Object -First 1; if ($pdb) { Copy-Item $pdb.FullName $folder }
$env:VIARETO_DATA_DIR = "C:\trial-data"; New-Item -ItemType Directory C:\trial-data | Out-Null
$browser = "HKCU:\Software\Clients\StartMenuInternet\First"
New-Item "$browser\shell\open\command" -Force | Out-Null; Set-Item $browser "First"; Set-Item "$browser\shell\open\command" '"C:\Windows\System32\where.exe"'
Set-Content C:\trial-data\settings.json '{ "schema_version": 1, "primary": { "type": "browser", "browser": "First" }, "links": { "expand": false } }'
Set-Content C:\trial-data\memory.json '{ "welcomed": true }'
$cdb = "C:\Program Files (x86)\Windows Kits\10\Debuggers\x64\cdb.exe"; "cdb: $(Test-Path $cdb)"
$busy = 1..([Environment]::ProcessorCount * 2) | ForEach-Object { Start-Process powershell -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile','-Command','while ($true) {}' }
$slow = @(); $hung = 0; $end = (Get-Date).AddMinutes(22); $n = 0
while ((Get-Date) -lt $end -and $hung -lt 3) {
    $n++; if ($n -eq 60) { $busy | Stop-Process -Force; "without load from here" }
    $kind = $n % 4
    $app = Start-Process $program -PassThru -ArgumentList "--resident"; [void]$app.Handle
    $since = Get-Date
    while (-not (Test-Path C:\trial-data\run\links.sock)) { Start-Sleep -Milliseconds 20; if (((Get-Date) - $since).TotalSeconds -gt 40) { "does not start"; break } }
    if ($kind -ne 0) { Start-Process $program -ArgumentList "--open-link https://a.example/$n" }
    if ($kind -eq 2) { Start-Sleep -Milliseconds (Get-Random -Maximum 3000) }
    if ($kind -eq 3) { Start-Sleep -Milliseconds (Get-Random -Maximum 300) }
    $since = Get-Date
    $asks = Start-Process $program -PassThru -ArgumentList "--before-update"; [void]$asks.Handle; [void]$asks.WaitForExit(30000)
    $took = ((Get-Date) - $since).TotalSeconds
    $code = $asks.ExitCode
    if (-not $app.WaitForExit(6000)) {
        $hung++; "HUNG in round $n, kind $kind, the one that asks ended with $code after $took"
        & $cdb -p $app.Id -y "srv*C:\symbols*https://msdl.microsoft.com/download/symbols;$folder" -c "~*k 40; qd" 2>&1 | Select-String -NotMatch "ModLoad|^\*|^$" | Select-Object -First 400 | Out-File "pics\hang-$n.txt" -Encoding utf8
        Get-CimInstance Win32_Process -Filter "Name = 'viareto.exe'" | ForEach-Object { "  $($_.ProcessId) $($_.CommandLine)" }
        $app.Kill(); Remove-Item C:\trial-data\run -Recurse -Force -ErrorAction SilentlyContinue
    } else { $slow += $took; if ($took -gt 3) { "round $n, kind ${kind}: $took seconds, code $code, the application $($app.ExitCode)" } }
}
"rounds $n, hung $hung, longest $(($slow | Measure-Object -Maximum).Maximum), mean $(($slow | Measure-Object -Average).Average)"
