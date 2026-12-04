# Verification only. Never shipped, never run by Livecanary.
#
# Runs on a throwaway GitHub Actions Windows machine. It changes Windows sound settings through
# the Sound control panel (mmsys.cpl), driven by UI Automation, and prints what Windows stored
# in the registry before and after each change. Livecanary itself never changes a setting.
# STATUS 2026-12-04: work in progress, paused. Nothing here has confirmed a setting yet.
# - A virtual device (VB-CABLE) shows up and the Sound control panel opens with its devices listed.
# - UI Automation from Windows PowerShell sees every control of the dialog as a bare 'Pane', with or
#   without UIAutomationClientsideProviders loaded, so no check box has been clicked and no stored
#   value has been seen to change.
# - The Scream driver install (devcon) did not finish within 10 minutes on either Windows image.
# Next step when resumed: drive the dialog another way (for example pywinauto with the win32
# backend, or plain window messages), then compare the stored values before and after.
#
param([string]$Out = "verify-out")

$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force -Path $Out | Out-Null
# UIAutomationClientsideProviders is what turns plain Win32 controls into buttons, lists and check
# boxes for UI Automation. Without it every control shows up as a bare 'Pane'.
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, UIAutomationClientsideProviders, System.Windows.Forms, System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class VerifyNative {
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
}
"@

$AE = [System.Windows.Automation.AutomationElement]
$CT = [System.Windows.Automation.ControlType]
$Scope = [System.Windows.Automation.TreeScope]
$script:shot = 0

function Say($text) { Write-Host $text }

function Shot($name) {
  $script:shot++
  $file = Join-Path $Out ("{0:d2}-{1}.png" -f $script:shot, $name)
  $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $bitmap = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
  $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
  $graphics.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
  $bitmap.Save($file, [System.Drawing.Imaging.ImageFormat]::Png)
  $graphics.Dispose(); $bitmap.Dispose()
  Say "  [screenshot] $file"
}

function Find-TopWindow([string]$pattern, [int]$seconds = 20) {
  $deadline = (Get-Date).AddSeconds($seconds)
  while ((Get-Date) -lt $deadline) {
    foreach ($w in $AE::RootElement.FindAll($Scope::Children, [System.Windows.Automation.Condition]::TrueCondition)) {
      if ($w.Current.Name -like $pattern -and $w.Current.ClassName -eq '#32770') { return $w }
    }
    Start-Sleep -Milliseconds 300
  }
  $names = ($AE::RootElement.FindAll($Scope::Children, [System.Windows.Automation.Condition]::TrueCondition) | ForEach-Object { "'" + $_.Current.Name + "' [" + $_.Current.ClassName + "]" }) -join ', '
  throw "no window like '$pattern' appeared. Top-level windows: $names"
}

