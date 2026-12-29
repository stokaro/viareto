# Windows 11 can install this special development identity without a
# certificate. Never change registration on a developer's desktop.
$ErrorActionPreference = 'Stop'
if ($env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:RUNNER_OS -ne 'Windows' -or
    $env:VIARETO_TEST_SCREEN -ne '1' -or $env:TARGET -ne 'aarch64-pc-windows-msvc' -or
    [Environment]::OSVersion.Version.Build -lt 22000) {
    throw 'The packaged share test needs a disposable Windows 11 runner.'
}

# Require one invokable entry for this exact development package.
# Never send desktop clicks or keys and never pick a neighboring entry.
function Test-TargetName([string]$title) {
    $text = ($title -replace '\s+', ' ').Trim()
    return $text -cin @('Viareto (development)', 'Share with Viareto (development)',
        'Share using Viareto (development)')
}

function Invoke-TestTarget([string]$mode) {
    $root = [Windows.Automation.AutomationElement]::RootElement
    $invoke = [Windows.Automation.InvokePattern]::Pattern
    $items = [Windows.Automation.PropertyCondition]::new(
        [Windows.Automation.AutomationElement]::ControlTypeProperty,
        [Windows.Automation.ControlType]::ListItem)
    $end = (Get-Date).AddSeconds(30)
    $attempt = 0
    do {
        $attempt++
        $windows = @(foreach ($process in Get-Process -Name explorer) {
            $shell = [Windows.Automation.PropertyCondition]::new(
                [Windows.Automation.AutomationElement]::ProcessIdProperty, $process.Id)
            $root.FindAll([Windows.Automation.TreeScope]::Children, $shell)
        })
        $seen = 0
        foreach ($window in $windows) {
            # In Windows 11 the share sheet belongs to Explorer. Inspect
            # only list items, never every control in every shell window.
            $buttons = @{}
            try {
                $entries = $window.FindAll([Windows.Automation.TreeScope]::Descendants, $items)
                foreach ($entry in $entries) {
                    $seen++
                    $control = $entry.Current
                    if (!(Test-TargetName $control.Name)) { continue }
                    $action = $null
                    if ($control.IsEnabled -and !$control.IsOffscreen -and
                        $entry.TryGetCurrentPattern($invoke, [ref]$action)) {
                        $buttons[($entry.GetRuntimeId() -join '.')] = $action
                    }
                }
            } catch [Windows.Automation.ElementNotAvailableException] {
                continue
            }
            if ($buttons.Count -gt 1) { throw 'Ambiguous test share target.' }
            if ($buttons.Count -eq 1) {
                # Stop looking as soon as the sheet offers the test package.
                # If invocation fails, never retry a possibly delivered share.
                Write-Output "Invoking the development list item for $mode on attempt $attempt."
                $activate = @($buttons.Values)[0]
                $activate.Invoke()
                Write-Output "Invoked the development target for $mode."
                return
            }
        }
        if ($attempt -eq 1) {
            Write-Output "Examined $seen list items in $($windows.Count) shell windows for $mode."
        }
        Start-Sleep -Milliseconds 300
    } while ((Get-Date) -lt $end)
    throw "No development target in the $mode share dialog after $attempt attempts."
}

function Send-TestBatch([string]$mode, [string[]]$expected) {
    $done = Join-Path $work $mode
    $source = Start-Process $sender -ArgumentList "share-to-package $mode ""$done""" -PassThru
    $failed = $false
    try {
        [void]$source.Handle
        # The previous sheet may still be closing. Wait until the new
        # sender has pumped events and taken its own diagnostic picture.
        $ready = (Get-Date).AddSeconds(10)
        while (!(Test-Path "$done.png") -and (Get-Date) -lt $ready) {
            if ($source.HasExited) { throw "The $mode sender ended before sharing." }
            Start-Sleep -Milliseconds 200
        }
        Write-Output "Looking for the $mode share target."
        Invoke-TestTarget $mode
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
        $failed = $true
        if (Test-Path "$done.png") {
            $kept = "target\package\$env:TARGET\kept"
            [void](New-Item -ItemType Directory -Force -Path $kept)
            Copy-Item "$done.png" "$kept\share-$mode.png"
        }
        throw
    } finally {
        Set-Content $done 'done'
        $exited = $source.WaitForExit(10000)
        if (!$exited) {
            Stop-Process -InputObject $source -Force -ErrorAction SilentlyContinue
        }
        if (!$exited -or $source.ExitCode -ne 0) {
            if (!$failed) { throw "The $mode sender failed." }
            Write-Warning "The $mode sender also failed during cleanup."
        }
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
