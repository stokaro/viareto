# Only the disposable Windows picture job can use this script. MinimizeAll
# leaves modal dialogs visible behind the tray menu and the QR code.
param([ValidateSet('Test', 'Before', 'After')][string]$Mode)

$ErrorActionPreference = 'Stop'
if ($env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:VIARETO_TEST_SCREEN -ne '1') {
    throw 'The Windows picture job needs its own test desktop.'
}

Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$warningText = 'Windows created a temporary paging file on your computer because of a problem'
$optionText = 'A paging file is an area on the hard disk that Windows uses as if it were RAM'

function Find-PagingButton([string]$Title, [switch]$Options) {
    $desktop = [System.Windows.Automation.AutomationElement]::RootElement
    $name = [System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::NameProperty, $Title)
    $windows = $desktop.FindAll([System.Windows.Automation.TreeScope]::Children, $name)
    $prefix = if ($Options) { $optionText } else { $warningText }
    foreach ($dialog in $windows) {
        if ($dialog.Current.ClassName -cne '#32770' -or $dialog.Current.IsOffscreen) { continue }
        # The static text can have line breaks and sit in a pane.
        $parts = $dialog.FindAll([System.Windows.Automation.TreeScope]::Descendants,
            [System.Windows.Automation.Condition]::TrueCondition)
        $matching = @($parts | Where-Object {
            ([string]$_.Current.Name -replace '\s+', ' ').Trim().StartsWith($prefix, [StringComparison]::Ordinal)
        })
        if ($matching.Count -eq 0) { continue }
        $buttons = @($parts | Where-Object {
            $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Button -and
                $_.Current.ClassName -ceq 'Button' -and -not $_.Current.IsOffscreen
        })
        $ok = @($buttons | Where-Object { $_.Current.Name -ceq 'OK' })
        if ($Options) {
            # Never apply the settings in the follow-up, even on a test runner.
            $cancel = @($buttons | Where-Object { $_.Current.Name -ceq 'Cancel' })
            if ($ok.Count -eq 1 -and $cancel.Count -eq 1 -and $cancel[0].Current.IsEnabled) {
                return $cancel[0]
            }
        } elseif ($buttons.Count -eq 1 -and $ok.Count -eq 1 -and $ok[0].Current.IsEnabled) {
            return $ok[0]
        }
        throw "Unexpected controls in $Title. Left the dialog alone."
    }
}

function Invoke-PagingButton($Button) {
    $invoke = $Button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
    $invoke.Invoke()
}

if ($Mode -eq 'Test') {
    # Two dialogs in succession, both with private titles. Verify the actual
    # return values, including Cancel on a warning's follow-up.
    $title = "Viareto capture test $PID"
    $job = Start-Job -ArgumentList $title, $warningText, $optionText -ScriptBlock {
        param($Title, $Warning, $Options)
        Add-Type -AssemblyName System.Windows.Forms
        $split = $Warning.Replace(' because', [Environment]::NewLine + 'because')
        [System.Windows.Forms.MessageBox]::Show($split, $Title).ToString()
        [System.Windows.Forms.MessageBox]::Show(
            $Options, "$Title options", [System.Windows.Forms.MessageBoxButtons]::OKCancel
        ).ToString()
    }
    try {
        foreach ($second in $false, $true) {
            $caption = if ($second) { "$title options" } else { $title }
            for ($i = 0; $i -lt 100; $i++) {
                $button = Find-PagingButton $caption -Options:$second
                if ($button) { break }
                Start-Sleep -Milliseconds 100
            }
            if (-not $button) { throw "Could not find $caption." }
            if (Find-PagingButton $caption -Options:(-not $second)) {
                throw 'The test confused the paging dialogs.'
            }
            Invoke-PagingButton $button
        }
        if (-not (Wait-Job -Job $job -Timeout 10) -or ((Receive-Job -Job $job) -join ',') -cne 'OK,Cancel') {
            throw 'Unexpected answers to the test dialogs.'
        }
        Write-Output 'Acknowledged the test warning and canceled its follow-up.'
    } finally {
        Remove-Job -Job $job -Force
    }
    return
}

$button = Find-PagingButton 'System Properties'
if ($button) {
    if ($Mode -ne 'Before') { throw 'A paging warning appeared during capture.' }
    Invoke-PagingButton $button
    for ($i = 0; $i -lt 30; $i++) {
        Start-Sleep -Milliseconds 100
        if (-not (Find-PagingButton 'System Properties')) { break }
    }
    if ($i -eq 30) { throw 'The paging warning is still visible.' }
    Write-Output 'Acknowledged the runner paging warning before capture.'
} else {
    Write-Output "$Mode capture, no paging warning."
}

# Windows can open the Advanced page after the warning goes away.
# Also look when the runner starts with just that page on the screen.
$tries = if ($button) { 40 } else { 1 }
for ($i = 0; $i -lt $tries; $i++) {
    $cancel = Find-PagingButton 'Performance Options' -Options
    if ($cancel) { break }
    if ($button) { Start-Sleep -Milliseconds 100 }
}
if (-not $cancel) {
    Write-Output "$Mode capture, no Performance Options dialog."
    return
}
if ($Mode -ne 'Before') { throw 'Performance Options appeared during capture.' }
Invoke-PagingButton $cancel
for ($i = 0; $i -lt 30; $i++) {
    Start-Sleep -Milliseconds 100
    if (-not (Find-PagingButton 'Performance Options' -Options)) {
        Write-Output 'Canceled the runner Performance Options dialog before capture.'
        return
    }
}
throw 'Performance Options is still visible.'
