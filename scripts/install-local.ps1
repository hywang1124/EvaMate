# Copy a private single-sprite pack outside all build and distribution paths.
$ErrorActionPreference = 'Stop'
$source = Join-Path $PSScriptRoot '../.local/character'
$config = Get-Content -Raw (Join-Path $PSScriptRoot '../src-tauri/tauri.conf.json') | ConvertFrom-Json
$dest = Join-Path ([Environment]::GetFolderPath('ApplicationData')) "$($config.identifier)/characters/local"
$files = @('idle.png','manifest.json')
foreach ($file in $files) {
    $inputFile = Join-Path $source $file
    $targetFile = Join-Path $dest $file
    if (!(Test-Path -LiteralPath $inputFile -PathType Leaf)) { throw "Missing pack file: $file" }
    if ((Test-Path -LiteralPath $targetFile) -and ((Get-FileHash $inputFile).Hash -ne (Get-FileHash $targetFile).Hash)) {
        throw "Existing pack differs, nothing overwritten: $file"
    }
}
New-Item -ItemType Directory -Force -Path $dest | Out-Null
foreach ($file in $files) {
    $target = Join-Path $dest $file
    if (!(Test-Path -LiteralPath $target)) {
        [IO.File]::Copy((Resolve-Path (Join-Path $source $file)).Path, $target, $false)
    }
    if ((Get-FileHash (Join-Path $source $file)).Hash -ne (Get-FileHash $target).Hash) {
        throw "Verification failed: $file"
    }
}
Write-Output 'Local character installed and verified.'
