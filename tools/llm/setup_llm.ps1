<#
.SYNOPSIS
    Set up a local LLM server (llama.cpp) and download one of LiquidAI's LFM models.

.DESCRIPTION
    Downloads the llama.cpp Windows binary (if not already present) and one of three
    LFM models (Q4_K_M), then prints the config.yaml lines to enable it in the game.
    Self-contained: uses only PowerShell and tools built into Windows 10/11.

.PARAMETER Model
    Model option 1, 2 or 3 (skip the interactive prompt).

.PARAMETER Gpu
    Which llama.cpp build to use: cpu (default), vulkan, cuda.

.PARAMETER Force
    Re-download even if files are already present.

.PARAMETER Start
    Launch the server after installing.
#>
param(
    [ValidateSet(1,2,3)]
    [int]$Model = 0,
    [ValidateSet("cpu","vulkan","cuda")]
    [string]$Gpu = "cpu",
    [switch]$Force,
    [switch]$Start
)

$ErrorActionPreference = "Stop"

$Root = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$Install = Join-Path $Root "build\llm"
$ModelsDir = Join-Path $Install "models"
$LlamaDir = Join-Path $Install "llama.cpp"
$ServerName = "llama-server.exe"

$Models = @(
    @{ Num=1; Name="LFM2.5-350M (Q4_K_M)"; Repo="LiquidAI/LFM2.5-350M-GGUF"; File="LFM2.5-350M-Q4_K_M.gguf"; Size="~210 MB download, ~300 MB RAM"; Desc="Smallest and fastest. Best on low-end PCs; short, quick replies. Recommended for talking in character." },
    @{ Num=2; Name="LFM2.5-1.2B-Instruct (Q4_K_M)"; Repo="LiquidAI/LFM2.5-1.2B-Instruct-GGUF"; File="LFM2.5-1.2B-Instruct-Q4_K_M.gguf"; Size="~730 MB download, ~1 GB RAM"; Desc="Good middle ground: better wording than the 350M, still comfortable on a modern PC." },
    @{ Num=3; Name="LFM3-1.7B (Q4_K_M)"; Repo="LiquidAI/LFM3-1.7B-GGUF"; File="LFM3-1.7B-Q4_K_M.gguf"; Size="~1.0 GB download, ~1.5 GB RAM"; Desc="Best quality and coherence, but slower on CPU and heavier in RAM." }
)

function Find-ExistingServer {
    if (-not (Test-Path $LlamaDir)) { return $null }
    $found = Get-ChildItem -Path $LlamaDir -Recurse -Filter $ServerName -ErrorAction SilentlyContinue | Select-Object -First 1
    return $found.FullName
}

function Get-AssetPattern {
    $arch = if ([Environment]::Is64BitOperatingSystem) {
        if ($env:PROCESSOR_ARCHITECTURE -eq "ARM64") { "arm64" } else { "x64" }
    } else { "x64" }
    switch ($Gpu) {
        "cuda"   { return "llama-*-bin-win-cuda-12.4-$arch.zip" }
        "vulkan" { return "llama-*-bin-win-vulkan-$arch.zip" }
        default  { return "llama-*-bin-win-cpu-$arch.zip" }
    }
}

function Find-LlamaAsset {
    Write-Host "Querying latest llama.cpp release with binaries..."
    $releases = Invoke-RestMethod -Uri "https://api.github.com/repos/ggml-org/llama.cpp/releases?per_page=10" -Headers @{ "User-Agent" = "empire_earth_next-setup_llm" }
    $pattern = Get-AssetPattern
    foreach ($rel in $releases) {
        $match = $rel.assets | Where-Object { $_.name -like $pattern } | Select-Object -First 1
        if ($match) {
            Write-Host "Latest release with binaries: $($rel.tag_name)"
            Write-Host "Asset: $($match.name) ($([math]::Round($match.size/1e6)) MB)"
            return @{ Tag = $rel.tag_name; Asset = $match }
        }
    }
    throw "no release asset matched $pattern in the last 10 releases"
}

