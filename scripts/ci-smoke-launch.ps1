# Launch RXTerm on Windows; require ready file or process alive for HoldSecs.
# Any early exit (including exit code 0) fails the smoke.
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
if (Test-Path -LiteralPath $readyFile) {
  Remove-Item -LiteralPath $readyFile -Force
}

$workDir = Split-Path -Parent $Binary
Write-Host "Smoke: launching $Binary (hold=${HoldSecs}s, ready=$readyFile, cwd=$workDir)"

# Real GUI launch (not Hidden) so WebView2 can initialize on hosted runners.
$proc = Start-Process `
  -FilePath $Binary `
  -WorkingDirectory $workDir `
  -PassThru `
  -WindowStyle Minimized

if (-not $proc) {
  throw "Start-Process returned no process object"
}

Write-Host "Smoke: pid=$($proc.Id)"
$deadline = (Get-Date).AddSeconds($HoldSecs)
$exitCodeForFail = 1

try {
  while ((Get-Date) -lt $deadline) {
    if (Test-Path -LiteralPath $readyFile) {
      Write-Host "Launch smoke OK (ready signal at $readyFile)"
      exit 0
    }

    $proc.Refresh()
    if ($proc.HasExited) {
      $code = $proc.ExitCode
      if ($null -eq $code) { $code = 1 }
      # Exit code 0 is still a smoke failure if it happened before ready/hold.
      Write-Error "Process exited early with code $code before ready/hold (${HoldSecs}s)"
      if ($code -eq 0) { exit 1 }
      exit $code
    }

    Start-Sleep -Milliseconds 250
  }

  $proc.Refresh()
  if (-not $proc.HasExited) {
    Write-Host "Launch smoke OK (alive for ${HoldSecs}s)"
    exit 0
  }

  $code = $proc.ExitCode
  if ($null -eq $code) { $code = 1 }
  Write-Error "Process died at end of hold with code $code"
  if ($code -eq 0) { exit 1 }
  exit $code
}
finally {
  try {
    $proc.Refresh()
    if (-not $proc.HasExited) {
      Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
    }
  } catch {
    # ignore cleanup errors
  }
  if (Test-Path -LiteralPath $readyFile) {
    Remove-Item -LiteralPath $readyFile -Force -ErrorAction SilentlyContinue
  }
}
