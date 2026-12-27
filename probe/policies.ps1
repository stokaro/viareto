# Policies in the registry, written by hand and by the editor for group policies.
$ErrorActionPreference = "Continue"
New-Item -ItemType Directory -Force pics | Out-Null
$c = "target\debug\viareto-cli.exe"
function Say($t) { ""; "== $t" }
Get-Process WWAHost -ErrorAction SilentlyContinue | Stop-Process -Force
Say "nobody manages it"; & $c policies
$key = "HKLM:\Software\Policies\Stokaro\Viareto"
New-Item $key -Force | Out-Null
$json = & $c policies --template json | ConvertFrom-Json
$lines = ((ConvertTo-Json $json.Settings -Depth 9) -split "`r?`n")
New-ItemProperty $key Settings -PropertyType MultiString -Value $lines -Force | Out-Null
New-ItemProperty $key Organization -PropertyType String -Value "From the registry" -Force | Out-Null
Say "written by hand"; & $c policies; "exit $LASTEXITCODE"
Remove-Item $key -Recurse -Force

Say "the editor"
$to = "C:\Windows\PolicyDefinitions"
Copy-Item release\policies\viareto.admx $to
New-Item -ItemType Directory -Force "$to\en-US" | Out-Null
Copy-Item release\policies\en-US\viareto.adml "$to\en-US"
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class Hand { [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h); [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n); }
"@
function Shoot($name) {
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $p = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($p); $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size); $p.Save("$pwd\pics\$name.png"); $g.Dispose(); $p.Dispose()
}
$A = [System.Windows.Automation.AutomationElement]; $T = [System.Windows.Automation.TreeScope]
function Named($from, $name, $type) {
  for ($i = 0; $i -lt 40; $i++) {
    $all = $from.FindAll($T::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
    foreach ($e in $all) { if ($e.Current.Name -like $name -and (!$type -or $e.Current.ControlType.ProgrammaticName -eq "ControlType.$type")) { return $e } }
    Start-Sleep -Milliseconds 500
  }
  Write-Output "MISSING $name" | Out-Host
}
Start-Process mmc.exe gpedit.msc
Start-Sleep 12
$root = $A::RootElement
$win = Named $root "Local Group Policy Editor" "Window"
[Hand]::ShowWindow([IntPtr]$win.Current.NativeWindowHandle, 3) | Out-Null
[Hand]::SetForegroundWindow([IntPtr]$win.Current.NativeWindowHandle) | Out-Null
Shoot "1-editor"
$open = [System.Windows.Automation.ExpandCollapsePattern]::Pattern
$node = Named $win "Computer Configuration" "TreeItem"
foreach ($name in "Administrative Templates*", "Viareto") {
  try { $node.GetCurrentPattern($open).Expand() } catch { "cannot open $($node.Current.Name): $_" }
  Start-Sleep 3
  $node = Named $node $name "TreeItem"
  "found $($node.Current.Name)"
}
$node.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern).Select()
Start-Sleep 3
Shoot "2-viareto"
$items = $win.FindAll($T::Descendants, (New-Object System.Windows.Automation.PropertyCondition $A::ControlTypeProperty, ([System.Windows.Automation.ControlType]::ListItem)))
"in the list:"; $items | ForEach-Object { "  " + $_.Current.Name }
function Policy($title, $choice, $text) {
  $item = Named $win $title "ListItem"
  if (!$item) { $item = Named $win $title "DataItem" }
  $item.SetFocus(); try { $item.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern).Select() } catch {}
  Start-Sleep 1; [System.Windows.Forms.SendKeys]::SendWait("{ENTER}"); Start-Sleep 4
  $dialog = Named $root $title "Window"
  if (!$dialog) { Shoot "no-dialog"; return }
  (Named $dialog $choice "RadioButton").GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern).Select()
  Start-Sleep 1
  if ($text) {
    $edits = $dialog.FindAll($T::Descendants, (New-Object System.Windows.Automation.PropertyCondition $A::ControlTypeProperty, ([System.Windows.Automation.ControlType]::Edit)))
    foreach ($e in $edits) { "  edit '$($e.Current.Name)' $($e.Current.AutomationId) enabled $($e.Current.IsEnabled)" | Out-Host }
    $field = $edits | Where-Object { $_.Current.IsEnabled -and $_.Current.Name -like "$title*" } | Select-Object -First 1
    if ($field) { $field.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue($text) } else { "no field" | Out-Host }
  }
  Start-Sleep 1; Shoot ("3-" + ($title -replace "\W", ""))
  (Named $dialog "OK" "Button").GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
  Start-Sleep 3
}
Policy "Allow scripts" "Disabled"
Policy "Name of the organization" "Enabled" "Example Corp"
$rules = (ConvertTo-Json @($json.Rules) -Depth 9) -replace "(?<!`r)`n", "`r`n"
Policy "Rules of the organization" "Enabled" $rules
Shoot "4-after"
Say "what the editor has written"; reg query "HKLM\Software\Policies\Stokaro\Viareto" /s
& $c policies; "exit $LASTEXITCODE"
& $c rules list; & $c rules test "https://wiki.corp.example/"
& $c rules import nothing 2>&1 | Out-Null
Say "the CLI cannot change it"
'{"schema_version": 2}' | Out-File -Encoding ascii empty.json; & $c settings import empty.json; "exit $LASTEXITCODE"
