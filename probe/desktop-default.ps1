powershell -NoProfile -ExecutionPolicy Bypass -File probe/default.ps1 2>&1 | ForEach-Object { "$_" }
exit 0
