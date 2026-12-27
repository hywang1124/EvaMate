# Dot-source to use the optional repository-local Rust toolchain.
$localRoot = Join-Path $PSScriptRoot '../.local'
if (Test-Path "$localRoot/cargo/bin/cargo.exe") {
    $env:CARGO_HOME = (Resolve-Path "$localRoot/cargo").Path
    $env:RUSTUP_HOME = (Resolve-Path "$localRoot/rustup").Path
    $env:Path = "$env:CARGO_HOME\bin;$env:Path"
}

# Optional NuGet SDK layout for machines with only MSVC binaries installed.
$sdk = Join-Path $localRoot 'microsoft.windows.sdk.cpp/c'
if (Test-Path $sdk) {
    $msvc = Get-ChildItem "${env:ProgramFiles(x86)}\Microsoft Visual Studio\*\*\VC\Tools\MSVC\*" -Directory |
        Sort-Object Name -Descending | Select-Object -First 1 -ExpandProperty FullName
    if (!$msvc) { throw 'Install Visual Studio Build Tools with MSVC x64 first.' }
    $sdk = (Resolve-Path $sdk).Path
    $sdkLib = (Resolve-Path "$localRoot/microsoft.windows.sdk.cpp.x64/c").Path
    $ver = Get-ChildItem "$sdk/Include" -Directory | Select-Object -First 1 -ExpandProperty Name
    $headers = "$sdk\Include\$ver"
    $env:INCLUDE = "$msvc\include;$headers\ucrt;$headers\shared;$headers\um;$headers\winrt"
    $env:LIB = "$msvc\lib\x64;$sdkLib\um\x64;$sdkLib\ucrt\x64"
    $env:Path = "$msvc\bin\Hostx64\x64;$sdk\bin\$ver\x64;$env:Path"
    $env:RC = "$sdk\bin\$ver\x64\rc.exe"
}
