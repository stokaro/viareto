# What the folder of all apps says about web apps of Chrome and Edge.
$ErrorActionPreference = "Continue"
New-Item site\app -ItemType Directory -Force | Out-Null
'<!doctype html><title>Chat start</title><link rel="manifest" href="/app/manifest.json">' | Set-Content site\app\index.html
'{"name":"Test Chat","short_name":"Chat","start_url":"/app/index.html","scope":"/app/","display":"standalone","icons":[{"src":"/app/192.png","sizes":"192x192","type":"image/png"},{"src":"/app/512.png","sizes":"512x512","type":"image/png"}]}' | Set-Content site\app\manifest.json
Add-Type -AssemblyName System.Drawing
foreach ($n in 192, 512) { $b = New-Object Drawing.Bitmap $n, $n; $g = [Drawing.Graphics]::FromImage($b); $g.Clear([Drawing.Color]::Teal); $b.Save("$PWD\site\app\$n.png", [Drawing.Imaging.ImageFormat]::Png) }
$server = Start-Process python -ArgumentList "-m", "http.server", "8080", "--bind", "127.0.0.1", "--directory", "site" -PassThru -WindowStyle Hidden -RedirectStandardError site.log -RedirectStandardOutput site.out
foreach ($key in "HKLM:\SOFTWARE\Policies\Google\Chrome", "HKLM:\SOFTWARE\Policies\Microsoft\Edge") { New-Item $key -Force | Out-Null
  Set-ItemProperty $key WebAppInstallForceList '[{"url":"http://localhost:8080/app/index.html","default_launch_container":"window","create_desktop_shortcut":true}]'
  Set-ItemProperty $key HideFirstRunExperience 1 -Type DWord }
$chrome = "C:\Program Files\Google\Chrome\Application\chrome.exe"; $edge = "C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"
foreach ($browser in $chrome, $edge) { Start-Process $browser -ArgumentList "--no-first-run", "--no-default-browser-check", "about:blank" }
Start-Sleep 45
# A second profile with the same app.
Start-Process $chrome -ArgumentList "--no-first-run", "--profile-directory=`"Profile 2`"", "about:blank"; Start-Sleep 25
function Apps { $folder = (New-Object -ComObject Shell.Application).NameSpace("shell:AppsFolder")
  foreach ($item in $folder.Items()) { "  $($item.Name) | $($item.Path)"
    foreach ($p in "System.Link.TargetParsingPath", "System.Link.Arguments", "System.AppUserModel.ID", "System.AppUserModel.PackageFamilyName") { $v = $item.ExtendedProperty($p); if ($v) { "      $p = $v" } } } }
"== apps"; $time = Measure-Command { $all = Apps }; $all; "  took $($time.TotalMilliseconds) ms"
"== one app"; Measure-Command { $one = (New-Object -ComObject Shell.Application).NameSpace("shell:AppsFolder").ParseName(($all | Select-String "Test Chat \| (.*)" | Select-Object -First 1).Matches[0].Groups[1].Value) } | ForEach-Object { "  $($_.TotalMilliseconds) ms" }; "  $($one.Name) $($one.Path)"
"== shortcuts"; foreach ($place in "$env:APPDATA\Microsoft\Windows\Start Menu\Programs", [Environment]::GetFolderPath("Desktop")) { Get-ChildItem $place -Recurse -Filter "*Chat*.lnk" | ForEach-Object { $l = (New-Object -ComObject WScript.Shell).CreateShortcut($_.FullName); "  $($_.FullName)"; "    $($l.TargetPath) $($l.Arguments)" } }
Stop-Process -Id $server.Id
exit 0
