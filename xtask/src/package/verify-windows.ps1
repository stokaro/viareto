# Installs, uses, upgrades and removes the package for Windows, and looks into
# the archive. It changes the account that runs it, so it is only for a machine
# that is thrown away.
#
# Each line "ok WHAT" or "FAILED WHAT" is one check. Lines after "FAILED" say why.
param(
    [string]$Package,
    # The same with a lower version and the file older.txt.
    [string]$Older,
    [string]$Archive,
    # The values of the registration, as the program writes them.
    [string]$Registration,
    [string]$Version,
    # The rules for the links.
    [string]$Settings,
    # The folder for what explains a failure.
    [string]$Kept
)
$ErrorActionPreference = "Stop"
$number = $Version -replace "[-+].*"
$folder = "$env:LOCALAPPDATA\Programs\Viareto"
$program = "$folder\viareto.exe"
$entry = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Viareto.lnk"
$data = "$env:APPDATA\Viareto"
$run = "Software\Microsoft\Windows\CurrentVersion\Run"
$browsers = "Software\Clients\StartMenuInternet"
$work = Join-Path ([IO.Path]::GetTempPath()) ("viareto-" + [guid]::NewGuid())
[void](New-Item -ItemType Directory $work)
$log = "$work\links.txt"
$user = [Microsoft.Win32.Registry]::CurrentUser

"system $((Get-CimInstance Win32_OperatingSystem).Caption) $([Environment]::OSVersion.Version) $env:PROCESSOR_ARCHITECTURE"

