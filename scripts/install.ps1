#Requires -Version 5.1
<# Install rem-graph from a GitHub Release after mandatory SHA-256 verification,
then fetch the potion-code-16M-v2 model for semantic search, pinned by revision
and SHA-256. A failed model fetch only warns: rem-graph runs without it, with
semantic search on BM25 alone.
Environment: REM_GRAPH_VERSION, REM_GRAPH_INSTALL_DIR, REM_GRAPH_MODEL_PATH (model
directory, default %LOCALAPPDATA%\rem-graph\models\potion-code-16M-v2),
REM_GRAPH_NO_MODEL=1 (skip the model) and REM_GRAPH_BLINK=1 (also fetch the
optional Blink add-on model, used instead of potion until its directory is
deleted). #>
$ErrorActionPreference = 'Stop'

$Repo = 'HungNguyenThac/rem-graph'
$Bin = 'rem-graph'
$sums = 'SHA256SUMS'
$ext = 'zip'

try {
    [Net.ServicePointManager]::SecurityProtocol = `
        [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
} catch {}

$archRaw = $env:PROCESSOR_ARCHITEW6432
if (-not $archRaw) { $archRaw = $env:PROCESSOR_ARCHITECTURE }
if (-not $archRaw) {
    try { $archRaw = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString() }
    catch { $archRaw = '' }
}
switch -Regex ($archRaw) {
    '^(AMD64|x64|x86_64)$' { $archPart = 'x86_64' }
    '^(ARM64|aarch64)$'    { $archPart = 'aarch64' }
    default { throw "Unsupported architecture: '$archRaw'" }
}
$target = "$archPart-pc-windows-msvc"

if ($env:REM_GRAPH_VERSION) {
    $version = $env:REM_GRAPH_VERSION -replace '^v', ''
} else {
    $release = Invoke-RestMethod `
        -Uri "https://api.github.com/repos/$Repo/releases/latest" `
        -Headers @{ 'User-Agent' = 'rem-graph-installer' }
    $version = $release.tag_name -replace '^v', ''
    if (-not $version) { throw 'Could not resolve the latest release' }
}

$asset = "$Bin-$version-$target.$ext"
$baseUrl = "https://github.com/$Repo/releases/download/v$version"
$installDir = if ($env:REM_GRAPH_INSTALL_DIR) {
    $env:REM_GRAPH_INSTALL_DIR
} else {
    Join-Path $env:LOCALAPPDATA 'Programs\rem-graph'
}
if (-not (Get-Command Get-FileHash -ErrorAction SilentlyContinue)) {
    throw 'Get-FileHash is required; refusing an unverified install'
}

$tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("rem-graph-" + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tmp -Force | Out-Null
try {
    $archive = Join-Path $tmp $asset
    $sumsPath = Join-Path $tmp $sums
    $headers = @{ 'User-Agent' = 'rem-graph-installer' }
    Invoke-WebRequest -Uri "$baseUrl/$asset" -OutFile $archive -Headers $headers
    try {
        Invoke-WebRequest -Uri "$baseUrl/$sums" -OutFile $sumsPath -Headers $headers
    } catch {
        throw "Could not download $sums; refusing an unverified install"
    }

    $expected = $null
    foreach ($line in (Get-Content -LiteralPath $sumsPath)) {
        $parts = $line.Trim() -split '\s+', 2
        if ($parts.Count -eq 2 -and $parts[1].TrimStart('*') -eq $asset) {
            $expected = $parts[0]
            break
        }
    }
    if (-not $expected) { throw "$sums has no entry for $asset; refusing an unverified install" }
    $actual = (Get-FileHash -Algorithm SHA256 -LiteralPath $archive).Hash
    if ($actual -ine $expected) {
        throw "Checksum mismatch for $asset; refusing a corrupted or tampered archive"
    }
    Write-Host "sha256: OK ($actual)"

    Expand-Archive -Path $archive -DestinationPath $tmp -Force
    $source = Join-Path $tmp "$Bin.exe"
    if (-not (Test-Path -LiteralPath $source)) { throw "Archive did not contain $Bin.exe" }
    New-Item -ItemType Directory -Path $installDir -Force | Out-Null
    Copy-Item -LiteralPath $source -Destination (Join-Path $installDir "$Bin.exe") -Force
} finally {
    Remove-Item -Path $tmp -Recurse -Force -ErrorAction SilentlyContinue
}

$exe = Join-Path $installDir "$Bin.exe"
Write-Host "Installed: $exe"
& $exe --version

$modelRepo = 'minishlab/potion-code-16M-v2'
$modelRev = 'e9d2a44ca6a05ac6685f3b23709ea57eb7352d5b'
$modelFiles = [ordered]@{
    'config.json'       = '148e5691a6fcc553437156859701fba017a1ba5d340b170f17e0f3668fb861a7'
    'tokenizer.json'    = '107bbdcbad4bff1d299b7a4c3a2fb17c52890688b7dd0e4c9deab79d3c4f3d45'
    'model.safetensors' = '75cf7a6c2171b230ad19b1e7d8e0b1aee86da5a02af8e7cacedd9921d227623c'
}

# Every pinned file is present in $Dir with its pinned SHA-256.
function Test-RemGraphModel([string]$Dir) {
    foreach ($f in $modelFiles.Keys) {
        $p = Join-Path $Dir $f
        if (-not (Test-Path -LiteralPath $p -PathType Leaf)) { return $false }
        if ((Get-FileHash -Algorithm SHA256 -LiteralPath $p).Hash -ine $modelFiles[$f]) { return $false }
    }
    return $true
}

# Download and verify every file before placing any, so a failed or tampered
# download never reaches the directory rem-graph loads from. Sets $modelOk.
function Install-RemGraphModel([string]$modelDir, [string]$hfSnapshot, [int]$modelMb) {
    $script:modelOk = $true
    if (Test-RemGraphModel $modelDir) {
        Write-Host "Model: already installed in $modelDir"
    } elseif ($hfSnapshot -and (Test-RemGraphModel $hfSnapshot)) {
        Write-Host "Model: using the Hugging Face cache copy in $hfSnapshot"
    } else {
        # Download and verify every file before placing any, so a failed or
        # tampered download never reaches the directory rem-graph loads from.
        $modelTmp = Join-Path ([System.IO.Path]::GetTempPath()) ("rem-graph-model-" + [Guid]::NewGuid().ToString('N'))
        $savedProgress = $ProgressPreference
        try {
            # Windows PowerShell 5.1's progress bar slows a large download severalfold.
            $ProgressPreference = 'SilentlyContinue'
            New-Item -ItemType Directory -Path $modelTmp -Force | Out-Null
            Write-Host "Downloading model $modelRepo (~$modelMb MB) to $modelDir"
            foreach ($f in $modelFiles.Keys) {
                $out = Join-Path $modelTmp $f
                try {
                    Invoke-WebRequest -Uri "https://huggingface.co/$modelRepo/resolve/$modelRev/$f" `
                        -OutFile $out -Headers @{ 'User-Agent' = 'rem-graph-installer' }
                } catch {
                    throw "model download failed: $f"
                }
                if ((Get-FileHash -Algorithm SHA256 -LiteralPath $out).Hash -ine $modelFiles[$f]) {
                    throw "checksum mismatch for model file $f"
                }
            }
            New-Item -ItemType Directory -Path $modelDir -Force | Out-Null
            foreach ($f in $modelFiles.Keys) {
                Move-Item -LiteralPath (Join-Path $modelTmp $f) -Destination (Join-Path $modelDir $f) -Force
            }
            Write-Host "Model: sha256 OK, installed in $modelDir"
        } catch {
            Write-Warning "$($_.Exception.Message)"
            $script:modelOk = $false
        } finally {
            $ProgressPreference = $savedProgress
            Remove-Item -Path $modelTmp -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
}

$models = if ($env:LOCALAPPDATA) { Join-Path $env:LOCALAPPDATA 'rem-graph\models' }
if ($env:REM_GRAPH_NO_MODEL -eq '1') {
    Write-Host 'Model: skipped (REM_GRAPH_NO_MODEL=1)'
} else {
    $modelDir = if ($env:REM_GRAPH_MODEL_PATH) {
        $env:REM_GRAPH_MODEL_PATH
    } else {
        Join-Path $models 'potion-code-16M-v2'
    }
    $hfHub = if ($env:HF_HUB_CACHE) {
        $env:HF_HUB_CACHE
    } elseif ($env:HF_HOME) {
        Join-Path $env:HF_HOME 'hub'
    } else {
        Join-Path $env:USERPROFILE '.cache\huggingface\hub'
    }
    Install-RemGraphModel $modelDir (Join-Path $hfHub "models--minishlab--potion-code-16M-v2\snapshots\$modelRev") 32
    if (-not $modelOk) {
        Write-Warning 'rem-graph is installed without its model; semantic search runs on BM25 alone. Re-run the installer to retry.'
    }
    # The optional add-on. rem-graph uses it whenever its directory holds it, so
    # it is only ever fetched on request; REM_GRAPH_MODEL_PATH overrides both.
    if (-not $env:REM_GRAPH_MODEL_PATH) {
        $blinkDir = Join-Path $models 'blink-code-16M'
        if ($env:REM_GRAPH_BLINK -eq '1') {
            $modelRepo = 'minishlab/blink-code-16M'
            $modelRev = '7cdb353564dc53be1fb7e039f4bb9ad793cec015'
            $modelFiles = [ordered]@{
                'config.json'       = '38526cfc629dd36c9eec41977ff6dcbf54f6f6da65bae8921c0acdaa4f7af6de'
                'tokenizer.json'    = 'e045b2a8f3fefb32d2a3e3a0b50ef7c9bfa019387513d80cbb17bc4368d964d1'
                'model.safetensors' = '0ed06d11fb406a1292d0d06841742dc67292879edc25154217e29e546c901248'
            }
            Install-RemGraphModel $blinkDir '' 64
            if ($modelOk) {
                Write-Host "Blink is now the model in use; run 'rem-graph index' in projects already indexed."
            } else {
                Write-Warning 'the Blink add-on is not installed; rem-graph keeps using potion. Re-run the installer to retry.'
            }
        } elseif (-not (Test-Path -LiteralPath (Join-Path $blinkDir 'model.safetensors'))) {
            Write-Host 'Optional add-on: the Blink embedding model (~64 MB). Re-run with REM_GRAPH_BLINK=1 to install it.'
        }
    }
}

