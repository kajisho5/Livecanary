# Verification only. Never shipped, never run by Livecanary, and no driver is kept in this
# repository: the driver is downloaded onto a throwaway GitHub Actions machine for this run.
#
# GitHub's Windows machines have no audio device. This starts the Windows audio service and,
# when no endpoint shows up, installs a virtual audio device so that there is something whose
# settings can be changed and read.
param([ValidateSet('scream', 'vbcable')][string]$Driver = 'scream')

$ErrorActionPreference = 'Stop'
$MMDevices = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio'

function Count-Endpoints {
  $n = 0
  foreach ($flow in 'Render', 'Capture') {
    $root = Join-Path $MMDevices $flow
    if (Test-Path $root) { $n += @(Get-ChildItem $root | Where-Object { $_.GetValue('DeviceState') -eq 1 }).Count }
  }
  return $n
}

function Trust-Publisher([string]$file) {
  $signature = Get-AuthenticodeSignature $file
  $cert = $signature.SignerCertificate
  if (-not $cert) { throw "$file carries no signature" }
  Write-Host "  signer: $($cert.Subject)"
  Write-Host "  valid: $($cert.NotBefore.ToString('yyyy-MM-dd')) to $($cert.NotAfter.ToString('yyyy-MM-dd')), status on this machine: $($signature.Status)"
  $store = New-Object System.Security.Cryptography.X509Certificates.X509Store('TrustedPublisher', 'LocalMachine')
  $store.Open('ReadWrite'); $store.Add($cert); $store.Close()
}

Write-Host "=== audio services"
foreach ($name in 'AudioEndpointBuilder', 'Audiosrv') {
  $service = Get-Service $name
  Write-Host "  $name as found: $($service.Status), start type $($service.StartType)"
  if ($service.Status -ne 'Running') { Start-Service $name }
  Write-Host "  $name now: $((Get-Service $name).Status)"
}
Start-Sleep -Seconds 3
Write-Host "  active audio endpoints before any driver: $(Count-Endpoints)"

$work = Join-Path $env:RUNNER_TEMP "virtual-audio-$Driver"
New-Item -ItemType Directory -Force -Path $work | Out-Null

if ($Driver -eq 'scream') {
  # Scream, a virtual sound card. https://github.com/duncanthrax/scream (Microsoft Public License)
  $url = 'https://github.com/duncanthrax/scream/releases/download/4.0/Scream4.0.zip'
  $zip = Join-Path $work 'Scream4.0.zip'
  Write-Host "=== downloading $url"
  Invoke-WebRequest $url -OutFile $zip -UseBasicParsing
  Write-Host "  sha256: $((Get-FileHash $zip -Algorithm SHA256).Hash)"
  Expand-Archive $zip -DestinationPath $work -Force
  Get-ChildItem $work -Recurse -File | ForEach-Object { Write-Host "  $($_.FullName.Substring($work.Length))" }
  $inf = Get-ChildItem $work -Recurse -Filter Scream.inf | Where-Object { $_.FullName -match 'x64' } | Select-Object -First 1
  $devcon = Get-ChildItem $work -Recurse -Filter 'devcon-x64.exe' | Select-Object -First 1
  Trust-Publisher (Join-Path $inf.DirectoryName 'Scream.cat')
  Write-Host "=== installing"
  & $devcon.FullName install $inf.FullName '*Scream'
  Write-Host "  devcon exit code: $LASTEXITCODE"
} else {
  # VB-CABLE, a virtual audio cable. https://vb-audio.com/Cable/ (donationware, VB-Audio Software)
  $url = 'https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack45.zip'
  $zip = Join-Path $work 'VBCABLE_Driver_Pack45.zip'
  Write-Host "=== downloading $url"
  Invoke-WebRequest $url -OutFile $zip -UseBasicParsing
  Write-Host "  sha256: $((Get-FileHash $zip -Algorithm SHA256).Hash)"
  Expand-Archive $zip -DestinationPath $work -Force
  Get-ChildItem $work -Recurse -File | ForEach-Object { Write-Host "  $($_.FullName.Substring($work.Length))" }
  Trust-Publisher (Get-ChildItem $work -Recurse -Filter '*.cat' | Where-Object { $_.Name -match '64' } | Select-Object -First 1).FullName
  Write-Host "=== installing"
  $setup = Join-Path $work 'VBCABLE_Setup_x64.exe'
  $process = Start-Process $setup -ArgumentList '-i', '-h' -Wait -PassThru
  Write-Host "  installer exit code: $($process.ExitCode)"
}

$deadline = (Get-Date).AddSeconds(60)
while ((Count-Endpoints) -eq 0 -and (Get-Date) -lt $deadline) { Start-Sleep -Seconds 2 }
Write-Host "=== active audio endpoints after installing $Driver`: $(Count-Endpoints)"
Get-PnpDevice -Class MEDIA, AudioEndpoint -ErrorAction SilentlyContinue | Format-Table Status, Class, FriendlyName -AutoSize | Out-String | Write-Host
if ((Count-Endpoints) -eq 0) { throw "no audio endpoint appeared after installing $Driver" }
