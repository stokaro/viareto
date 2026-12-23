# A new machine of GitHub can still show the first setup of Windows, which
# covers the screen and keeps the keyboard. Nobody will answer it, so it goes.
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Front {
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
}
"@
function Front {
  $id = 0
  [void][Front]::GetWindowThreadProcessId([Front]::GetForegroundWindow(), [ref]$id)
  if ($id) { Get-Process -Id $id -ErrorAction SilentlyContinue }
}
$policy = "HKLM:\SOFTWARE\Policies\Microsoft\Windows\OOBE"
New-Item $policy -Force | Out-Null
Set-ItemProperty $policy DisablePrivacyExperience 1 -Type DWord
Get-Process | Where-Object { $_.MainWindowTitle } | Format-Table Id, ProcessName, MainWindowTitle -AutoSize | Out-String -Width 200
for ($at = 0; $at -lt 10; $at++) {
  $front = Front
  "in front: $($front.ProcessName) $($front.Id) '$($front.MainWindowTitle)'"
  $setup = Get-Process WWAHost, UserOOBEBroker, CloudExperienceHost* -ErrorAction SilentlyContinue
  if (-not $setup) { break }
  $setup | ForEach-Object { "stopping $($_.ProcessName) $($_.Id)"; Stop-Process -Id $_.Id -Force }
  Start-Sleep -Seconds 2
}
exit 0