function Find-All($root, [string]$kind) {
  return @($root.FindAll($Scope::Descendants, [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.ControlType.ProgrammaticName -eq "ControlType.$kind" })
}

function Find-One($root, [string]$kind, [string]$pattern) {
  $hit = Find-All $root $kind | Where-Object { $_.Current.Name -like $pattern } | Select-Object -First 1
  if (-not $hit) { Dump-Tree $root; Shot "missing-$kind"; throw "no $kind like '$pattern' in '$($root.Current.Name)'" }
  return $hit
}

function Dump-Tree($root) {
  foreach ($e in $root.FindAll($Scope::Descendants, [System.Windows.Automation.Condition]::TrueCondition)) {
    $c = $e.Current
    Say ("    {0,-12} enabled={1,-5} '{2}'" -f $c.ControlType.ProgrammaticName.Replace('ControlType.', ''), $c.IsEnabled, ($c.Name -replace "\s+", ' '))
  }
}

# A click that does not wait for the dialog the button opens.
function Click-Button($button) {
  $handle = [IntPtr]$button.Current.NativeWindowHandle
  if ($handle -eq [IntPtr]::Zero) { throw "'$($button.Current.Name)' has no window handle" }
  [VerifyNative]::PostMessage($handle, 0x00F5, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
}

function Wait-Closed($window, [int]$seconds = 15) {
  $handle = $window.Current.NativeWindowHandle
  $deadline = (Get-Date).AddSeconds($seconds)
  while ((Get-Date) -lt $deadline) {
    $still = $AE::RootElement.FindAll($Scope::Children, [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.NativeWindowHandle -eq $handle }
    if (-not $still) { return }
    Start-Sleep -Milliseconds 300
  }
  throw "the window did not close"
}

function Toggle-State($box) {
  return $box.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Current.ToggleState.ToString()
}

# ---- what Windows stored ------------------------------------------------------------------

$MMDevices = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio'
$Ducking = 'HKCU:\Software\Microsoft\Multimedia\Audio'

function Show-Value($value) {
  if ($value -is [byte[]]) { return 'hex:' + (($value | ForEach-Object { $_.ToString('x2') }) -join '') }
  if ($value -is [array]) { return ($value -join '|') }
  return [string]$value
}

# Every value under one registry key and its subkeys, as "path\name = kind:value".
function Snapshot-Key([string]$path) {
  $map = [ordered]@{}
  if (-not (Test-Path $path)) { return $map }
  foreach ($key in @(Get-Item $path) + @(Get-ChildItem $path -Recurse -ErrorAction SilentlyContinue)) {
    foreach ($name in $key.GetValueNames()) {
      $kind = $key.GetValueKind($name)
      $map[($key.Name + '\' + $name)] = "$kind`:" + (Show-Value $key.GetValue($name, $null, 'DoNotExpandEnvironmentNames'))
    }
  }
  return $map
}

function Snapshot-All { return @{ devices = Snapshot-Key $MMDevices; ducking = Snapshot-Key $Ducking } }

function Diff-Snapshot($before, $after, [string]$label) {
  Say "  --- registry values that differ: $label"
  $count = 0
  foreach ($part in 'devices', 'ducking') {
    $names = @($before[$part].Keys) + @($after[$part].Keys) | Sort-Object -Unique
    foreach ($name in $names) {
      $was = if ($before[$part].Contains($name)) { $before[$part][$name] } else { '(no value)' }
      $now = if ($after[$part].Contains($name)) { $after[$part][$name] } else { '(no value)' }
      if ($was -ne $now) { $count++; Say "    $name"; Say "        was: $was"; Say "        now: $now" }
    }
  }
  if ($count -eq 0) { Say "    (nothing changed)" }
}

$ExclusiveFmtid = '{b3f8fa53-0004-438e-9003-51a46e139bfc}'

function Show-Endpoints {
  foreach ($flow in 'Render', 'Capture') {
    $root = Join-Path $MMDevices $flow
    if (-not (Test-Path $root)) { Say "  $flow`: the key does not exist"; continue }
    $keys = @(Get-ChildItem $root)
    Say "  $flow`: $($keys.Count) endpoint key(s)"
    foreach ($key in $keys) {
      $props = Get-Item (Join-Path $key.PSPath 'Properties') -ErrorAction SilentlyContinue
      $get = { param($n) if ($props -and ($props.GetValueNames() -contains $n)) { $props.GetValue($n) } else { '(no value)' } }
      Say ("    {0} state={1} desc='{2}' device='{3}' allow[,3]={4} priority[,4]={5}" -f $key.PSChildName, $key.GetValue('DeviceState'),
        (& $get '{a45c254e-df1c-4efd-8020-67d146a850e0},2'), (& $get '{b3f8fa53-0004-438e-9003-51a46e139bfc},6'),
        (& $get "$ExclusiveFmtid,3"), (& $get "$ExclusiveFmtid,4"))
    }
  }
  $duck = Get-Item $Ducking -ErrorAction SilentlyContinue
  $value = if ($duck -and ($duck.GetValueNames() -contains 'UserDuckingPreference')) { $duck.GetValue('UserDuckingPreference') } else { '(no value)' }
  Say "  UserDuckingPreference=$value"
}

# ---- the Sound control panel ---------------------------------------------------------------

function Open-Sound([int]$tab) {
  Start-Process rundll32.exe "shell32.dll,Control_RunDLL mmsys.cpl,,$tab"
  $window = Find-TopWindow 'Sound'
  [VerifyNative]::SetForegroundWindow([IntPtr]$window.Current.NativeWindowHandle) | Out-Null
  Start-Sleep -Seconds 1
  return $window
}

function Close-Sound($window) {
  Click-Button (Find-One $window 'Button' 'OK')
  Wait-Closed $window
}

# Opens the Advanced tab of one endpoint's Properties and returns the windows and check boxes.
function Open-Advanced([int]$tab, [int]$index) {
  $sound = Open-Sound $tab
  $items = Find-All $sound 'ListItem'
  if ($items.Count -le $index) { Shot "no-endpoint-tab$tab"; Close-Sound $sound; return $null }
  $item = $items[$index]
  $item.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern).Select()
  Start-Sleep -Milliseconds 500
  Click-Button (Find-One $sound 'Button' 'Properties')
  $props = Find-TopWindow '* Properties'
  Start-Sleep -Seconds 1
  (Find-One $props 'TabItem' 'Advanced').GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern).Select()
  Start-Sleep -Seconds 1
  return @{
    sound = $sound; props = $props; item = ($item.Current.Name -replace "\s+", ' ')
    allow = Find-One $props 'CheckBox' 'Allow applications to take exclusive control*'
    priority = Find-One $props 'CheckBox' 'Give exclusive mode applications priority*'
  }
}

function Close-Advanced($ui, [string]$with = 'OK') {
  Click-Button (Find-One $ui.props 'Button' $with)
  Wait-Closed $ui.props
  Click-Button (Find-One $ui.sound 'Button' $with)
  Wait-Closed $ui.sound
  Start-Sleep -Seconds 2
}

# Clicks one check box in the real dialog and shows which stored values changed.
function Flip([int]$tab, [int]$index, [string]$which, [string]$label) {
  $before = Snapshot-All
  $ui = Open-Advanced $tab $index
  if (-not $ui) { Say "  no endpoint in this tab"; return $false }
  Say "  endpoint in the dialog: $($ui.item)"
  Say "  before the click: allow=$(Toggle-State $ui.allow) priority=$(Toggle-State $ui.priority) (priority enabled=$($ui.priority.Current.IsEnabled))"
  $ui[$which].GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Toggle()
  Start-Sleep -Milliseconds 500
  Say "  after the click:  allow=$(Toggle-State $ui.allow) priority=$(Toggle-State $ui.priority) (priority enabled=$($ui.priority.Current.IsEnabled))"
  Shot $label
  Close-Advanced $ui
  Diff-Snapshot $before (Snapshot-All) $label
  Show-Endpoints
  return $true
}

# ---- run -----------------------------------------------------------------------------------

Say "=== session"
Say "  interactive=$([Environment]::UserInteractive) session=$((Get-Process -Id $PID).SessionId) culture=$((Get-UICulture).Name)"
Say "  $((Get-CimInstance Win32_OperatingSystem).Caption) $([Environment]::OSVersion.Version)"
Shot 'desktop'

Say "=== as found"
Show-Endpoints

foreach ($flow in @(@{ tab = 0; name = 'playback' }, @{ tab = 1; name = 'recording' })) {
  Say "=== $($flow.name): what the dialog shows"
  $ui = Open-Advanced $flow.tab 0
  if (-not $ui) { Say "  no $($flow.name) endpoint is listed in the Sound control panel"; continue }
  Say "  endpoint in the dialog: $($ui.item)"
  Dump-Tree $ui.props
  Say "  allow=$(Toggle-State $ui.allow) priority=$(Toggle-State $ui.priority)"
  Shot "$($flow.name)-advanced-as-found"
  # Cancel, so that looking at the dialog cannot be what stores a value.
  Close-Advanced $ui 'Cancel'
  Say "  stored values after looking and pressing Cancel:"
  Show-Endpoints

  Say "=== $($flow.name): clear 'Allow applications to take exclusive control of this device'"
  Flip $flow.tab 0 'allow' "$($flow.name)-allow-cleared" | Out-Null
  Say "=== $($flow.name): check it again"
  Flip $flow.tab 0 'allow' "$($flow.name)-allow-checked" | Out-Null
  Say "=== $($flow.name): clear 'Give exclusive mode applications priority'"
  Flip $flow.tab 0 'priority' "$($flow.name)-priority-cleared" | Out-Null
  Say "=== $($flow.name): check it again"
  Flip $flow.tab 0 'priority' "$($flow.name)-priority-checked" | Out-Null
}

Say "=== communications tab: what the dialog shows"
$sound = Open-Sound 3
Dump-Tree $sound
Shot 'communications-as-found'
$radios = Find-All $sound 'RadioButton'
foreach ($r in $radios) {
  Say ("  '{0}' selected={1}" -f $r.Current.Name, $r.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern).Current.IsSelected)
}
Click-Button (Find-One $sound 'Button' 'Cancel')
Wait-Closed $sound
Say "  stored values after looking and pressing Cancel:"
Show-Endpoints

foreach ($choice in 'Do nothing', 'Mute all other sounds', 'Reduce the volume of other sounds by 50%', 'Reduce the volume of other sounds by 80%') {
  Say "=== communications tab: choose '$choice'"
  $before = Snapshot-All
  $sound = Open-Sound 3
  $radio = Find-One $sound 'RadioButton' "$choice*"
  $radio.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern).Select()
  Start-Sleep -Milliseconds 500
  Say "  selected in the dialog: $($radio.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern).Current.IsSelected)"
  Shot ('communications-' + ($choice -replace '[^A-Za-z0-9]+', '-'))
  Close-Sound $sound
  Start-Sleep -Seconds 1
  Diff-Snapshot $before (Snapshot-All) $choice
  Show-Endpoints
}
Say "=== done"
