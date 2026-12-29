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
function Wait-PagingControl([string]$Title, [bool]$Options, [scriptblock]$ReadButtons, $Sheet) {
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

    # On a hosted desktop only the page itself may be visible through UI
    # Automation, with zero buttons or just one unrelated button. Closing
    # the verified sheet via its title bar is also Cancel. Never choose an
    # unknown button or use a global key.
    # https://learn.microsoft.com/windows/win32/controls/psn-querycancel
    if ($Options -and $buttons.Count -le 1 -and $ok.Count -eq 0 -and $cancel.Count -eq 0 -and
        $Sheet -and
        $Sheet.Current.IsEnabled -and -not $Sheet.Current.IsOffscreen -and
        $Sheet.Current.Name -ceq $Title -and $Sheet.Current.ClassName -ceq '#32770' -and
        $Sheet.Current.ControlType -eq [System.Windows.Automation.ControlType]::Window) {
        return $Sheet
    }

    $enabled = @($buttons | Where-Object { $_.Current.IsEnabled })
    throw "Unexpected controls in $Title. Buttons $($buttons.Count), enabled $($enabled.Count), OK $($ok.Count), Cancel $($cancel.Count). Left the dialog alone."
}

function Find-PagingControl([string]$Title, [switch]$Options,
    [ValidateSet('All', 'None', 'Other')][string]$TestButtons = 'All') {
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
        $read = {
            if ($Mode -eq 'Test') {
                if ($TestButtons -eq 'None') { return }
                if ($TestButtons -eq 'Other') {
                    return [pscustomobject]@{ Current = @{ Name = 'Other'; IsEnabled = $true } }
                }
            }
            $controls = $dialog.FindAll([System.Windows.Automation.TreeScope]::Descendants,
                [System.Windows.Automation.Condition]::TrueCondition)
            $controls | Where-Object {
                $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Button -and
                    $_.Current.ClassName -ieq 'Button' -and -not $_.Current.IsOffscreen
            }
        }
        return Wait-PagingControl $Title $Options.IsPresent $read $dialog
    }
}

function Invoke-PagingControl($Control) {
    if ($Control.Current.ClassName -ceq '#32770') {
        $pattern = $Control.GetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern)
        $pattern.Close()
        Write-Output 'Requested Cancel through the paging property sheet window.'
        return
    }
    $invoke = $Control.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
    $invoke.Invoke()
}

if ($Mode -eq 'Test') {
    # Reproduce a property sheet with no buttons at first, then a
    # disabled Cancel. Nothing can be invoked in these test inventories.
    $accept = [pscustomobject]@{ Current = @{ Name = 'OK'; IsEnabled = $true } }
    $decline = [pscustomobject]@{ Current = @{ Name = 'Cancel'; IsEnabled = $false } }
    $reads = [pscustomobject]@{ Count = 0 }
    $chosen = Wait-PagingControl 'test' $true {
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
        Wait-PagingControl 'test' $true { $accept; $decline; $decline }
        throw 'Accepted an ambiguous test dialog.'
    } catch {
        if ($_.Exception.Message -notlike 'Unexpected controls in test.*') { throw }
    }
    Write-Output 'Waited for Cancel and refused duplicate buttons.'

    # Private titles. Exercise both ways to cancel a follow-up and
    # verify the actual dialog results.
    $title = "Viareto capture test $PID"
    $job = Start-Job -ArgumentList $title, $warningText, $optionText -ScriptBlock {
        param($Title, $Warning, $Options)
        Add-Type -AssemblyName System.Windows.Forms
        $split = $Warning.Replace(' because', [Environment]::NewLine + 'because')
        [System.Windows.Forms.MessageBox]::Show($split, $Title).ToString()
        foreach ($suffix in 'options', 'sheet', 'partial') {
            [System.Windows.Forms.MessageBox]::Show(
                $Options, "$Title $suffix", [System.Windows.Forms.MessageBoxButtons]::OKCancel
            ).ToString()
        }
    }
    try {
        foreach ($caption in $title, "$title options", "$title sheet", "$title partial") {
            $second = $caption -cne $title
            $visibleButtons = 'All'
            if ($caption -ceq "$title sheet") { $visibleButtons = 'None' }
            if ($caption -ceq "$title partial") { $visibleButtons = 'Other' }
            for ($i = 0; $i -lt 100; $i++) {
                $button = Find-PagingControl $caption -Options:$second -TestButtons $visibleButtons
                if ($button) { break }
                Start-Sleep -Milliseconds 100
            }
            if (-not $button) { throw "Could not find $caption." }
            if (Find-PagingControl $caption -Options:(-not $second)) {
                throw 'The test confused the paging dialogs.'
            }
            if ($visibleButtons -ne 'All' -and $button.Current.ClassName -cne '#32770') {
                throw 'Expected to close the test sheet itself.'
            }
            Invoke-PagingControl $button
        }
        if (-not (Wait-Job -Job $job -Timeout 10) -or ((Receive-Job -Job $job) -join ',') -cne 'OK,Cancel,Cancel,Cancel') {
            throw 'Unexpected answers to the test dialogs.'
        }
        Write-Output 'Acknowledged the test warning and canceled all three follow-ups.'
    } finally {
        Remove-Job -Job $job -Force
    }
    return
}

$button = Find-PagingControl 'System Properties'
if ($button) {
    if ($Mode -ne 'Before') { throw 'A paging warning appeared during capture.' }
    Invoke-PagingControl $button
    for ($i = 0; $i -lt 30; $i++) {
        Start-Sleep -Milliseconds 100
        if (-not (Find-PagingControl 'System Properties')) { break }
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
    $cancel = Find-PagingControl 'Performance Options' -Options
    if ($cancel) { break }
    if ($button) { Start-Sleep -Milliseconds 100 }
}
if (-not $cancel) {
    Write-Output "$Mode capture, no Performance Options dialog."
    return
}
if ($Mode -ne 'Before') { throw 'Performance Options appeared during capture.' }
Invoke-PagingControl $cancel
for ($i = 0; $i -lt 30; $i++) {
    Start-Sleep -Milliseconds 100
    if (-not (Find-PagingControl 'Performance Options' -Options)) {
        Write-Output 'Canceled the runner Performance Options dialog before capture.'
        return
    }
}
throw 'Performance Options is still visible.'
