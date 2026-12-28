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

# Windows may have attached the page and its explanation before the
# property sheet has finished creating and enabling its own buttons.
function Wait-PagingButton([string]$Title, [bool]$Options, [scriptblock]$ReadButtons) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    do {
        $buttons = @(& $ReadButtons)
        $ok = @($buttons | Where-Object { $_.Current.Name -ceq 'OK' })
        $cancel = @($buttons | Where-Object { $_.Current.Name -ceq 'Cancel' })
        if ($ok.Count -gt 1 -or $cancel.Count -gt 1) { break }
        if ($Options) {
            # Never apply the settings in the follow-up, even on a test runner.
            if ($ok.Count -eq 1 -and $cancel.Count -eq 1 -and $cancel[0].Current.IsEnabled) {
                return $cancel[0]
            }
        } elseif ($buttons.Count -eq 1 -and $ok.Count -eq 1 -and $ok[0].Current.IsEnabled) {
            return $ok[0]
        }
        Start-Sleep -Milliseconds 100
    } while ($clock.ElapsedMilliseconds -lt 4000)

    $enabled = @($buttons | Where-Object { $_.Current.IsEnabled })
    throw "Unexpected controls in $Title. Buttons $($buttons.Count), enabled $($enabled.Count), OK $($ok.Count), Cancel $($cancel.Count). Left the dialog alone."
}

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
        return Wait-PagingButton $Title $Options.IsPresent {
            $controls = $dialog.FindAll([System.Windows.Automation.TreeScope]::Descendants,
                [System.Windows.Automation.Condition]::TrueCondition)
            $controls | Where-Object {
                $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Button -and
                    $_.Current.ClassName -ieq 'Button' -and -not $_.Current.IsOffscreen
            }
        }
    }
}

function Invoke-PagingButton($Button) {
    $invoke = $Button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
    $invoke.Invoke()
}

if ($Mode -eq 'Test') {
    # Reproduce a property sheet with no buttons at first, then a
    # disabled Cancel. Nothing can be invoked in these test inventories.
    $accept = [pscustomobject]@{ Current = @{ Name = 'OK'; IsEnabled = $true } }
    $decline = [pscustomobject]@{ Current = @{ Name = 'Cancel'; IsEnabled = $false } }
    $reads = [pscustomobject]@{ Count = 0 }
    $chosen = Wait-PagingButton 'test' $true {
        $reads.Count++
        if ($reads.Count -gt 1) {
            $decline.Current.IsEnabled = $reads.Count -ge 3
            $accept
            $decline
        }
    }
    if ($reads.Count -ne 3 -or $chosen -ne $decline) {
        throw 'Did not wait for the test Cancel button.'
    }
    try {
        Wait-PagingButton 'test' $true { $accept; $decline; $decline }
        throw 'Accepted an ambiguous test dialog.'
    } catch {
        if ($_.Exception.Message -notlike 'Unexpected controls in test.*') { throw }
    }
    Write-Output 'Waited for Cancel and refused duplicate buttons.'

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
