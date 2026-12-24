# -SkipAI: no benchmark or diagnostic with the AI models (check.ps1 passes its own -SkipAI).
param([switch]$SkipAI)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$run = Join-Path $root ('target/check-' + [Guid]::NewGuid().ToString('N'))
$photos = Join-Path $run 'photos'
$screens = Join-Path $run 'ui'
$benchmark = Join-Path $run 'benchmark'
& (Join-Path $root 'target/release/examples/fixtures.exe') $photos
if ($LASTEXITCODE -ne 0) { throw 'Fixture generation failed' }
$before = @(Get-ChildItem -LiteralPath $photos -File | Sort-Object Name | Get-FileHash | Select-Object -ExpandProperty Hash)
# A folder full of animated GIFs runs the same native benchmark: they must play within budgets.
$gifs = Join-Path $run 'gifs'
$gifBenchmark = Join-Path $run 'gif-benchmark'
& (Join-Path $root 'target/release/examples/fixtures.exe') $gifs '--gif'
if ($LASTEXITCODE -ne 0) { throw 'GIF fixture generation failed' }
$exe = Join-Path $root 'target/release/sortypix.exe'
$peaks = @{}
# Sortypix as most people have it: without the AI pack. The runs that need it name its folder.
$previousAiDir = $env:SORTYPIX_AI_DIR
$aiRoot = $previousAiDir
if (-not $aiRoot) { $aiRoot = Join-Path $env:LOCALAPPDATA 'Sortypix\ai-dev' }
$noModels = Join-Path $run 'no-models'
$env:SORTYPIX_AI_DIR = $noModels
foreach ($mode in @(@('--diagnostic', $screens, $photos), @('--benchmark', $benchmark, $photos), @('--benchmark', $gifBenchmark, $gifs))) {
    $arguments = @($mode[0], ('"' + $mode[2] + '"'), ('"' + $mode[1] + '"'))
    $process = Start-Process -FilePath $exe -ArgumentList $arguments -WindowStyle Hidden -PassThru
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $peakBytes = [long]0
    while (-not $process.WaitForExit(100)) {
        $process.Refresh()
        if (-not $process.HasExited) { $peakBytes = [Math]::Max($peakBytes, $process.PeakWorkingSet64) }
        if ($timer.Elapsed.TotalSeconds -gt 65) { Stop-Process -Id $process.Id; throw 'UI diagnostic timeout' }
    }
    if ($process.ExitCode -ne 0) { throw "UI exited with $($process.ExitCode)" }
    $failure = Join-Path $mode[1] 'FAIL.txt'
    if (Test-Path $failure) { throw ([IO.File]::ReadAllText($failure)) }
    $pass = Join-Path $mode[1] 'PASS.txt'
    if (-not (Test-Path $pass)) { throw "No successful UI report in $($mode[1])" }
    Write-Output ([IO.File]::ReadAllText($pass))
    $memory = ('Peak working set ({0}): {1:N1} MiB' -f $mode[0], ($peakBytes / 1MB))
    [IO.File]::WriteAllText((Join-Path $mode[1] 'memory.txt'), $memory)
    Write-Output $memory
    $peaks[$mode[1]] = $peakBytes
}
# Budgets: 192 MiB of animations + 256 MiB of stills + about 110 MiB of baseline process.
$gifReport = [IO.File]::ReadAllText((Join-Path $gifBenchmark 'PASS.txt'))
if ($gifReport -notmatch 'Animations loaded: (\d+)' -or [int]$Matches[1] -lt 12) { throw "GIFs did not animate: $gifReport" }
if ($peaks[$gifBenchmark] -gt 600MB) { throw ('GIF benchmark exceeded 600 MiB: {0:N1} MiB' -f ($peaks[$gifBenchmark] / 1MB)) }
# With the AI models: the same native benchmark on 200 camera-sized JPEGs while the analysis
# runs, with the same budgets (the benchmark itself refuses a measure taken once the analysis is
# over). Sortypix without them runs first on the same folder, as the reference.
if ($SkipAI) { Write-Output 'AI benchmark and AI UI diagnostic: SKIPPED (-SkipAI)' }
elseif (-not (Test-Path (Join-Path $aiRoot 'models'))) {
    Write-Output 'AI benchmark and AI UI diagnostic: SKIPPED (no models)'
} else {
    # Generated once under target/ (never in the repository) and reused.
    $large = Join-Path $root 'target/ai-benchmark-photos'
    & (Join-Path $root 'target/release/examples/fixtures.exe') $large '--large'
    if ($LASTEXITCODE -ne 0) { throw 'Large fixture generation failed' }
    try {
        foreach ($mode in @(@($noModels, (Join-Path $run 'large-benchmark')), @($aiRoot, (Join-Path $run 'ai-benchmark')))) {
            $env:SORTYPIX_AI_DIR = $mode[0]
            # A fresh probe folder each run: no embedding is cached, the analysis really runs.
            $process = Start-Process -FilePath $exe -ArgumentList @('--benchmark', ('"' + $large + '"'), ('"' + $mode[1] + '"')) -WindowStyle Hidden -PassThru
            if (-not $process.WaitForExit(60000)) { Stop-Process -Id $process.Id; throw "Benchmark timeout: $($mode[1])" }
            if ($process.ExitCode -ne 0) { throw "Benchmark exited with $($process.ExitCode): $($mode[1])" }
            $failure = Join-Path $mode[1] 'FAIL.txt'
            if (Test-Path $failure) { throw ("$($mode[1]): " + [IO.File]::ReadAllText($failure)) }
            $pass = Join-Path $mode[1] 'PASS.txt'
            if (-not (Test-Path $pass)) { throw "No successful benchmark report in $($mode[1])" }
            Write-Output ('{0} on 200 photos of 4000 x 3000:' -f (Split-Path -Leaf $mode[1]))
            Write-Output ([IO.File]::ReadAllText($pass))
        }
    } finally { $env:SORTYPIX_AI_DIR = $noModels }
    $aiReport = [IO.File]::ReadAllText((Join-Path $run 'ai-benchmark/PASS.txt'))
    if ($aiReport -notmatch 'AI analysis at end: ready') { throw "AI benchmark ran without the analysis: $aiReport" }
    $aiReports = Join-Path $root 'target/reports'
    [IO.Directory]::CreateDirectory($aiReports) | Out-Null
    Copy-Item -LiteralPath (Join-Path $run 'ai-benchmark/performance.txt') -Destination (Join-Path $aiReports 'ui-ai-performance.txt')
    Write-Output 'AI benchmark during analysis: PASS'
    # The diagnostic with the models: the stages above, then the analysis of the fixtures, marks,
    # Reject suggested and Ctrl+Z, search and every order of the menu (plan 4, task 4.5).
    $aiPhotos = Join-Path $run 'ai-photos'
    $aiScreens = Join-Path $run 'ai-ui'
    & (Join-Path $root 'target/release/examples/fixtures.exe') $aiPhotos
    if ($LASTEXITCODE -ne 0) { throw 'AI fixture generation failed' }
    $aiBefore = @(Get-ChildItem -LiteralPath $aiPhotos -File | Sort-Object Name | Get-FileHash | Select-Object -ExpandProperty Hash)
    $env:SORTYPIX_AI_DIR = $aiRoot
    try {
        $process = Start-Process -FilePath $exe -ArgumentList @('--diagnostic', ('"' + $aiPhotos + '"'), ('"' + $aiScreens + '"')) -WindowStyle Hidden -PassThru
        if (-not $process.WaitForExit(180000)) { Stop-Process -Id $process.Id; throw 'AI UI diagnostic timeout' }
        if ($process.ExitCode -ne 0) { throw "AI UI diagnostic exited with $($process.ExitCode)" }
    } finally { $env:SORTYPIX_AI_DIR = $noModels }
    $failure = Join-Path $aiScreens 'FAIL.txt'
    if (Test-Path $failure) { throw ('AI UI diagnostic: ' + [IO.File]::ReadAllText($failure)) }
    $pass = Join-Path $aiScreens 'PASS.txt'
    if (-not (Test-Path $pass)) { throw "No successful AI UI report in $aiScreens" }
    Write-Output ([IO.File]::ReadAllText($pass))
    $aiAfter = @(Get-ChildItem -LiteralPath $aiPhotos -File | Sort-Object Name | Get-FileHash | Select-Object -ExpandProperty Hash)
    if (Compare-Object $aiBefore $aiAfter) { throw 'AI UI actions and undo changed fixture bytes' }
    if ((Get-ChildItem -LiteralPath $aiPhotos -Directory).Count -ne 0) { throw 'AI UI undo left a sorting directory behind' }
    Write-Output "AI UI diagnostic and byte restoration: PASS ($aiScreens)"
}
# Series: a written scenario with real clicks and keys. Nothing is decided on a stack before it
# is seen, one gesture sorts it, Ctrl+Z restores it, and every byte is still there at the end.
$series = Join-Path $run 'series'
$seriesPlay = Join-Path $run 'series-play'
& (Join-Path $root 'target/release/examples/fixtures.exe') $series '--series'
if ($LASTEXITCODE -ne 0) { throw 'Series fixture generation failed' }
$seriesBefore = @(Get-ChildItem -LiteralPath $series -File | Get-FileHash | Select-Object -ExpandProperty Hash | Sort-Object)
[IO.Directory]::CreateDirectory($seriesPlay) | Out-Null
$steps = @(
    'window 1200 800', 'wait 600', 'settle', 'wait 1000', 'settle', 'scenes 6', 'shot grid',
    # A stack clicked to reject opens; a nervous second click decides nothing.
    'click Series-01.jpg right', 'wait 40', 'key ArrowDown', 'wait 500', 'settle', 'expect 14', 'shot series',
    'key ArrowDown', 'wait 600', 'settle', 'expect 11', 'key Z ctrl', 'wait 600', 'settle', 'expect 14',
    # The second shot kept, the two others rejected.
    'click Series-01.jpg', 'wait 500', 'settle', 'key 2', 'wait 600', 'settle', 'expect 11', 'scenes 5', 'shot after')
