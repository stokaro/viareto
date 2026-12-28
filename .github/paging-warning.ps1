# Only the disposable Windows picture job can use this script. MinimizeAll
# leaves a modal dialog visible behind the tray menu and the QR code.
param([ValidateSet('Test', 'Before', 'After')][string]$Mode)

$ErrorActionPreference = 'Stop'
if ($env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:VIARETO_TEST_SCREEN -ne '1') {
    throw 'The Windows picture job needs its own test desktop.'
}

Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$prefix = 'Windows created a temporary paging file on your computer because of a problem'

function Find-PagingWarningButton([string]$Title) {
    $desktop = [System.Windows.Automation.AutomationElement]::RootElement
    $name = [System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::NameProperty, $Title)
    $windows = $desktop.FindAll([System.Windows.Automation.TreeScope]::Children, $name)
    foreach ($dialog in $windows) {
        if ($dialog.Current.ClassName -cne '#32770' -or $dialog.Current.IsOffscreen) { continue }
        # The static text can have line breaks and sit in a pane.
        $parts = $dialog.FindAll([System.Windows.Automation.TreeScope]::Descendants,
            [System.Windows.Automation.Condition]::TrueCondition)
        $warning = @($parts | Where-Object {
            ([string]$_.Current.Name -replace '\s+', ' ').Trim().StartsWith($prefix, [StringComparison]::Ordinal)
        })
        if ($warning.Count -eq 0) { continue }
        $buttons = @($parts | Where-Object {
            $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Button -and
                $_.Current.ClassName -ceq 'Button' -and -not $_.Current.IsOffscreen
        })
        if ($buttons.Count -ne 1 -or $buttons[0].Current.Name -cne 'OK' -or
                -not $buttons[0].Current.IsEnabled) {
            throw 'Unexpected controls in the paging warning. Left the dialog alone.'
        }
        return $buttons[0]
    }
}

function Confirm-PagingWarning($Button) {
    $invoke = $Button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
    $invoke.Invoke()
}

if ($Mode -eq 'Test') {
    # Exercise the actual UI Automation path even on a runner without the
    # warning. A separate title keeps this check away from the real dialog.
    $title = "Viareto capture test $PID"
    $job = Start-Job -ArgumentList $title, $prefix -ScriptBlock {
        param($Title, $Text)
        Add-Type -AssemblyName System.Windows.Forms
        $split = $Text.Replace(' because', [Environment]::NewLine + 'because')
        [System.Windows.Forms.MessageBox]::Show($split, $Title).ToString()
    }
    try {
        for ($i = 0; $i -lt 100; $i++) {
            $button = Find-PagingWarningButton $title
            if ($button) { break }
            Start-Sleep -Milliseconds 100
        }
        if (-not $button) { throw 'Could not find the test warning.' }
        Confirm-PagingWarning $button
        if (-not (Wait-Job -Job $job -Timeout 10) -or (Receive-Job -Job $job) -cne 'OK') {
            throw 'Could not acknowledge the test warning.'
        }
        Write-Output 'Acknowledged the test dialog with wrapped text.'
    } finally {
        Remove-Job -Job $job -Force
    }
    return
}

$button = Find-PagingWarningButton 'System Properties'
if (-not $button) {
    Write-Output "$Mode capture, no paging warning."
    return
}
if ($Mode -ne 'Before') { throw 'A paging warning appeared during capture.' }
Confirm-PagingWarning $button
for ($i = 0; $i -lt 30; $i++) {
    Start-Sleep -Milliseconds 100
    if (-not (Find-PagingWarningButton 'System Properties')) {
        Write-Output 'Acknowledged the runner paging warning before capture.'
        return
    }
}
throw 'The paging warning is still visible.'
