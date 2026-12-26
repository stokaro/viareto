# Profiles of the browsers that got an entry, on a disposable machine of GitHub Actions.
New-Item pics, t -ItemType Directory -Force | Out-Null; $ProgressPreference = "SilentlyContinue"; cargo build -q -p viareto-cli
foreach ($id in $env:GET.Split(" ")) { winget install --id $id --exact --source winget --accept-source-agreements --accept-package-agreements --disable-interactivity --silent 2>&1 | Out-File t\$id.txt; if ($LASTEXITCODE -ne 0) { "$id is not installed" } }
Start-Sleep 10; if ($env:WANT -eq "x") { python probe\pale.py } else { python probe\regprof.py }; exit 0