function Install-Llama {
    $existing = Find-ExistingServer
    if ($existing -and -not $Force) {
        Write-Host "llama.cpp already installed: $existing"
        return $existing
    }
    $info = Find-LlamaAsset
    $archive = Join-Path $Install $info.Asset.name
    if (-not (Test-Path $archive) -or $Force) {
        Write-Host "Downloading $($info.Asset.browser_download_url)"
        Invoke-WebRequest -Uri $info.Asset.browser_download_url -OutFile $archive
    }
    if (Test-Path $LlamaDir) { Remove-Item -Recurse -Force $LlamaDir }
    New-Item -ItemType Directory -Force -Path $LlamaDir | Out-Null
    Write-Host "Extracting..."
    Expand-Archive -Path $archive -DestinationPath $LlamaDir -Force
    $server = Get-ChildItem -Path $LlamaDir -Recurse -Filter $ServerName | Select-Object -First 1
    if (-not $server) { throw "llama-server not found after extracting $archive" }
    Write-Host "Installed server: $($server.FullName)"
    return $server.FullName
}

function Choose-Model {
    if ($Model -ne 0) {
        return ($Models | Where-Object { $_.Num -eq $Model } | Select-Object -First 1)
    }
    Write-Host ""
    Write-Host "Choose a model to download (Q4_K_M quantization):"
    Write-Host ""
    foreach ($m in $Models) {
        Write-Host "  $($m.Num). $($m.Name)"
        Write-Host "     $($m.Size)"
        Write-Host "     $($m.Desc)"
        Write-Host ""
    }
    while ($true) {
        $choice = Read-Host "Enter 1, 2 or 3"
        if ($choice -in @("1","2","3")) {
            return ($Models | Where-Object { $_.Num -eq [int]$choice } | Select-Object -First 1)
        }
        Write-Host "Please type 1, 2 or 3."
    }
}

function Download-Model($m) {
    $dest = Join-Path $ModelsDir $m.File
    if ((Test-Path $dest) -and -not $Force) {
        Write-Host "Model already present: $dest"
        return $dest
    }
    $url = "https://huggingface.co/$($m.Repo)/resolve/main/$($m.File)"
    Write-Host "Downloading $url"
    Invoke-WebRequest -Uri $url -OutFile $dest
    return $dest
}

function Write-Launcher($server, $modelPath) {
    $bat = Join-Path $Install "start_llm.bat"
    $content = "@echo off`r`n`"$server`" -m `"$modelPath`" --host 127.0.0.1 --port 1234 -c 4096`r`n"
    Set-Content -Path $bat -Value $content -Encoding ASCII
    Write-Host "Wrote $bat"
}

function Show-Config($m, $modelPath) {
    Write-Host ""
    Write-Host ("=" * 72)
    Write-Host "Setup complete."
    Write-Host ""
    Write-Host "Start the server with:"
    Write-Host "  $(Join-Path $Install 'start_llm.bat')"
    Write-Host ""
    Write-Host "Then add these lines to your config.yaml (next to the game exe / data root):"
    Write-Host ""
    Write-Host "  llm:"
    Write-Host "    enabled: true"
    Write-Host "    url: http://localhost:1234/v1/chat/completions"
    Write-Host "    model: $($m.File -replace '\.gguf$','')"
    Write-Host "    lines: true"
    Write-Host "    chat: true"
    Write-Host "    timeout: 20"
    Write-Host ""
    Write-Host "Model file: $modelPath"
    Write-Host "Server:     $server"
    Write-Host ("=" * 72)
}

# main
New-Item -ItemType Directory -Force -Path $Install | Out-Null
New-Item -ItemType Directory -Force -Path $ModelsDir | Out-Null

$server = Install-Llama
$m = Choose-Model
$modelPath = Download-Model $m
Write-Launcher $server $modelPath
Show-Config $m $modelPath

if ($Start) {
    Write-Host ""
    Write-Host "Starting server..."
    Start-Process -FilePath $server -ArgumentList "-m","$modelPath","--host","127.0.0.1","--port","1234","-c","4096"
    Write-Host "Server launched."
}