[IO.File]::WriteAllLines((Join-Path $seriesPlay 'play.txt'), [string[]]$steps)
$process = Start-Process -FilePath $exe -ArgumentList @('--play', ('"' + $series + '"'), ('"' + $seriesPlay + '"')) -WindowStyle Hidden -PassThru
if (-not $process.WaitForExit(65000)) { Stop-Process -Id $process.Id; throw 'Series scenario timeout' }
$failure = Join-Path $seriesPlay 'FAIL.txt'
if (Test-Path $failure) { throw ('Series scenario: ' + [IO.File]::ReadAllText($failure)) }
if (-not (Test-Path (Join-Path $seriesPlay 'PASS.txt'))) { throw "No successful series report in $seriesPlay" }
$kept = @(Get-ChildItem -LiteralPath (Join-Path $series 'keep') -File | Select-Object -ExpandProperty Name)
$rejected = @(Get-ChildItem -LiteralPath (Join-Path $series 'rejected') -File | Select-Object -ExpandProperty Name | Sort-Object)
if (($kept -join ' ') -ne 'Series-02.jpg' -or ($rejected -join ' ') -ne 'Series-01.jpg Series-03.jpg') { throw "Series sorted wrongly: keep $kept, rejected $rejected" }
$seriesAfter = @(Get-ChildItem -LiteralPath $series -File -Recurse | Get-FileHash | Select-Object -ExpandProperty Hash | Sort-Object)
if (Compare-Object $seriesBefore $seriesAfter) { throw 'Sorting series lost or changed a file' }
Write-Output "Series scenario: PASS ($seriesPlay)"
$session = Join-Path $run 'session'
$other = Join-Path $run 'other'
& (Join-Path $root 'target/release/examples/fixtures.exe') $other
if ($LASTEXITCODE -ne 0) { throw 'Session fixture generation failed' }
foreach ($mode in @('--session-store', '--session-restore', '--session-other')) {
    $source = if ($mode -eq '--session-other') { $other } else { $photos }
    $process = Start-Process -FilePath $exe -ArgumentList @($mode, ('"' + $source + '"'), ('"' + $session + '"')) -WindowStyle Hidden -PassThru
    if (-not $process.WaitForExit(20000)) { Stop-Process -Id $process.Id; throw 'Session probe timeout' }
    if ($process.ExitCode -ne 0) { throw "Session probe exited with $($process.ExitCode)" }
    if (Test-Path (Join-Path $session 'FAIL.txt')) { throw ([IO.File]::ReadAllText((Join-Path $session 'FAIL.txt'))) }
    $report = Join-Path $session ($mode.TrimStart('-') + '.PASS.txt')
    if (-not (Test-Path $report)) { throw "Session report missing: $mode" }
    Write-Output ([IO.File]::ReadAllText($report))
}
$after = @(Get-ChildItem -LiteralPath $photos -File | Sort-Object Name | Get-FileHash | Select-Object -ExpandProperty Hash)
if (Compare-Object $before $after) { throw 'UI actions and undo changed fixture bytes' }
if ((Get-ChildItem -LiteralPath $photos -Directory).Count -ne 0) { throw 'Undo left a sorting directory behind' }
$reports = Join-Path $root 'target/reports'
[IO.Directory]::CreateDirectory($reports) | Out-Null
[IO.File]::WriteAllText((Join-Path $reports 'latest-ui.txt'), $run, (New-Object Text.UTF8Encoding($false)))
Copy-Item -LiteralPath (Join-Path $benchmark 'performance.txt') -Destination (Join-Path $reports 'ui-performance.txt')
Write-Output "UI and byte restoration: PASS ($run)"
$env:SORTYPIX_AI_DIR = $previousAiDir
& (Join-Path $PSScriptRoot 'check-fullscreen.ps1')
