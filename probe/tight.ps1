# Asks a starting Viareto to end, and looks at once whether it has. First with the program from before the change, then with the new one.
$ErrorActionPreference = "Stop"
$env:VIARETO_DATA_DIR = "C:\trial-data"; New-Item -ItemType Directory C:\trial-data -Force | Out-Null
$browser = "HKCU:\Software\Clients\StartMenuInternet\First"
New-Item "$browser\shell\open\command" -Force | Out-Null; Set-Item $browser "First"; Set-Item "$browser\shell\open\command" '"C:\Windows\System32\where.exe"'
Set-Content C:\trial-data\settings.json '{ "schema_version": 1, "primary": { "type": "browser", "browser": "First" }, "links": { "expand": false } }'
Set-Content C:\trial-data\memory.json '{ "welcomed": true }'
foreach ($which in "old", "new", "old", "new") {
    $program = (Get-ChildItem "C:\$which" -Recurse -Filter viareto.exe | Select-Object -First 1).FullName
    $early = 0; $hung = 0; $n = 0; $codes = @{}; $longest = 0
    while ($n -lt 300) {
        $n++
        $app = [Diagnostics.Process]::Start([Diagnostics.ProcessStartInfo]@{ FileName = $program; Arguments = "--resident"; UseShellExecute = $false })
        Start-Sleep -Milliseconds (0, 50, 200, 500)[$n % 4]
        $asks = [Diagnostics.Process]::Start([Diagnostics.ProcessStartInfo]@{ FileName = $program; Arguments = "--before-update"; UseShellExecute = $false })
        [void]$asks.WaitForExit(30000); $codes["$($asks.ExitCode)"]++
        $watch = [Diagnostics.Stopwatch]::StartNew()
        if (-not $app.WaitForExit(0)) { $early++; if (-not $app.WaitForExit(6000)) { $hung++; $app.Kill() }; $longest = [Math]::Max($longest, $watch.ElapsedMilliseconds) }
    }
    "${which}: rounds $n, still there right after $early, hung $hung, the longest $longest ms, codes $($codes.Keys -join ',')"
}