# Persist only the User PATH. Never write the process-composed $env:Path back to
# the user environment because it can contain System PATH entries and expanded
# variable references. Update the current process separately for immediate use.
$userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
if (-not $userPath) { $userPath = '' }
$normalizedInstallDir = $installDir.TrimEnd('\')
$onUserPath = $false
foreach ($entry in $userPath.Split(';')) {
    if ($entry.Trim().TrimEnd('\') -ieq $normalizedInstallDir) {
        $onUserPath = $true
        break
    }
}
if (-not $onUserPath) {
    $trimmedUserPath = $userPath.Trim().TrimEnd(';')
    $newUserPath = if ($trimmedUserPath) { "$trimmedUserPath;$installDir" } else { $installDir }
    [Environment]::SetEnvironmentVariable('Path', $newUserPath, 'User')
    Write-Host "Added $installDir to the User PATH."
}

$onProcessPath = $false
foreach ($entry in $env:Path.Split(';')) {
    if ($entry.Trim().TrimEnd('\') -ieq $normalizedInstallDir) {
        $onProcessPath = $true
        break
    }
}
if (-not $onProcessPath) {
    $env:Path = if ($env:Path.TrimEnd(';')) { "$($env:Path.TrimEnd(';'));$installDir" } else { $installDir }
}

Write-Host "Done. Run '$Bin --help' to get started."
