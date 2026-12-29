# Windows 11 can install this special development identity without a
# certificate. Never change registration on a developer's desktop.
$ErrorActionPreference = 'Stop'
if ($env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:RUNNER_OS -ne 'Windows' -or
    $env:VIARETO_TEST_SCREEN -ne '1' -or $env:TARGET -ne 'aarch64-pc-windows-msvc' -or
    [Environment]::OSVersion.Version.Build -lt 22000) {
    throw 'The packaged share test needs a disposable Windows 11 runner.'
}

# Share windows can have an empty title. Find the test label only inside a
# Windows share host, then use its action. Never send input to the desktop.
function Invoke-TestTarget {
    $root = [Windows.Automation.AutomationElement]::RootElement
    $any = [Windows.Automation.Condition]::TrueCondition
    $label = 'Viareto (development)'
    $target = [Windows.Automation.PropertyCondition]::new(
        [Windows.Automation.AutomationElement]::NameProperty, $label)
    $hosts = @('ShareHost', 'SharePicker', 'ShareExperienceHost', 'ShellExperienceHost',
        'ShellHost', 'ApplicationFrameHost')
    $walker = [Windows.Automation.TreeWalker]::ControlViewWalker
    $seen = @{}
    $end = (Get-Date).AddSeconds(25)
    do {
        $buttons = @{}
        foreach ($window in $root.FindAll([Windows.Automation.TreeScope]::Children, $any)) {
            try {
                $hostProcess = Get-Process -Id $window.Current.ProcessId -ErrorAction SilentlyContinue
                if (!$hostProcess) { continue }
                if (!$window.Current.IsOffscreen) { $seen[$hostProcess.ProcessName] = $true }
                if ($hostProcess.ProcessName -notin $hosts) { continue }
                $entries = $window.FindAll([Windows.Automation.TreeScope]::Descendants, $target)
                foreach ($entry in $entries) {
                    # Some XAML lists expose the name on the text inside an
                    # unnamed button. Stop at any other name or a window.
                    $item = $entry
                    for ($level = 0; $item -and $level -lt 4; $level++) {
                        $control = $item.Current
                        if ($control.Name -and $control.Name -cne $label) { break }
                        $seen[$control.ControlType.ProgrammaticName] = $true
                        if ($control.ControlType -eq [Windows.Automation.ControlType]::Window) { break }
                        if ($control.ControlType -in [Windows.Automation.ControlType]::Button,
                            [Windows.Automation.ControlType]::ListItem) {
                            if (!$control.IsOffscreen -and $control.IsEnabled) {
                                $buttons[($item.GetRuntimeId() -join '.')] = $item
                            }
                            break
                        }
                        $item = $walker.GetParent($item)
                    }
                }
            } catch [Windows.Automation.ElementNotAvailableException] {
                continue
            }
        }
        if ($buttons.Count -gt 1) { throw 'Ambiguous test share target.' }
        if ($buttons.Count -eq 1) {
            $button = @($buttons.Values)[0]
            $activate = $button.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern)
            $activate.Invoke()
            return
        }
        Start-Sleep -Milliseconds 300
    } while ((Get-Date) -lt $end)
    throw "No development target in the share dialog. Observed $($seen.Keys -join ', ')."
}

function Send-TestBatch([string]$mode, [string[]]$expected) {
    $done = Join-Path $work $mode
    $source = Start-Process $sender -ArgumentList "share-to-package $mode ""$done""" -PassThru
    try {
        [void]$source.Handle
        Invoke-TestTarget
        $end = (Get-Date).AddSeconds(20)
        do {
            Start-Sleep -Milliseconds 300
            if (Test-Path "$work\log") {
                $received = @(Get-Content "$work\log")
                if ($received.Count -ge $expected.Count) { break }
            }
        } while ((Get-Date) -lt $end)
        Start-Sleep -Seconds 1
        if (!(Test-Path "$work\log")) { throw "The browser received no links for $mode." }
        $links = @(Get-Content "$work\log")
        if (($links -join ',') -cne ($expected -join ',')) {
            throw "Wrong delivery count or order for $mode."
        }
        Write-Output "Delivered $mode through the share rule."
    } catch {
        if (Test-Path "$done.png") {
            $kept = "target\package\$env:TARGET\kept"
            [void](New-Item -ItemType Directory -Force -Path $kept)
            Copy-Item "$done.png" "$kept\share-$mode.png"
        }
        throw
    } finally {
        Set-Content $done 'done'
        if (!$source.WaitForExit(10000) -or $source.ExitCode -ne 0) { throw "The $mode sender failed." }
    }
}

