# Probes of the optional AI models: integrity, speed, quality and tags. Run from check.ps1 after
# the release build. SORTYPIX_AI_DIR names the ai-dev root (models/, corpus/, calibration/);
# default %LOCALAPPDATA%\Sortypix\ai-dev on Windows.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    if (-not $env:SORTYPIX_AI_DIR) { $env:SORTYPIX_AI_DIR = Join-Path $env:LOCALAPPDATA 'Sortypix\ai-dev' }
    python -I scripts/ai/fetch-models.py --check --dir $env:SORTYPIX_AI_DIR
    if ($LASTEXITCODE -ne 0) { Write-Output 'FAIL fetch-models.py --check'; exit 1 }
    # A stale report must not satisfy the existence check below.
    foreach ($report in 'ai-speed.txt', 'ai-quality.txt', 'ai-tags.txt') {
        Remove-Item (Join-Path $root "target/reports/$report") -ErrorAction SilentlyContinue
    }
    foreach ($probe in 'ai_speed', 'ai_quality', 'ai_tags') {
        & (Join-Path $root "target/release/examples/$probe.exe")
        if ($LASTEXITCODE -ne 0) { Write-Output "FAIL $probe"; exit 1 }
    }
    foreach ($report in 'ai-speed.txt', 'ai-quality.txt', 'ai-tags.txt') {
        if (-not (Test-Path (Join-Path $root "target/reports/$report"))) {
            Write-Output "FAIL missing report $report"; exit 1
        }
    }
    Write-Output 'AI probes: OK'
} finally { Pop-Location }
