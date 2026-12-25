# Launch RXTerm on Windows; require ready file or process alive for HoldSecs.
# Fails on early exit / non-zero crash.
param(
  [Parameter(Mandatory = $true)][string]$Binary,
  [int]$HoldSecs = 8
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path -LiteralPath $Binary)) {
  throw "Binary not found: $Binary"
}

$readyFile = if ($env:RXTERM_CI_READY_FILE) {
  $env:RXTERM_CI_READY_FILE
} else {
  Join-Path $env:TEMP ("rxterm-ready-{0}.txt" -f [guid]::NewGuid().ToString("N"))
}
$env:RXTERM_CI_READY_FILE = $readyFile
if (Test-Path -LiteralPath $readyFile) { Remove-Item -LiteralPath $readyFile -Force }

$proc = Start-Process -FilePath $Binary -PassThru -WindowStyle Hidden
$deadline = (Get-Date).AddSeconds($HoldSecs)

try {
  while ((Get-Date) -lt $deadline) {
    if (Test-Path -LiteralPath $readyFile) {
      Write-Host "Launch smoke OK (ready signal at $readyFile)"
      exit 0
    }
    $proc.Refresh()
    if ($proc.HasExited) {
      $code = $proc.ExitCode
      throw "Process exited early with code $code before ready/hold (${HoldSecs}s)"
    }
    Start-Sleep -Milliseconds 250
  }

  $proc.Refresh()
  if (-not $proc.HasExited) {
    Write-Host "Launch smoke OK (alive for ${HoldSecs}s)"
    exit 0
  }

  throw "Process died at end of hold with code $($proc.ExitCode)"
}
finally {
  if (-not $proc.HasExited) {
    Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
  }
  if (Test-Path -LiteralPath $readyFile) {
    Remove-Item -LiteralPath $readyFile -Force -ErrorAction SilentlyContinue
  }
}
