# What kind of desktop a runner has.
New-Item -ItemType Directory -Force pics | Out-Null
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$os = Get-CimInstance Win32_OperatingSystem
"$($os.Caption) $($os.Version) $($os.OSArchitecture)"
"interactive: $([Environment]::UserInteractive), session: $((Get-Process -Id $PID).SessionId)"
"station: $([System.Windows.Forms.SystemInformation]::UserInteractive) screen: $([System.Windows.Forms.Screen]::PrimaryScreen.Bounds)"
Get-Process explorer, dwm, ShellExperienceHost, StartMenuExperienceHost -ErrorAction SilentlyContinue | Format-Table Name, Id, SessionId
query session
Get-AppxPackage *WindowsAppRuntime* | Format-Table Name, Version, Architecture
Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize | Format-List AppsUseLightTheme, SystemUsesLightTheme, EnableTransparency
$notepad = Start-Process notepad -PassThru
Start-Sleep 5
$bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$bitmap = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
$graphics = [System.Drawing.Graphics]::FromImage($bitmap)
$graphics.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
$bitmap.Save("$PWD\pics\desktop.png")
