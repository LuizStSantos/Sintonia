# Sobe o MediaMTX do soak no Windows (PowerShell). Equivalente a mediamtx.sh.
# Uso:   .\soak\mediamtx.ps1 [-Pasta C:\temp\mediamtx] [-Versao 1.21.4]
# Parar: Stop-Process -Id (Get-Content <Pasta>\mediamtx.pid)
param(
  [string]$Pasta = $(if ($env:RUNNER_TEMP) { Join-Path $env:RUNNER_TEMP 'mediamtx-sintonia-social' } else { Join-Path $env:TEMP 'mediamtx-sintonia-social' }),
  [string]$Versao = $(if ($env:MEDIAMTX_VERSION) { $env:MEDIAMTX_VERSION } else { '1.21.4' })
)
$ErrorActionPreference = 'Stop'
$Versao = $Versao.TrimStart('v')
$arq = if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'arm64' } else { 'amd64' }
New-Item -ItemType Directory -Force -Path $Pasta | Out-Null
$exe = Join-Path $Pasta 'mediamtx.exe'
if (-not (Test-Path $exe)) {
  $pacote = "mediamtx_v${Versao}_windows_${arq}.zip"
  $url = "https://github.com/bluenviron/mediamtx/releases/download/v${Versao}/$pacote"
  Write-Host "== baixando $url"
  $zip = Join-Path $Pasta $pacote
  Invoke-WebRequest -Uri $url -OutFile $zip -UseBasicParsing
  Expand-Archive -Path $zip -DestinationPath $Pasta -Force
  Remove-Item $zip
}
Copy-Item (Join-Path $PSScriptRoot 'mediamtx.yml') (Join-Path $Pasta 'mediamtx.yml') -Force
Write-Host "== subindo o MediaMTX $Versao (windows/$arq)"
$p = Start-Process -FilePath $exe -ArgumentList 'mediamtx.yml' -WorkingDirectory $Pasta `
  -RedirectStandardOutput (Join-Path $Pasta 'mediamtx.log') -RedirectStandardError (Join-Path $Pasta 'mediamtx.err') `
  -PassThru -WindowStyle Hidden
$p.Id | Set-Content (Join-Path $Pasta 'mediamtx.pid')
for ($i = 0; $i -lt 30; $i++) {
  try {
    Invoke-RestMethod -Uri 'http://127.0.0.1:9997/v3/paths/list' -TimeoutSec 2 | Out-Null
    Write-Host "MediaMTX no ar: RTMP 1935, RTSP 8554, SRT 8890, API 9997 (pasta: $Pasta)"
    exit 0
  } catch { Start-Sleep -Seconds 1 }
}
Write-Host 'a Control API do MediaMTX não respondeu em 30 s'
Get-Content (Join-Path $Pasta 'mediamtx.log') -Tail 20
exit 1