# The first failure is the one to look at.
function Keep {
    if (Test-Path "$Kept\screen.png") { return }
    try {
        Add-Type -AssemblyName System.Drawing, System.Windows.Forms
        $area = [Windows.Forms.SystemInformation]::VirtualScreen
        $picture = New-Object Drawing.Bitmap $area.Width, $area.Height
        [Drawing.Graphics]::FromImage($picture).CopyFromScreen($area.Location, [Drawing.Point]::Empty, $area.Size)
        $picture.Save("$Kept\screen.png")
        Copy-Item $log, $data $Kept -Recurse -ErrorAction SilentlyContinue
    } catch {
        "    no picture: $($_.Exception.Message)"
    }
}
function Step([string]$what, [scriptblock]$check) {
    try {
        [void](& $check)
        "ok $what"
    } catch {
        "FAILED $what"
        ($_.Exception.Message -split "`r?`n") | ForEach-Object { "    $_" }
        Keep
    }
}
function Is($found, $wanted, [string]$what = "it") {
    if ("$found" -cne "$wanted") { throw "$what is `"$found`" and not `"$wanted`"" }
}
function Wait-For([string]$what, [scriptblock]$check, [int]$seconds = 30) {
    $end = (Get-Date).AddSeconds($seconds)
    while (-not (& $check)) {
        if ((Get-Date) -gt $end) { throw "after $seconds seconds: $what" }
        Start-Sleep -Milliseconds 200
    }
}
function Value([string]$key, [string]$name) {
    $open = $user.OpenSubKey($key)
    if ($null -eq $open) { return $null }
    try { return $open.GetValue($name, $null) } finally { $open.Close() }
}
function Msi([string]$what, [string]$file, [string]$more = "") {
    $report = "$work\msi.txt"
    # With -Wait it would also wait for the Viareto that comes back.
    $done = Start-Process msiexec -PassThru -ArgumentList "$what `"$file`" /qn /norestart /l*v `"$report`" $more"
    # Without this, PowerShell forgets the exit code.
    [void]$done.Handle
    if (-not $done.WaitForExit(300000)) {
        throw "msiexec does not end`n" + ((Get-Content $report -Tail 25) -join "`n")
    }
    if ($done.ExitCode -ne 0) {
        $lines = Get-Content $report
        $at = ($lines | Select-String "Return value 3" | Select-Object -First 1).LineNumber
        if (-not $at) { $at = $lines.Count }
        throw "msiexec ended with $($done.ExitCode)`n" + (($lines[([Math]::Max(0, $at - 25))..($at - 1)]) -join "`n")
    }
}
# What Settings has under Installed apps.
function Listed {
    foreach ($hive in "HKCU:", "HKLM:") {
        Get-ChildItem "$hive\Software\Microsoft\Windows\CurrentVersion\Uninstall" -ErrorAction SilentlyContinue |
            Get-ItemProperty | Where-Object DisplayName -eq "Viareto"
    }
}
function Running([string]$path = $program) {
    @(Get-Process viareto -ErrorAction SilentlyContinue | Where-Object Path -eq $path)
}
function Settings-In([string]$to) {
    [void](New-Item -ItemType Directory $to)
    $text = (Get-Content $Settings -Raw).Replace("@SECOND@", "Second").Replace("@GONE@", "Gone")
    $chosen = $text | ConvertFrom-Json
    $chosen.primary.browser = "First"
    Set-Content "$to\settings.json" ($chosen | ConvertTo-Json -Depth 10)
    Set-Content "$to\memory.json" '{ "welcomed": true }'
}
function Links { if (Test-Path $log) { @(Get-Content $log) } else { @() } }
function Arrives([string]$link, [string]$in = "First") {
    Wait-For "$link is not in the browser $in, but there is: $(Links)" { (Links) -contains "$in $link" }
}
function Open([string]$with, [string]$link, [string]$in = "First") {
    Start-Process $with -ArgumentList "--open-link `"$link`""
    Arrives $link $in
}
function Click([string]$link, [string]$in = "First") {
    # The way of a click: Windows puts the link into the registered command.
    $command = (Value "Software\Classes\ViaretoURL\shell\open\command" "").Replace("%1", $link)
    Is $command "`"$program`" --open-link `"$link`"" "the command"
    Open $program $link $in
}
function Is-Registered {
    foreach ($value in (Get-Content $Registration -Raw | ConvertFrom-Json)) {
        $key, $name, $text = $value
        $text = $text.Replace("@PROGRAM@", $program).Replace("@FOLDER@", $folder)
        Is (Value $key $name) $text "$key, `"$name`""
    }
}
function Is-Installed([string]$version) {
    $listed = @(Listed)
    Is $listed.Count 1 "the number of entries"
    Is $listed[0].DisplayVersion $version "the version"
    Is $listed[0].Publisher "Stokaro" "the publisher"
    $installer = New-Object -ComObject WindowsInstaller.Installer
    $icon = $installer.GetType().InvokeMember("ProductInfo", "GetProperty", $null, $installer,
        @($listed[0].PSChildName, "ProductIcon"))
    $icon = [Environment]::ExpandEnvironmentVariables($icon)
    if (-not $icon -or -not (Test-Path $icon)) { throw "it has no icon at `"$icon`"" }
    foreach ($file in $program, "$folder\viareto-cli.exe", "$folder\Viareto.ico",
        "$folder\Microsoft.UI.Xaml.Controls.dll",
        "$folder\windows-app-sdk-license.txt", "$folder\About\LICENSE", "$folder\About\NOTICE",
        "$folder\About\licenses\PolyForm-Strict-1.0.0.txt", "$folder\About\licenses\dependencies.md",
        "$folder\About\BUILD-INFO.json", $entry) {
        if (-not (Test-Path $file)) { throw "$file is missing" }
    }
    $target = (New-Object -ComObject WScript.Shell).CreateShortcut($entry).TargetPath
    Is $target $program "the entry in the Start menu"
}
function Is-Removed {
    $still = Get-CimInstance Win32_Process -Filter "Name = 'viareto.exe'" |
        ForEach-Object { "$($_.ProcessId) since $($_.CreationDate), $($_.ThreadCount) threads: $($_.CommandLine)" }
    if ((Running).Count) { throw "at $(Get-Date) this runs: " + ($still -join "`n") }
    Is @(Listed).Count 0 "the number of entries"
    foreach ($file in $folder, $entry, "$env:LOCALAPPDATA\Viareto") {
        if (Test-Path $file) { throw "$file is still there: $(Get-ChildItem $file -Recurse -Name)" }
    }
    Is (Value $run "Viareto") $null "the start at login"
    Is (Value "Software\RegisteredApplications" "Viareto") $null "the registered application"
    foreach ($parent in "Software", "Software\Classes", "Software\Clients\StartMenuInternet") {
        $open = $user.OpenSubKey($parent)
        if ($null -eq $open) { continue }
        $left = @($open.GetSubKeyNames() | Where-Object { $_ -match "viareto|stokaro" })
        if ($left) { throw "$parent still has $left" }
    }
}

Step "the archive has both programs with their description" {
    Expand-Archive $Archive "$work\archive"
    $script:portable = (Get-ChildItem "$work\archive").FullName
    foreach ($name in "viareto", "viareto-cli") {
        $about = (Get-Item "$portable\$name.exe").VersionInfo
        Is $about.ProductName "Viareto" "the product"
        Is $about.CompanyName "Stokaro" "the publisher"
        Is $about.ProductVersion $Version "the version"
    }
    Is (Get-Item "$portable\viareto.exe").VersionInfo.FileDescription "Viareto" "the description"
    Is ((& "$portable\viareto-cli.exe" --version) -split " ")[-1] $Version "the answer"
}
Step "two browsers for the check" {
    Add-Type -OutputType WindowsApplication -OutputAssembly "$work\browser.exe" -TypeDefinition @'
        public static class Browser {
            public static void Main(string[] links) {
                string program = System.Reflection.Assembly.GetEntryAssembly().Location;
                string log = System.IO.Path.Combine(System.IO.Path.GetDirectoryName(program), "links.txt");
                string name = System.IO.Path.GetFileNameWithoutExtension(program);
                // The other browser may write just now.
                using (var turn = new System.Threading.Mutex(false, "ViaretoTestBrowser")) {
                    turn.WaitOne();
                    foreach (string link in links) System.IO.File.AppendAllText(log, name + " " + link + "\n");
                    turn.ReleaseMutex();
                }
            }
        }
'@
    foreach ($name in "First", "Second") {
        Copy-Item "$work\browser.exe" "$work\$name.exe"
        $user.CreateSubKey("$browsers\$name").SetValue("", "Viareto Test Browser $name")
        $user.CreateSubKey("$browsers\$name\shell\open\command").SetValue("", "`"$work\$name.exe`"")
    }
}
Step "the program in the archive opens a link without an installation" {
    $env:VIARETO_DATA_DIR = "$work\data"
    try {
        Settings-In $env:VIARETO_DATA_DIR
        Open "$portable\viareto.exe" "https://a.example/portable"
        $alone = @(Running "$portable\viareto.exe")
        Is $alone.Count 1 "the number of running programs"
        Start-Process "$portable\viareto.exe" --before-update -Wait
        if (-not $alone[0].HasExited) { throw "it does not end" }
        Is (Links).Count 1 "the number of links"
        Remove-Item $log
    } finally {
        $env:VIARETO_DATA_DIR = $null
    }
}

Step "an older build installs" { Settings-In $data; Msi "/i" $Older }
Step "it is among the installed apps" {
    Is-Installed "0.0.1"
    if (-not (Test-Path "$folder\older.txt")) { throw "older.txt is missing" }
}
Step "it is registered as the program registers itself" { Is-Registered }
Step "a click starts it and opens the link" { Click "https://a.example/first" }
$since = Get-Date
Step "the next link opens" { Click "https://a.example/second" }
Step "a rule opens a link in the second browser" { Click "https://wiki.second.example/" "Second" }
Step "two links at once open" {
    Start-Process $program -ArgumentList "--open-link https://a.example/one"
    Start-Process $program -ArgumentList "--open-link https://second.example/two"
    Arrives "https://a.example/one"
    Arrives "https://second.example/two" "Second"
}
Step "without its browser, a link opens in the primary one" { Click "https://gone.example/" }
Step "one application, and no link twice" {
    Is (Running).Count 1 "the number of running programs"
    Is (Links).Count 6 "the number of links"
}
$atLogin = "`"$program`" --resident"
$user.CreateSubKey($run).SetValue("Viareto", $atLogin)
$before = (Get-FileHash "$data\settings.json").Hash

# Windows starts a program again only when it ran for a minute.
Start-Sleep -Seconds ([Math]::Max(0, 65 - ((Get-Date) - $since).TotalSeconds))
$old = (Running).Id
Step "the new build takes the place of the running one" { Msi "/i" $Package }
Step "it is there once, without the files of the old one" {
    Is-Installed $number
    if (Test-Path "$folder\older.txt") { throw "older.txt is still there" }
}
Step "the registration, the settings and the start at login stay" {
    Is-Registered
    Is (Value $run "Viareto") $atLogin "the start at login"
    Is (Get-FileHash "$data\settings.json").Hash $before "the hash of the settings"
}
Step "the application comes back" {
    Wait-For "it does not run" { (Running).Count -eq 1 }
    if ((Running).Id -eq $old) { throw "the old one still runs" }
}
Step "a link opens after the upgrade" { Click "https://a.example/third" }
Step "one application after the upgrade" {
    Is (Running).Count 1 "the number of running programs"
    Is (Links).Count 7 "the number of links"
}

Step "remove" { Msi "/x" $Package }
Step "nothing but the settings is left" {
    Is-Removed
    Is (Get-FileHash "$data\settings.json").Hash $before "the hash of the settings"
}
Step "install once more" { Msi "/i" $Package }
Step "a link opens with the settings from before" { Click "https://a.example/fourth" }
Step "remove with the settings" { Msi "/x" $Package "DELETESETTINGS=1" }
Step "nothing is left" {
    Is-Removed
    if (Test-Path $data) { throw "still there: $(Get-ChildItem $data -Recurse -Name)" }
}

foreach ($name in "First", "Second") { $user.DeleteSubKeyTree("$browsers\$name", $false) }
Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue
