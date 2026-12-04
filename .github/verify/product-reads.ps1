# Verification only. Runs after audio-settings.ps1 on the same throwaway machine.
#
# Runs Livecanary's own read-only probe and checks that what it reads for each audio endpoint
# and for the Communications setting matches what the Sound control panel left behind:
#   CABLE Input   (playback)  'Allow' checked, 'Priority' cleared  -> allowed
#   CABLE In 16ch (playback)  never changed, no value stored       -> priority (Windows' default)
#   CABLE Output  (recording) 'Allow' cleared                      -> off
#   Communications 'Do nothing'                                    -> off
param([string]$Probe = 'target\release\livecanary-probe.exe')

$ErrorActionPreference = 'Stop'
$json = & $Probe --pretty --require-audio-list
if ($LASTEXITCODE -ne 0) { throw "the probe failed with exit code $LASTEXITCODE" }
$sheet = ($json -join "`n" | ConvertFrom-Json).facts

Write-Host "=== what Livecanary read"
foreach ($e in $sheet.audio) {
  Write-Host ("  {0} [{1}]: exclusive={2} ({3})" -f $e.name, $e.flow, $e.exclusive.value, $e.exclusive.status)
  Write-Host ("      how: {0}" -f $e.exclusive.how)
}
$duck = $sheet.facts.'os.communications_ducking'
Write-Host ("  communications: {0} ({1})" -f $duck.value, $duck.status)
Write-Host ("      how: {0}" -f $duck.how)

$expected = @(
  @{ name = 'CABLE Input*'; flow = 'playback'; value = 'allowed' },
  @{ name = 'CABLE In 16*'; flow = 'playback'; value = 'priority' },
  @{ name = 'CABLE Output*'; flow = 'recording'; value = 'off' }
)
$wrong = @()
foreach ($want in $expected) {
  $hit = @($sheet.audio | Where-Object { $_.name -like $want.name -and $_.flow -eq $want.flow })
  if ($hit.Count -ne 1) { $wrong += "expected one $($want.flow) endpoint like '$($want.name)', found $($hit.Count)"; continue }
  if ($hit[0].exclusive.status -ne 'confirmed' -or $hit[0].exclusive.value -ne $want.value) {
    $wrong += "$($hit[0].name): expected $($want.value), read $($hit[0].exclusive.value) ($($hit[0].exclusive.status))"
  }
}
if ($duck.status -ne 'confirmed' -or $duck.value -ne 'off') { $wrong += "communications: expected off, read $($duck.value) ($($duck.status))" }

Write-Host "=== result"
if ($wrong.Count -gt 0) { $wrong | ForEach-Object { Write-Host "  MISMATCH: $_" }; throw "$($wrong.Count) mismatch(es)" }
Write-Host "  everything Livecanary read matches what the Sound control panel left"
