# Empire Earth: The Art of Conquest - fetch + install (PowerShell, no Python, no gh).
# Run through update.bat. Uses Windows' built-in PowerShell; if git is missing it downloads
# a portable MinGit into this folder and uses that.
param(
    [string]$PlayDir = $PSScriptRoot,
    [string]$RepoUrl = "https://github.com/taislin/empire_earth_next",
    [string]$RepoBranch = "rust",
    [string]$ReleasesRepo = "Protryon/empire_earth_next",
    [string]$ExeRepo = "taislin/empire_earth_next",
    [string]$RepoPath = ""
)

$ErrorActionPreference = "Stop"

if (-not $RepoPath) { $RepoPath = Join-Path (Split-Path $PlayDir -Parent) "empire_earth_next" }
$PlayDir = (Resolve-Path $PlayDir).Path
if (-not (Test-Path $PlayDir)) { throw "play folder not found: $PlayDir" }
$cache = Join-Path $RepoPath "build\data_cache"

Write-Host "=== Empire Earth: The Art of Conquest - update + install ===" -ForegroundColor Cyan
Write-Host "Repo:  $RepoPath" -ForegroundColor DarkGray
Write-Host "Play:  $PlayDir" -ForegroundColor DarkGray
Write-Host ""

# --- 0. Find git, or download a portable MinGit into this folder ---
function Resolve-Git {
    $onPath = Get-Command git -ErrorAction SilentlyContinue
    if ($onPath) { return $onPath.Source }

    $gitDir = Join-Path $PlayDir "portable-git"
    $gitExe = Join-Path $gitDir "cmd\git.exe"
    if (Test-Path $gitExe) {
        Write-Host "[0] using portable git in $gitDir" -ForegroundColor Green
        return $gitExe
    }

    Write-Host "[0] git not found; downloading a portable MinGit ..." -ForegroundColor Yellow
    $api = "https://api.github.com/repos/git-for-windows/git/releases/latest"
    $rel = Invoke-RestMethod -Uri $api -Headers @{ "User-Agent" = "ee-aoc-update" }
    # the plain 64-bit MinGit zip (not busybox, not the 32-bit build)
    $asset = $rel.assets | Where-Object { $_.name -match '^MinGit-[0-9.]+-64-bit\.zip$' } | Select-Object -First 1
    if (-not $asset) { throw "no MinGit 64-bit zip in $($rel.tag_name)" }
    $tmp = Join-Path $env:TEMP "ee-aoc-mingit.zip"
    Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $tmp -UseBasicParsing
    New-Item -ItemType Directory -Force -Path $gitDir | Out-Null
    Expand-Archive -Path $tmp -DestinationPath $gitDir -Force
    Remove-Item $tmp -Force -ErrorAction SilentlyContinue
    if (-not (Test-Path $gitExe)) { throw "MinGit unpacked but $gitExe is missing" }
    Write-Host "[0] portable git ready in $gitDir" -ForegroundColor Green
    return $gitExe
}

$git = Resolve-Git
Write-Host "git:   $git" -ForegroundColor DarkGray
Write-Host ""

# --- 1. Clone or update the repo (git only) ---
if (-not (Test-Path (Join-Path $RepoPath ".git"))) {
    Write-Host "[1/4] git clone $RepoUrl ..." -ForegroundColor Cyan
    New-Item -ItemType Directory -Force -Path (Split-Path $RepoPath -Parent) | Out-Null
    & $git clone --branch $RepoBranch $RepoUrl $RepoPath
    if ($LASTEXITCODE -ne 0) { throw "git clone failed" }
} else {
    Write-Host "[1/4] git pull ..." -ForegroundColor Cyan
    & $git -C $RepoPath fetch origin $RepoBranch
    if ($LASTEXITCODE -ne 0) { throw "git fetch failed" }
    & $git -C $RepoPath merge "origin/$RepoBranch" --no-edit
    if ($LASTEXITCODE -ne 0) { throw "git merge failed" }
}

