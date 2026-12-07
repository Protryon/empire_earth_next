<#
.SYNOPSIS
    Launch the locally installed LLM server (llama.cpp) for Empire Earth: Age of AI.

.DESCRIPTION
    Starts build\llm\llama.cpp\llama-server.exe with the model chosen during setup,
    waits until it answers on http://localhost:1234, then prints the ready URL.
    Stop it with Ctrl+C in this window (or kill the llama-server process).
#>
param(
    [int]$Port = 1234,
    [switch]$Foreground
)

$ErrorActionPreference = "Stop"

$Root = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$Base = Join-Path $Root "build\llm"
$Server = Join-Path $Base "llama.cpp\llama-server.exe"

if (-not (Test-Path $Server)) {
    throw "llama-server not found. Run tools\llm\setup_llm.bat first."
}

# find the model (newest .gguf in models\)
$ModelDir = Join-Path $Base "models"
$Model = Get-ChildItem -Path $ModelDir -Filter "*.gguf" -ErrorAction SilentlyContinue |
         Sort-Object LastWriteTime -Descending | Select-Object -First 1
if (-not $Model) {
    throw "No .gguf model found in $ModelDir. Run tools\llm\setup_llm.bat first."
}

# already running?
try {
    $null = Invoke-WebRequest -Uri "http://127.0.0.1:$Port/health" -UseBasicParsing -TimeoutSec 2
    Write-Host "LLM server already running on http://127.0.0.1:$Port"
    exit 0
} catch { }

$args = @("-m", $Model.FullName, "--host", "127.0.0.1", "--port", "$Port", "-c", "4096")
Write-Host "Starting: $Server"
Write-Host "Model:    $($Model.Name)"
Write-Host "Port:     $Port"

if ($Foreground) {
    & $Server @args
    exit $LASTEXITCODE
}

$proc = Start-Process -FilePath $Server -ArgumentList $args -PassThru -WindowStyle Hidden
Write-Host "PID:      $($proc.Id)"

# wait for readiness
$deadline = (Get-Date).AddSeconds(60)
$ready = $false
while ((Get-Date) -lt $deadline) {
    Start-Sleep -Seconds 2
    if ($proc.HasExited) { throw "llama-server exited (code $($proc.ExitCode))." }
    try {
        $null = Invoke-WebRequest -Uri "http://127.0.0.1:$Port/health" -UseBasicParsing -TimeoutSec 2
        $ready = $true
        break
    } catch { }
}
if (-not $ready) {
    Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
    throw "Server did not become ready within 60 s."
}

Write-Host ""
Write-Host "LLM server ready: http://127.0.0.1:$Port/v1/chat/completions"
Write-Host "Use Ctrl+C is not needed; stop with:  Stop-Process -Id $($proc.Id)"
Write-Host "Or run:  Get-Process llama-server | Stop-Process"