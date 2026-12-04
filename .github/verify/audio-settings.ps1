# Verification only. Never shipped, never run by Livecanary.
#
# Runs on a throwaway GitHub Actions Windows machine. It changes Windows sound settings through
# the Sound control panel (mmsys.cpl) and prints what Windows stored in the registry before and
# after each change. Livecanary itself never changes a setting.
#
# How the dialog is driven: with plain window messages (Win32), not UI Automation. Earlier runs
# showed that UI Automation from Windows PowerShell sees every control of this dialog as a bare
# 'Pane', so check boxes and list items could not be used through it. The names were right, so
# the controls are found by class and text, and are clicked and read with button, list view and
# property sheet messages.
#
# RESULT 2026-12-04 (run 47275488847; Windows Server 2022 10.0.20348 and Windows Server 2025
# 10.0.26100, English, VB-CABLE as the device; the same on both):
# - 'Allow applications to take exclusive control of this device' is stored as the DWORD
#   HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\{Render|Capture}\{endpoint}\
#   Properties\{b3f8fa53-0004-438e-9003-51a46e139bfc},3 : 1 checked, 0 cleared.
# - 'Give exclusive mode applications priority' is ...,4 in the same key: 1 checked, 0 cleared.
#   Clearing 'Allow' also clears 'Priority' in the dialog and stores 0 for both.
#   Checking 'Allow' again leaves 'Priority' cleared.
# - The same for playback and recording devices.
# - Communications tab: HKCU\Software\Microsoft\Multimedia\Audio\UserDuckingPreference (DWORD):
#   0 'Mute all other sounds', 1 'Reduce by 80%', 2 'Reduce by 50%', 3 'Do nothing'.
# - A device or user whose setting was never changed has no value at all. The dialog then shows
#   'Allow' and 'Priority' checked and 'Reduce by 80%' chosen. Looking and pressing Cancel, or
#   pressing OK without a change, stores nothing.
# - Each change was confirmed three ways: the check state in the dialog, the stored value, and
#   the dialog opened again showing what was set.
# Not checked: Windows 10 or 11 desktop editions, real sound hardware, other display languages.
# Earlier: UI Automation saw every control as a bare 'Pane'; the Scream driver did not install
# within 10 minutes. VB-CABLE did.
param([string]$Out = "verify-out")

$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force -Path $Out | Out-Null
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