# --- 1b. Fetch the newest built exe from the rolling "windows-exe" release if it is newer ---
$exePath = Join-Path $PlayDir "EE-AOC.exe"
try {
    $exeRel = Invoke-RestMethod -Uri "https://api.github.com/repos/$ExeRepo/releases/tags/windows-exe" `
        -Headers @{ "User-Agent" = "ee-aoc-update" } -ErrorAction Stop
} catch {
    Write-Host "[exe] no windows-exe release on $ExeRepo yet; keeping the current exe" -ForegroundColor Green
    $exeRel = $null
}
if ($exeRel) {
    $exeAsset = $exeRel.assets | Where-Object { $_.name -eq "EE-AOC.exe" } | Select-Object -First 1
    if ($exeAsset) {
        $remoteTime = [datetime]$exeAsset.updated_at
        $localTime = if (Test-Path $exePath) { (Get-Item $exePath).LastWriteTimeUtc } else { [datetime]::MinValue }
        if ($remoteTime -gt $localTime) {
            Write-Host "[exe] newer exe on $ExeRepo ($($remoteTime.ToString('u')) > $($localTime.ToString('u'))); downloading" -ForegroundColor Yellow
            Invoke-WebRequest -Uri $exeAsset.browser_download_url -OutFile $exePath -UseBasicParsing
            (Get-Item $exePath).LastWriteTimeUtc = $remoteTime
        } else {
            Write-Host "[exe] current ($($localTime.ToString('u')))" -ForegroundColor Green
        }
    }
}

# --- 2. Ask about the optional 4x textures ---
Write-Host "Download the optional 4x textures (1.3 GB)? [y/N] " -ForegroundColor Yellow -NoNewline
$want4x = Read-Host
$parts = @("open-media-")
if ($want4x -match '^[Yy]') { $parts += "open-textures-4x-" }

# --- 3. Download the newest media release(s) from GitHub (PowerShell, no gh) ---
Write-Host "[2/4] resolving media releases on $ReleasesRepo ..." -ForegroundColor Cyan
$api = "https://api.github.com/repos/$ReleasesRepo/releases?per_page=100"
$releases = Invoke-RestMethod -Uri $api -Headers @{ "User-Agent" = "ee-aoc-update" }
$zips = @()
foreach ($prefix in $parts) {
    $rel = $releases | Where-Object { $_.tag_name -like "$prefix*" } | Select-Object -First 1
    if (-not $rel) { throw "no release tagged $prefix* on $ReleasesRepo" }
    $asset = $rel.assets | Where-Object { $_.name -like "*.zip" } | Select-Object -First 1
    if (-not $asset) { throw "$($rel.tag_name): no .zip asset" }
    $dest = Join-Path $cache $rel.tag_name
    New-Item -ItemType Directory -Force -Path $dest | Out-Null
    $zip = Join-Path $dest $asset.name
    if (-not (Test-Path $zip) -or ((Get-Item $zip).Length -ne $asset.size)) {
        Write-Host "  downloading $($rel.tag_name)/$($asset.name) ($([math]::Round($asset.size/1MB)) MB)" -ForegroundColor Yellow
        Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $zip -UseBasicParsing
    } else {
        Write-Host "  $($rel.tag_name) cached" -ForegroundColor Green
    }
    $zips += $zip
}

# --- 4. Install: media into the play folder, then db/ai from the repo ---
Write-Host "[3/4] installing media into $PlayDir ..." -ForegroundColor Cyan
foreach ($zip in $zips) {
    # Expand-Archive -Force overwrites; its Data/... lands beside the exe
    Expand-Archive -Path $zip -DestinationPath $PlayDir -Force
}

$data = Join-Path $PlayDir "Data"
New-Item -ItemType Directory -Force -Path $data | Out-Null

# keep the user's settings across the ai refresh
$config = Join-Path $PlayDir "config.yaml"
$settings = Join-Path $data "ai\ageofai\settings.lua"
$backupConfig = $null; $backupSettings = $null
if (Test-Path $config) { $backupConfig = [IO.File]::ReadAllBytes($config) }
if (Test-Path $settings) { $backupSettings = [IO.File]::ReadAllBytes($settings) }

Write-Host "  installing Data/db and Data/ai from the repo ..." -ForegroundColor Cyan
foreach ($part in @("db", "ai")) {
    $dst = Join-Path $data $part
    if (Test-Path $dst) { Remove-Item -Recurse -Force $dst }
    Copy-Item -Recurse -Force (Join-Path $RepoPath "data\$part") $dst
}

if ($backupConfig) { [IO.File]::WriteAllBytes($config, $backupConfig); Write-Host "  preserved config.yaml" -ForegroundColor Green }
if ($backupSettings) {
    $settingsDir = Split-Path $settings -Parent
    New-Item -ItemType Directory -Force -Path $settingsDir | Out-Null
    [IO.File]::WriteAllBytes($settings, $backupSettings)
    Write-Host "  preserved settings.lua (LLM key, voice settings)" -ForegroundColor Green
}

# seed the AgeOfAI options file only if missing, so user edits survive
$opts = Join-Path $data "Random Map Scripts\AgeOfAI Options.txt"
$srcOpts = Join-Path $RepoPath "tools\AgeOfAI Options.txt"
if (-not (Test-Path $opts) -and (Test-Path $srcOpts)) {
    New-Item -ItemType Directory -Force -Path (Split-Path $opts -Parent) | Out-Null
    Copy-Item $srcOpts $opts
    Write-Host "  seeded AgeOfAI Options.txt" -ForegroundColor Green
}

# --- 5. Done ---
Write-Host "[4/4] done: run $(Join-Path $PlayDir 'EE-AOC.exe')" -ForegroundColor Green
Write-Host "(The .pdb is optional, only for crash analysis.)"
