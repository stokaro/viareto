$ErrorActionPreference = "Continue"
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Look {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] public struct HighContrast { public int Size; public int Flags; public string Scheme; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)] public static extern bool SystemParametersInfo(int what, int size, ref HighContrast value, int how);
  [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)] public static extern bool SystemParametersInfo(int what, int size, IntPtr value, int how);
}
"@
New-Item pics, axe -ItemType Directory -Force | Out-Null
(New-Object -ComObject Shell.Application).MinimizeAll()
Invoke-WebRequest https://github.com/microsoft/axe-windows/releases/download/v2.4.2/AxeWindowsCLI-2.4.2.zip -OutFile axe.zip
"axe " + (Get-FileHash axe.zip -Algorithm SHA256).Hash
Expand-Archive axe.zip axe -Force; Get-ChildItem axe -Recurse -Filter AxeWindowsCLI.exe | ForEach-Object { $_.FullName }
$axe = (Get-ChildItem axe -Recurse -Filter AxeWindowsCLI.exe | Select-Object -First 1).FullName
"== foreign windows"
$job = Start-Process powershell -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-Command', 'for ($i = 0; $i -lt 60; $i++) { Start-Process cmd -ArgumentList "/c", "ping -n 2 127.0.0.1 >nul"; Start-Sleep 11 }'
cargo test -p viareto-platform-windows --all-features --test shell 2>&1 | ForEach-Object { "$_" } | Select-String 'ok:|FAILED|AGAIN|panicked'
Stop-Process -Id $job.Id -Force; Start-Sleep 3
function Take($name) { cargo xtask gui-capture 2>&1 | ForEach-Object { "$_" } | Out-File pics\$name.txt; Copy-Item target\gui-capture pics\$name -Recurse; "taken $name $LASTEXITCODE" }
"== axe"
$env:VIARETO_AXE = $axe; Take "plain"; $env:VIARETO_AXE = $null
Copy-Item (Join-Path (Split-Path $axe) found) pics\axe -Recurse -ErrorAction SilentlyContinue
"== high contrast"
$value = New-Object Look+HighContrast; $value.Size = [Runtime.InteropServices.Marshal]::SizeOf($value); $value.Flags = 1; $value.Scheme = "High Contrast Black"
"set " + [Look]::SystemParametersInfo(0x43, $value.Size, [ref]$value, 3); Start-Sleep 8; Take "contrast-black"
$value.Scheme = "High Contrast White"; "set " + [Look]::SystemParametersInfo(0x43, $value.Size, [ref]$value, 3); Start-Sleep 8; Take "contrast-white"
$value.Flags = 0; "off " + [Look]::SystemParametersInfo(0x43, $value.Size, [ref]$value, 3); Start-Sleep 8
"== text"
New-Item HKCU:\Software\Microsoft\Accessibility -Force | Out-Null; Set-ItemProperty HKCU:\Software\Microsoft\Accessibility TextScaleFactor 225 -Type DWord; Start-Sleep 2; Take "text-225"
exit 0
