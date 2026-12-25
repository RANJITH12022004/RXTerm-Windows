# Launch RXTerm on Windows; require ready file from first paint, then a short liveness hold.
# Any early exit (including exit code 0) fails the smoke.
param(
  [Parameter(Mandatory = $true)][string]$Binary,
  [int]$HoldSecs = 8,
  [int]$PostReadySecs = 3
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path -LiteralPath $Binary)) {
  throw "Binary not found: $Binary"
}

if ($env:RXTERM_SMOKE_POST_READY_SECS) {
  $PostReadySecs = [int]$env:RXTERM_SMOKE_POST_READY_SECS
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
Write-Host "Smoke: launching $Binary (ready-wait=${HoldSecs}s, post-ready=${PostReadySecs}s, ready=$readyFile, cwd=$workDir)"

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
$ready = $false

try {
  while ((Get-Date) -lt $deadline) {
    if (Test-Path -LiteralPath $readyFile) {
      Write-Host "Smoke: ready signal at $readyFile"
      $ready = $true
      break
    }

    $proc.Refresh()
    if ($proc.HasExited) {
      $code = $proc.ExitCode
      if ($null -eq $code) { $code = 1 }
      Write-Error "Process exited early with code $code before ready/hold (${HoldSecs}s)"
      if ($code -eq 0) { exit 1 }
      exit $code
    }

    Start-Sleep -Milliseconds 250
  }

  if (-not $ready) {
    $proc.Refresh()
    if (-not $proc.HasExited) {
      Write-Error "No ready signal within ${HoldSecs}s (window/paint gate failed)"
      exit 1
    }
    $code = $proc.ExitCode
    if ($null -eq $code) { $code = 1 }
    Write-Error "Process exited early with code $code before ready/hold (${HoldSecs}s)"
    if ($code -eq 0) { exit 1 }
    exit $code
  }

  $postDeadline = (Get-Date).AddSeconds($PostReadySecs)
  while ((Get-Date) -lt $postDeadline) {
    $proc.Refresh()
    if ($proc.HasExited) {
      $code = $proc.ExitCode
      if ($null -eq $code) { $code = 1 }
      Write-Error "Process exited with code $code during post-ready liveness (${PostReadySecs}s)"
      if ($code -eq 0) { exit 1 }
      exit $code
    }
    Start-Sleep -Milliseconds 250
  }

  $proc.Refresh()
  if (-not $proc.HasExited) {
    Write-Host "Launch smoke OK (ready + alive ${PostReadySecs}s after paint)"
    exit 0
  }

  $code = $proc.ExitCode
  if ($null -eq $code) { $code = 1 }
  Write-Error "Process died at end of post-ready hold with code $code"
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