public static class Win {
  delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc f, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr p, EnumProc f, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, StringBuilder l);
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsWindowEnabled(IntPtr h);
  [DllImport("user32.dll")] public static extern int GetDlgCtrlID(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetParent(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint access, bool inherit, uint pid);
  [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
  [DllImport("kernel32.dll")] static extern IntPtr VirtualAllocEx(IntPtr p, IntPtr a, UIntPtr size, uint type, uint protect);
  [DllImport("kernel32.dll")] static extern bool VirtualFreeEx(IntPtr p, IntPtr a, UIntPtr size, uint type);
  [DllImport("kernel32.dll")] static extern bool WriteProcessMemory(IntPtr p, IntPtr a, byte[] b, UIntPtr n, out UIntPtr done);
  [DllImport("kernel32.dll")] static extern bool ReadProcessMemory(IntPtr p, IntPtr a, byte[] b, UIntPtr n, out UIntPtr done);

  public static uint Pid(IntPtr h) { uint pid; GetWindowThreadProcessId(h, out pid); return pid; }
  public static IntPtr[] Top() {
    var list = new List<IntPtr>();
    EnumWindows((h, l) => { list.Add(h); return true; }, IntPtr.Zero);
    return list.ToArray();
  }
  public static IntPtr[] Descendants(IntPtr parent) {
    var list = new List<IntPtr>();
    EnumChildWindows(parent, (h, l) => { list.Add(h); return true; }, IntPtr.Zero);
    return list.ToArray();
  }
  public static string Class(IntPtr h) { var s = new StringBuilder(256); GetClassName(h, s, s.Capacity); return s.ToString(); }
  public static string Text(IntPtr h) {
    int n = (int)SendMessage(h, 0x000E, IntPtr.Zero, IntPtr.Zero); // WM_GETTEXTLENGTH
    var s = new StringBuilder(n + 1);
    SendMessage(h, 0x000D, (IntPtr)(n + 1), s);                     // WM_GETTEXT
    return s.ToString();
  }
  public static int Checked(IntPtr h) { return (int)SendMessage(h, 0x00F0, IntPtr.Zero, IntPtr.Zero); } // BM_GETCHECK

  // List view items live in the dialog's process, so the item structure is placed there.
  // LVITEMW on 64-bit: state at 12, stateMask at 16, pszText at 24, cchTextMax at 32.
  const int Size = 1024, TextAt = 256, TextChars = 256;
  static T InTarget<T>(IntPtr window, Func<IntPtr, IntPtr, T> use) {
    uint pid; GetWindowThreadProcessId(window, out pid);
    IntPtr process = OpenProcess(0x0008 | 0x0010 | 0x0020 | 0x0400, false, pid);
    if (process == IntPtr.Zero) throw new Exception("could not open the dialog's process " + pid);
    IntPtr remote = VirtualAllocEx(process, IntPtr.Zero, (UIntPtr)Size, 0x3000, 0x04);
    if (remote == IntPtr.Zero) { CloseHandle(process); throw new Exception("could not place memory in the dialog's process"); }
    try { return use(process, remote); }
    finally { VirtualFreeEx(process, remote, UIntPtr.Zero, 0x8000); CloseHandle(process); }
  }
  static void Put(IntPtr process, IntPtr remote, byte[] bytes) {
    UIntPtr done;
    if (!WriteProcessMemory(process, remote, bytes, (UIntPtr)bytes.Length, out done)) throw new Exception("could not write the item structure");
  }
  public static int ListCount(IntPtr list) { return (int)SendMessage(list, 0x1004, IntPtr.Zero, IntPtr.Zero); } // LVM_GETITEMCOUNT
  public static string ListText(IntPtr list, int index) {
    return InTarget(list, (process, remote) => {
      var item = new byte[Size];
      BitConverter.GetBytes(remote.ToInt64() + TextAt).CopyTo(item, 24);
      BitConverter.GetBytes(TextChars).CopyTo(item, 32);
      Put(process, remote, item);
      int n = (int)SendMessage(list, 0x1073, (IntPtr)index, remote); // LVM_GETITEMTEXTW
      var text = new byte[TextChars * 2]; UIntPtr done;
      ReadProcessMemory(process, (IntPtr)(remote.ToInt64() + TextAt), text, (UIntPtr)text.Length, out done);
      return Encoding.Unicode.GetString(text, 0, Math.Max(0, Math.Min(n, TextChars)) * 2);
    });
  }
  public static bool ListSelect(IntPtr list, int index) {
    return InTarget(list, (process, remote) => {
      var item = new byte[Size];
      BitConverter.GetBytes(3).CopyTo(item, 12); // LVIS_FOCUSED | LVIS_SELECTED
      BitConverter.GetBytes(3).CopyTo(item, 16);
      Put(process, remote, item);
      return SendMessage(list, 0x102B, (IntPtr)index, remote) != IntPtr.Zero; // LVM_SETITEMSTATE
    });
  }
  // A click that the dialog handles as if the button had been pressed, without waiting for what
  // it opens: WM_COMMAND with BN_CLICKED, posted to the button's parent.
  public static void PostClick(IntPtr button) {
    PostMessage(GetParent(button), 0x0111, (IntPtr)(GetDlgCtrlID(button) & 0xFFFF), button);
  }
  public static void SendClick(IntPtr button) { SendMessage(button, 0x00F5, IntPtr.Zero, IntPtr.Zero); } // BM_CLICK
  public static void SetCheckAndNotify(IntPtr button, int state) {
    SendMessage(button, 0x00F1, (IntPtr)state, IntPtr.Zero); // BM_SETCHECK
    SendMessage(GetParent(button), 0x0111, (IntPtr)(GetDlgCtrlID(button) & 0xFFFF), button);
  }
  public static bool SheetPage(IntPtr sheet, int index) { return SendMessage(sheet, 0x0465, (IntPtr)index, IntPtr.Zero) != IntPtr.Zero; } // PSM_SETCURSEL
  public static void SheetPress(IntPtr sheet, int button) { PostMessage(sheet, 0x0471, (IntPtr)button, IntPtr.Zero); }     // PSM_PRESSBUTTON
}
"@

$PSBTN_OK = 3
$PSBTN_CANCEL = 5
$script:shot = 0
$script:found = [ordered]@{}

function Say($text) { Write-Host $text }

# A control's text as shown, without the '&' that marks its keyboard shortcut.
function Label($h) { return ([Win]::Text($h) -replace '&(.)', '$1') }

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

function Dump($window) {
  foreach ($h in [Win]::Descendants($window)) {
    $class = [Win]::Class($h)
    $check = if ($class -eq 'Button') { " check=$([Win]::Checked($h))" } else { '' }
    Say ("    {0,-16} id={1,-5} visible={2,-5} enabled={3,-5}{4} '{5}'" -f $class, [Win]::GetDlgCtrlID($h), [Win]::IsWindowVisible($h), [Win]::IsWindowEnabled($h), $check, ((Label $h) -replace "\s+", ' '))
  }
}

function Find-Top([scriptblock]$match, [string]$what, [int]$seconds = 20) {
  $deadline = (Get-Date).AddSeconds($seconds)
  while ((Get-Date) -lt $deadline) {
    foreach ($h in [Win]::Top()) {
      if ([Win]::IsWindowVisible($h) -and [Win]::Class($h) -eq '#32770' -and (& $match ([Win]::Text($h)) $h)) { return $h }
    }
    Start-Sleep -Milliseconds 300
  }
  $names = ([Win]::Top() | Where-Object { [Win]::IsWindowVisible($_) } | ForEach-Object { "'" + [Win]::Text($_) + "' [" + [Win]::Class($_) + "]" }) -join ', '
  throw "no window for $what appeared. Visible top-level windows: $names"
}

# The first visible control of this class whose text matches.
function Find-Control($window, [string]$class, [string]$pattern = '*', [switch]$Maybe) {
  foreach ($h in [Win]::Descendants($window)) {
    if ([Win]::Class($h) -eq $class -and [Win]::IsWindowVisible($h) -and ((Label $h) -like $pattern)) { return $h }
  }
  if ($Maybe) { return [IntPtr]::Zero }
  Dump $window; Shot "missing-$class"
  throw "no visible $class like '$pattern' in '$([Win]::Text($window))'"
}

function Wait-Gone($window, [int]$seconds = 15) {
  $deadline = (Get-Date).AddSeconds($seconds)
  while ((Get-Date) -lt $deadline) {
    if (-not [Win]::IsWindow($window)) { return }
    Start-Sleep -Milliseconds 300
  }
  Dump $window; Shot 'did-not-close'
  throw "the window '$([Win]::Text($window))' did not close"
}

# Checks or clears a check box or a radio button the way a click does, and says how.
function Set-Button($button, [int]$want) {
  if ([Win]::Checked($button) -eq $want) { return 'already' }
  [Win]::SetForegroundWindow([Win]::GetParent($button)) | Out-Null
  [Win]::SendClick($button)
  Start-Sleep -Milliseconds 400
  if ([Win]::Checked($button) -eq $want) { return 'BM_CLICK' }
  [Win]::SetCheckAndNotify($button, $want)
  Start-Sleep -Milliseconds 400
  if ([Win]::Checked($button) -eq $want) { return 'BM_SETCHECK + WM_COMMAND' }
  throw "'$([Win]::Text($button))' could not be set to $want"
}

# ---- what Windows stored ------------------------------------------------------------------

$MMDevices = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio'
$Ducking = 'HKCU:\Software\Microsoft\Multimedia\Audio'
$ExclusiveFmtid = '{b3f8fa53-0004-438e-9003-51a46e139bfc}'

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

# Prints the values that differ and returns them as a list of "name: was -> now".
function Diff-Snapshot($before, $after, [string]$label) {
  Say "  --- registry values that differ: $label"
  $changes = @()
  foreach ($part in 'devices', 'ducking') {
    $names = @($before[$part].Keys) + @($after[$part].Keys) | Sort-Object -Unique
    foreach ($name in $names) {
      $was = if ($before[$part].Contains($name)) { $before[$part][$name] } else { '(no value)' }
      $now = if ($after[$part].Contains($name)) { $after[$part][$name] } else { '(no value)' }
      if ($was -ne $now) { $changes += "$name : $was -> $now"; Say "    $name"; Say "        was: $was"; Say "        now: $now" }
    }
  }
  if ($changes.Count -eq 0) { Say "    (nothing changed)" }
  return , $changes
}

function Show-Endpoints {
  foreach ($flow in 'Render', 'Capture') {
    $root = Join-Path $MMDevices $flow
    if (-not (Test-Path $root)) { Say "  $flow`: the key does not exist"; continue }
    $keys = @(Get-ChildItem $root)
    Say "  $flow`: $($keys.Count) endpoint key(s)"
    foreach ($key in $keys) {
      $props = Get-Item (Join-Path $key.PSPath 'Properties') -ErrorAction SilentlyContinue
      $get = { param($n) if ($props -and ($props.GetValueNames() -contains $n)) { $props.GetValue($n) } else { '(no value)' } }
      Say ("    {0} state={1} desc='{2}' allow[,3]={3} priority[,4]={4}" -f $key.PSChildName, $key.GetValue('DeviceState'),
        (& $get '{a45c254e-df1c-4efd-8020-67d146a850e0},2'), (& $get "$ExclusiveFmtid,3"), (& $get "$ExclusiveFmtid,4"))
    }
  }
  $duck = Get-Item $Ducking -ErrorAction SilentlyContinue
  $value = if ($duck -and ($duck.GetValueNames() -contains 'UserDuckingPreference')) { $duck.GetValue('UserDuckingPreference') } else { '(no value)' }
  Say "  UserDuckingPreference=$value"
}

# ---- the Sound control panel ---------------------------------------------------------------

$AllowText = 'Allow applications to take exclusive control*'
$PriorityText = 'Give exclusive mode applications priority*'

function Open-Sound([int]$tab) {
  Start-Process rundll32.exe "shell32.dll,Control_RunDLL mmsys.cpl,,$tab"
  $sound = Find-Top { param($t) $t -eq 'Sound' } 'Sound'
  [Win]::SetForegroundWindow($sound) | Out-Null
  Start-Sleep -Seconds 1
  return $sound
}

function Close-Window($window, [int]$button) {
  [Win]::SheetPress($window, $button)
  Wait-Gone $window
  Start-Sleep -Seconds 1
}

# Opens the Advanced page of the first endpoint's Properties on this tab of the Sound dialog.
function Open-Advanced([int]$tab) {
  $sound = Open-Sound $tab
  $list = Find-Control $sound 'SysListView32'
  $count = [Win]::ListCount($list)
  if ($count -lt 1) { Dump $sound; Shot "no-endpoint-tab$tab"; Close-Window $sound $PSBTN_CANCEL; return $null }
  $names = @(0..($count - 1) | ForEach-Object { [Win]::ListText($list, $_) })
  Say "  listed in the dialog: $($names -join ' | ')"
  if (-not [Win]::ListSelect($list, 0)) { throw "the first endpoint could not be selected" }
  Start-Sleep -Milliseconds 500
  $button = Find-Control $sound 'Button' 'Properties'
  if (-not [Win]::IsWindowEnabled($button)) { Dump $sound; Shot 'properties-disabled'; throw "Properties stayed disabled after selecting the first endpoint" }
  [Win]::PostClick($button)
  # Only a window of the Sound dialog's own process: other dialogs can be open on the machine
  # (for example 'System Properties' about the paging file).
  $owner = [Win]::Pid($sound)
  $props = Find-Top { param($t, $h) $t -like '*Properties' -and [Win]::Pid($h) -eq $owner } 'the endpoint Properties'
  Start-Sleep -Seconds 1
  # Pages are made when first shown, so turn the pages until the Advanced one is there.
  $allow = [IntPtr]::Zero
  for ($page = 0; $page -lt 8 -and $allow -eq [IntPtr]::Zero; $page++) {
    if (-not [Win]::SheetPage($props, $page)) { break }
    Start-Sleep -Milliseconds 600
    $allow = Find-Control $props 'Button' $AllowText -Maybe
  }
  if ($allow -eq [IntPtr]::Zero) { Dump $props; Shot "no-advanced-tab$tab"; throw "no page of '$([Win]::Text($props))' has the exclusive mode check box" }
  return @{ sound = $sound; props = $props; endpoint = $names[0]; title = [Win]::Text($props)
    allow = $allow; priority = (Find-Control $props 'Button' $PriorityText) }
}

function State($ui) {
  return "allow=$([Win]::Checked($ui.allow)) priority=$([Win]::Checked($ui.priority)) (priority enabled=$([Win]::IsWindowEnabled($ui.priority)))"
}

function Close-Advanced($ui, [int]$button) {
  Close-Window $ui.props $button
  Close-Window $ui.sound $button
  Start-Sleep -Seconds 1
}

# Sets one check box in the real dialog, presses OK, and shows which stored values changed.
# Then opens the dialog again to see that it shows what was set.
function Flip([int]$tab, [string]$which, [int]$want, [string]$label) {
  Say "=== $label"
  $before = Snapshot-All
  $ui = Open-Advanced $tab
  if (-not $ui) { Say "  no endpoint in this tab"; return }
  Say "  endpoint: '$($ui.endpoint)' (window '$($ui.title)')"
  Say "  before: $(State $ui)"
  $how = Set-Button $ui[$which] $want
  Say "  set $which to $want with $how"
  Say "  after:  $(State $ui)"
  Shot $label
  Close-Advanced $ui $PSBTN_OK
  $changes = Diff-Snapshot $before (Snapshot-All) $label
  $again = Open-Advanced $tab
  $shown = State $again
  Say "  opened again: $shown"
  Close-Advanced $again $PSBTN_CANCEL
  $script:found[$label] = @{ changes = $changes; shown = $shown }
}

# ---- run -----------------------------------------------------------------------------------

Say "=== session"
Say "  interactive=$([Environment]::UserInteractive) session=$((Get-Process -Id $PID).SessionId) culture=$((Get-UICulture).Name)"
Say "  $((Get-CimInstance Win32_OperatingSystem).Caption) $([Environment]::OSVersion.Version)"
Shot 'desktop'

Say "=== as found"
Show-Endpoints

foreach ($flow in @(@{ tab = 0; name = 'playback' }, @{ tab = 1; name = 'recording' })) {
  Say "=== $($flow.name): what the dialog shows, then Cancel"
  $before = Snapshot-All
  $ui = Open-Advanced $flow.tab
  if (-not $ui) { Say "  no $($flow.name) endpoint is listed in the Sound control panel"; continue }
  Say "  endpoint: '$($ui.endpoint)' (window '$($ui.title)')"
  Dump $ui.props
  Say "  shown: $(State $ui)"
  Shot "$($flow.name)-advanced-as-found"
  Close-Advanced $ui $PSBTN_CANCEL
  Diff-Snapshot $before (Snapshot-All) "$($flow.name): looked and pressed Cancel" | Out-Null

  Say "=== $($flow.name): open and press OK without changing anything"
  $before = Snapshot-All
  $ui = Open-Advanced $flow.tab
  Close-Advanced $ui $PSBTN_OK
  Diff-Snapshot $before (Snapshot-All) "$($flow.name): OK without a change" | Out-Null

  # Priority first, while exclusive control is still allowed: clearing 'Allow' also clears
  # 'Priority' in the dialog, so priority on its own can only be seen before that.
  Flip $flow.tab 'priority' 0 "$($flow.name)-priority-cleared"
  Flip $flow.tab 'priority' 1 "$($flow.name)-priority-checked"
  Flip $flow.tab 'allow' 0 "$($flow.name)-allow-cleared"
  Flip $flow.tab 'allow' 1 "$($flow.name)-allow-checked"
  Flip $flow.tab 'priority' 1 "$($flow.name)-priority-checked-again"
  Show-Endpoints
}

$Choices = @(
  @{ text = 'Mute all other sounds'; label = 'mute' },
  @{ text = 'Reduce the volume of other sounds by 80%'; label = 'reduce-80' },
  @{ text = 'Reduce the volume of other sounds by 50%'; label = 'reduce-50' },
  @{ text = 'Do nothing'; label = 'do-nothing' },
  @{ text = 'Reduce the volume of other sounds by 80%'; label = 'reduce-80-again' }
)

Say "=== communications: what the dialog shows, then Cancel"
$before = Snapshot-All
$sound = Open-Sound 3
Dump $sound
Shot 'communications-as-found'
Close-Window $sound $PSBTN_CANCEL
Diff-Snapshot $before (Snapshot-All) 'communications: looked and pressed Cancel' | Out-Null

foreach ($choice in $Choices) {
  $label = "communications-$($choice.label)"
  Say "=== $label"
  $before = Snapshot-All
  $sound = Open-Sound 3
  $radio = Find-Control $sound 'Button' "$($choice.text)*"
  $how = Set-Button $radio 1
  Say "  chose '$($choice.text)' with $how"
  Shot $label
  Close-Window $sound $PSBTN_OK
  $changes = Diff-Snapshot $before (Snapshot-All) $label
  $sound = Open-Sound 3
  $shown = ($Choices | ForEach-Object { $_.text } | Select-Object -Unique | Where-Object { [Win]::Checked((Find-Control $sound 'Button' "$_*")) -eq 1 }) -join ', '
  Say "  opened again, chosen: $shown"
  Close-Window $sound $PSBTN_CANCEL
  $script:found[$label] = @{ changes = $changes; shown = $shown }
}

# Leave each kind of state behind, so that Livecanary's own reader can be checked against it
# (product-reads.ps1): one playback device with priority cleared, one never changed, the
# recording device with exclusive use not allowed, and the Communications setting on Do nothing.
Flip 0 'priority' 0 'leave-playback-priority-cleared'
Flip 1 'allow' 0 'leave-recording-allow-cleared'
$sound = Open-Sound 3
Say "  leave Communications on 'Do nothing' with $(Set-Button (Find-Control $sound 'Button' 'Do nothing*') 1)"
Close-Window $sound $PSBTN_OK

Say "=== as left"
Show-Endpoints

Say "=== summary: what each change stored"
foreach ($label in $script:found.Keys) {
  Say "  $label"
  Say "    shown when opened again: $($script:found[$label].shown)"
  if ($script:found[$label].changes.Count -eq 0) { Say "    stored: (nothing changed)" }
  foreach ($c in $script:found[$label].changes) { Say "    stored: $c" }
}
Say "=== done"
