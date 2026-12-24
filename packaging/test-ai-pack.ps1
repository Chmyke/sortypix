# Installs the AI pack into a test folder, runs the release Sortypix on its models, uninstalls it,
# and proves the installed Sortypix (if any) was not touched: same files, registry entries and
# settings.json.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$version = [regex]::Match([IO.File]::ReadAllText((Join-Path $PSScriptRoot 'sortypix-ai-pack.iss')), 'PackVersion "([^"]+)"').Groups[1].Value
$setup = Join-Path $PSScriptRoot "out/Sortypix-AI-Pack-$version.exe"
$appId = '{A6C7B8C5-53FC-4328-9F7A-47FD7275B225}_is1'
$uninstallRoot = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall'
if ((Test-Path (Join-Path $env:LOCALAPPDATA 'Programs/Sortypix AI')) -or (Test-Path (Join-Path $uninstallRoot $appId))) {
    Write-Output 'AI pack install test: SKIPPED (the pack or the former Sortypix AI is installed here)'
    return
}

# Everything of Sortypix this installer must leave alone.
function Get-SortypixState {
    $state = New-Object Collections.Generic.List[string]
    $app = Join-Path $env:LOCALAPPDATA 'Programs/Sortypix'
    if (Test-Path $app) {
        Get-ChildItem -LiteralPath $app -Recurse -File | Sort-Object FullName | ForEach-Object {
            $state.Add("file $($_.FullName) $((Get-FileHash -LiteralPath $_.FullName).Hash)")
        }
    }
    $keys = 'HKCU:\Software\Classes\Directory\shell\Sortypix', 'HKCU:\Software\Classes\Directory\shell\Sortypix\command',
        'HKCU:\Software\Classes\Directory\Background\shell\Sortypix', 'HKCU:\Software\Classes\Directory\Background\shell\Sortypix\command',
        "$uninstallRoot\{738617A0-A20C-4305-8CF2-7DB1491952AB}_is1"
    foreach ($k in $keys) {
        if (-not (Test-Path $k)) { $state.Add("key $k absent"); continue }
        $item = Get-Item $k
        foreach ($name in ($item.GetValueNames() | Sort-Object)) { $state.Add("key $k [$name] $($item.GetValue($name))") }
    }
    $settings = Join-Path $env:LOCALAPPDATA 'Sortypix/settings.json'
    if (Test-Path $settings) { $state.Add("settings $((Get-FileHash -LiteralPath $settings).Hash)") }
    foreach ($link in (Join-Path ([Environment]::GetFolderPath('Programs')) 'Sortypix.lnk'), (Join-Path ([Environment]::GetFolderPath('Desktop')) 'Sortypix.lnk')) {
        if (Test-Path $link) { $state.Add("link $link $((Get-FileHash -LiteralPath $link).Hash)") }
    }
    $identity = Get-AppxPackage -Name 'MickaelMancini.Sortypix.Explorer'
    if ($identity) { $state.Add("identity $($identity.Version) $($identity.Status)") }
    return $state
}
$before = Get-SortypixState

$testDir = Join-Path $root ('target/installer-test/Sortypix AI espace ' + [char]0xE9)
$p = Start-Process -FilePath $setup -ArgumentList @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/LANG=english', ('/DIR="' + $testDir + '"')) -WindowStyle Hidden -PassThru -Wait
if ($p.ExitCode -ne 0) { throw "Install failed: $($p.ExitCode)" }
$exe = Join-Path $root 'target/release/sortypix.exe'
$models = Join-Path $testDir 'models'
$bundled = @('aesthetic-l14.bin', 'onnxruntime.dll', 'textual-int8.onnx', 'tokenizer.json', 'visual-int8.onnx')
$found = @(Get-ChildItem -LiteralPath $models -File | Sort-Object Name | Select-Object -ExpandProperty Name)
if (Compare-Object $bundled $found) { throw "Unexpected model files: $($found -join ', ')" }
foreach ($name in 'LICENSE', 'THIRD-PARTY-NOTICES.txt') {
    if (-not (Test-Path (Join-Path $testDir $name))) { throw "Missing $name" }
}
$notices = [IO.File]::ReadAllText((Join-Path $testDir 'THIRD-PARTY-NOTICES.txt'))
foreach ($expected in 'OpenAI CLIP', 'improved aesthetic predictor', 'ONNX Runtime 1.31.0: ThirdPartyNotices.txt') {
    if (-not $notices.Contains($expected)) { throw "Notices lack: $expected" }
}

# SORTYPIX_AI_DIR names the folder that holds models/: here the installed pack, nothing else.
$previousAiDir = $env:SORTYPIX_AI_DIR
$env:SORTYPIX_AI_DIR = $testDir
try {
    # The benchmark waits for the analysis, so it proves the bundled models load and run.
    $large = Join-Path $root 'target/ai-benchmark-photos'
    & (Join-Path $root 'target/release/examples/fixtures.exe') $large '--large'
    if ($LASTEXITCODE -ne 0) { throw 'Large fixture generation failed' }
    $bench = Join-Path $root ('target/installer-test/ai-' + [Guid]::NewGuid().ToString('N'))
    $p = Start-Process -FilePath $exe -ArgumentList @('--benchmark', ('"' + $large + '"'), ('"' + $bench + '"')) -WindowStyle Hidden -PassThru
    if (-not $p.WaitForExit(60000)) { Stop-Process -Id $p.Id; throw 'Installed AI benchmark timeout' }
    $result = @('PASS.txt', 'FAIL.txt') | ForEach-Object { Join-Path $bench $_ } | Where-Object { Test-Path $_ } | Select-Object -First 1
    if (-not $result) { throw 'Installed AI benchmark wrote no report' }
    $text = [IO.File]::ReadAllText($result)
    Write-Output "Installed AI benchmark ($(Split-Path -Leaf $result)):"
    Write-Output $text
    $used = [regex]::Match($text, '(?m)^AI models: (.+?)\r?$').Groups[1].Value
    if (-not $used -or [IO.Path]::GetFullPath($used) -ne [IO.Path]::GetFullPath($models)) {
        throw "Sortypix did not use the models of the pack: '$used'"
    }
    if ($text -notmatch 'AI analysis at start: ready') { throw 'The bundled models did not analyse any photo' }
} finally { $env:SORTYPIX_AI_DIR = $previousAiDir }

$p = Start-Process -FilePath (Join-Path $testDir 'unins000.exe') -ArgumentList '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -WindowStyle Hidden -PassThru -Wait
if ($p.ExitCode -ne 0) { throw "Uninstall failed: $($p.ExitCode)" }
# The uninstaller removes its own files from a copy that exits after it: wait for it briefly.
$deadline = (Get-Date).AddSeconds(20)
while ((Test-Path $models) -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 200 }
if (Test-Path $models) { throw 'Models remain after uninstall' }
if (Test-Path (Join-Path $uninstallRoot $appId)) { throw 'Uninstall entry remains after uninstall' }

$after = Get-SortypixState
if (Compare-Object @($before) @($after)) { throw "Sortypix was changed:`n$((Compare-Object @($before) @($after) | Out-String))" }
Write-Output "Sortypix untouched: $($before.Count) files, keys and settings compared"
Write-Output 'AI pack: models used by Sortypix, notices, Unicode/spaced path, uninstall and Sortypix intact: PASS'