function Test-ShareDelivery {
    Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
    $sender = (Resolve-Path "target\$env:TARGET\debug\viareto-shell-test.exe").Path
    $artifacts = cargo test --locked --target $env:TARGET -p viareto --all-features --test application --no-run --message-format json
    if ($LASTEXITCODE -ne 0) { throw 'The test browser did not build.' }
    $program = @($artifacts | ForEach-Object { $_ | ConvertFrom-Json } | Where-Object {
        $_.target.name -ceq 'application' -and $_.executable
    })
    if ($program.Count -ne 1) { throw 'Expected one test browser executable.' }
    $data = "$env:APPDATA\Viareto"
    $key = 'Software\Clients\StartMenuInternet\Waterfox'
    $user = [Microsoft.Win32.Registry]::CurrentUser
    if ((Test-Path $data) -or $user.OpenSubKey($key) -or (Get-Process viareto -ErrorAction SilentlyContinue)) {
        throw 'The share test requires an unused account.'
    }
    $work = New-Item -ItemType Directory -Path (Join-Path $env:RUNNER_TEMP ([guid]::NewGuid().ToString()))
    $madeData = $false
    try {
        # The existing application test executable writes its arguments to
        # a local file when run under this name. It never visits the URLs.
        Copy-Item $program[0].executable "$work\fake browser.exe"
        $user.CreateSubKey($key).SetValue('', 'Viareto Test Browser')
        $user.CreateSubKey("$key\shell\open\command").SetValue('', """$work\fake browser.exe""")
        [void](New-Item -ItemType Directory -Path $data)
        $madeData = $true
        Set-Content "$data\memory.json" '{ "welcomed":true }' -Encoding Ascii
        Set-Content "$data\settings.json" -Encoding Ascii -Value @'
{
  "schema_version": 1,
  "primary": { "type": "prompt" },
  "links": { "expand": false },
  "rules": [{
    "id": "test", "name": "Only shared links",
    "matchers": [{ "type": "channel", "values": ["share"] }],
    "target": { "type": "browser", "browser": "Waterfox" }
  }]
}
'@
        $one = 'https://one.example/share'
        Send-TestBatch 'one' @($one)
        $resident = @(Get-Process viareto -ErrorAction SilentlyContinue | Where-Object {
            $_.Path -eq "$($package.InstallLocation)\viareto.exe"
        })
        if ($resident.Count -ne 1) { throw 'Expected one packaged instance after the cold start.' }
        Send-TestBatch 'pair' @($one, 'https://two.example/share', 'https://three.example/share')
        if ($resident[0].HasExited) { throw 'The packaged instance did not stay open.' }
    } finally {
        Get-Process viareto -ErrorAction SilentlyContinue | Where-Object {
            $_.Path -eq "$($package.InstallLocation)\viareto.exe"
        } | Stop-Process -Force
        $user.DeleteSubKeyTree($key, $false)
        if ($madeData) { Remove-Item -LiteralPath $data -Recurse -Force }
        Remove-Item -LiteralPath $work.FullName -Recurse -Force
    }
}

$name = 'Viareto.Development'
$file = "target\msix\$env:TARGET\Viareto-Development-arm64.msix"
if (Get-AppxPackage -Name $name) { throw 'The development package is already installed.' }

try {
    Add-AppxPackage -Path $file -AllowUnsigned
    $package = Get-AppxPackage -Name $name
    if (!$package -or $package.Architecture -ne 'Arm64' -or
        !$package.Publisher.EndsWith('OID.2.25.311729368913984317654407730594956997722=1')) {
        throw 'Unexpected development identity.'
    }
    $manifest = Get-AppxPackageManifest -Package $package.PackageFullName
    $app = $manifest.Package.Applications.Application
    $extension = @($app.Extensions.Extension | Where-Object Category -eq 'windows.shareTarget')
    if ($app.Executable -cne 'viareto.exe' -or $extension.Count -ne 1 -or
        ($extension[0].ShareTarget.DataFormat -join ',') -cne 'WebLink,Uri,Text') {
        throw 'The installed application does not declare the expected share formats.'
    }
    Write-Output 'Installed the test MSIX and found the three share formats.'
    Test-ShareDelivery
} finally {
    $installed = Get-AppxPackage -Name $name
    if ($installed -and $installed.Publisher.EndsWith('OID.2.25.311729368913984317654407730594956997722=1')) {
        Remove-AppxPackage -Package $installed.PackageFullName
    }
}
if (Get-AppxPackage -Name $name) { throw 'The development package is still registered.' }
Write-Output 'Removed the test MSIX.'
