#Requires -Version 7.4
# Windows delegates to an isolated cross compiler. On a Mac, build for rustc's host.
[CmdletBinding()]
param(
    [ValidateSet('arm64','x86_64')][string]$Arch,
    [Parameter(DontShow)][switch]$InBatch
)
$ErrorActionPreference = 'Stop'
if ($IsWindows) {
    if (!$Arch) { $Arch = 'arm64' }
    if (!$InBatch) { & "$PSScriptRoot/../lib/reset-package.ps1" }
    $options = @('-Arch', $Arch.ToLowerInvariant())
    & "$PSHOME/pwsh.exe" -NoProfile -File "$PSScriptRoot/../lib/apple-cross.ps1" @options
    if ($LASTEXITCODE) { throw "macOS $Arch cross-build failed" }
    return
}
if (!$IsMacOS) { throw 'Use macOS with Xcode and Rust, or a Windows x64 cross-build host.' }

$root = (Resolve-Path -LiteralPath "$PSScriptRoot/../..").ProviderPath
$prior = @{}
foreach ($key in 'MACOSX_DEPLOYMENT_TARGET','CARGO_TARGET_DIR','CARGO_ENCODED_RUSTFLAGS','WAVELEAF_MAC_ARCH') {
    $prior[$key] = [Environment]::GetEnvironmentVariable($key)
}
Push-Location -LiteralPath $root
try {
    $version = rustc -vV
    if ($LASTEXITCODE) { throw 'Cannot determine the Rust host' }
    $hosts = @($version -match '^host: ')
    if ($hosts.Count -ne 1) { throw 'Expected one Rust host from rustc -vV' }
    $triple = $hosts[0].Substring(6).Trim()
    $nativeArch = switch ($triple) {
        'aarch64-apple-darwin' { 'arm64' }
        'x86_64-apple-darwin' { 'x86_64' }
        default { throw "Unsupported Rust host: $triple" }
    }
    if ($Arch -and $Arch -ne $nativeArch) {
        throw "Native macOS packaging requires a matching Rust toolchain. Rust host: $triple"
    }
    if (!$InBatch) { & "$PSScriptRoot/../lib/reset-package.ps1" }
    $env:WAVELEAF_MAC_ARCH = $nativeArch
    $env:MACOSX_DEPLOYMENT_TARGET = '12.0'
    $env:CARGO_TARGET_DIR = Join-Path $root 'target'
    foreach ($dir in 'target','dist') {
        if ((Test-Path -LiteralPath $dir) -and ((Get-Item -Force -LiteralPath $dir).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw "Redirected build directory: $dir"
        }
    }
    $flags = node "$PSScriptRoot/../lib/release-flags.mjs" macos
    if ($LASTEXITCODE -or !$flags) { throw 'Cannot prepare macOS release flags' }
    $env:CARGO_ENCODED_RUSTFLAGS = $flags
    cargo build --locked --release --features mac-setup --target $triple -j 4
    if ($LASTEXITCODE) { throw "macOS $nativeArch release build failed" }

    $release = Join-Path $env:CARGO_TARGET_DIR "$triple/release"
    $icons = Get-ChildItem -LiteralPath "$release/build" -Directory -Filter 'waveleaf-desktop*' |
        Get-ChildItem -Directory -Recurse -Filter 'Waveleaf.iconset' |
        Sort-Object LastWriteTimeUtc -Descending | Select-Object -First 1 -ExpandProperty FullName
    if (!$icons) { throw 'Missing Waveleaf.iconset from build.rs' }
    node "$PSScriptRoot/../lib/mac-bundle.mjs" "$release/waveleaf" "$release/waveleaf-mac-setup" $icons
    if ($LASTEXITCODE) { throw 'macOS bundle checks failed' }
} finally {
    foreach ($key in $prior.Keys) {
        # Preserve the distinction between an absent variable and an empty one.
        [Environment]::SetEnvironmentVariable($key, ($prior[$key] ?? [NullString]::Value), 'Process')
    }
    Pop-Location
}
