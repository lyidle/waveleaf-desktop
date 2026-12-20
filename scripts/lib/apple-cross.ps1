# Run in a dedicated PowerShell process to keep SDK, Zig and Cargo overrides
# local to this invocation. All generated inputs are kept in target/.
param([ValidateSet('arm64', 'x86_64')][string]$Arch = 'arm64', [switch]$Lint, [switch]$LauncherOnly)
$ErrorActionPreference = 'Stop'
# Cargo emits UTF-8 JSON, including when the script runs in a hidden console.
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$cpu = if ($Arch -eq 'arm64') { 'aarch64' } else { 'x86_64' }
$triple = "$cpu-apple-darwin"
$env:WAVELEAF_MAC_ARCH = $Arch
$root = (Resolve-Path -LiteralPath "$PSScriptRoot/../..").ProviderPath
Set-Location -LiteralPath $root
if (!$IsWindows -or (rustc -vV) -notcontains 'host: x86_64-pc-windows-msvc') { throw 'Windows x64 with Rust MSVC required' }
$dir = Join-Path $root 'target/apple-cross'
[void][IO.Directory]::CreateDirectory($dir)
foreach ($p in "$root/target", $dir) {
    if ((Get-Item -LiteralPath $p -Force).LinkType) { throw "Refusing redirected build directory: $p" }
}
Import-Module "$PSScriptRoot/mac-tools.psm1"

function New-GpuiMetalSource {
    # GPUI 0.3 gates its Metal generator on the build host. Compile that same
    # generator in isolation, using the locked sources, without editing Cargo's registry.
    $metadata = cargo metadata --locked --format-version 1 --filter-platform $triple
    if ($LASTEXITCODE) { throw 'Cargo metadata failed' }
    $packages = ($metadata | ConvertFrom-Json -AsHashtable -Depth 90).packages
    $apple = Split-Path -LiteralPath ($packages | Where-Object name -eq 'gpui_platform_apple').manifest_path
    $gpui = Split-Path -LiteralPath ($packages | Where-Object name -eq 'gpui').manifest_path
    $build = "$dir/shaders"
    [void][IO.Directory]::CreateDirectory("$build/src")
    @'
[package]
name = "waveleaf-metal"
version = "0.1.0"
edition = "2024"
[features]
default = ["runtime_shaders"]
runtime_shaders = []
[dependencies]
cbindgen = { version = "=0.28.0", default-features = false }
[profile.dev]
debug = 0
'@ | Set-Content -LiteralPath "$build/Cargo.toml" -Encoding utf8NoBOM
    $script = (Get-Content -LiteralPath "$apple/build.rs" -Raw).Replace('#[cfg(any(target_os = "macos", target_os = "ios"))]', '')
    $from = $script.IndexOf('    fn find_gpui_crate_dir()')
    $to = $script.IndexOf('    /// To enable runtime compilation')
    if ($to -le $from -or $from -lt 0) { throw 'Review GPUI Metal generator after dependency update' }
    $body = '    fn find_gpui_crate_dir() -> PathBuf { PathBuf::from(std::env::var_os("GPUI_SOURCE").unwrap()) }'
    $script.Substring(0,$from) + $body + [Environment]::NewLine + $script.Substring($to) |
        Set-Content -LiteralPath "$build/src/main.rs" -Encoding utf8NoBOM
    cargo build --manifest-path "$build/Cargo.toml" --target-dir "$build/target" -j 3 --quiet
    if ($LASTEXITCODE) { throw 'Cannot build GPUI Metal generator' }
    $env:GPUI_SOURCE = $gpui
    $env:CARGO_MANIFEST_DIR = $apple
    $env:OUT_DIR = $build
    Push-Location -LiteralPath $apple
    try {
        & "$build/target/debug/waveleaf-metal.exe" | Out-Null
        if ($LASTEXITCODE) { throw 'Metal generator failed' }
    } finally {
        Pop-Location
        $env:CARGO_MANIFEST_DIR = $null
        $env:OUT_DIR = $null
    }
    $env:WAVELEAF_METAL = (Resolve-Path -LiteralPath "$build/stitched_shaders.metal").ProviderPath
}

function Initialize-AppleCompiler {
    # cc-rs appends clang target flags. Zig takes one combined CPU/OS/version.
    @'
const args = process.argv.slice(3).filter(a => !a.startsWith('--target=') && !a.startsWith('-mmacosx-version-min='));
const zig = require('node:path').join(__dirname, 'ziglang', 'zig.exe');
const target = process.env.WAVELEAF_MAC_ARCH === 'arm64' ? 'aarch64-macos.12.0' : 'x86_64-macos.12.0';
const result = require('node:child_process').spawnSync(zig, [process.argv[2], '-target', target, ...args], {stdio:'inherit', windowsHide:true});
if (result.error) throw result.error;
process.exitCode = result.status ?? 1;
'@ | Set-Content -LiteralPath "$dir/zigwrap.cjs" -Encoding ascii
    '@echo off', 'node "%~dp0zigwrap.cjs" cc %*' | Set-Content -LiteralPath "$dir/cc.cmd" -Encoding ascii
    '@echo off', 'node "%~dp0zigwrap.cjs" c++ %*' | Set-Content -LiteralPath "$dir/cpp.cmd" -Encoding ascii
    '@echo off', '"%~dp0ziglang\zig.exe" ar %*' | Set-Content -LiteralPath "$dir/ar.cmd" -Encoding ascii
    rustc --edition=2024 "$PSScriptRoot/mac-link.rs" -o "$dir/mac-link.exe"
    if ($LASTEXITCODE) { throw 'Cannot compile the cross linker driver' }
    $name = $triple.Replace('-', '_')
    [Environment]::SetEnvironmentVariable("CC_$name", "$dir\cc.cmd")
    [Environment]::SetEnvironmentVariable("CXX_$name", "$dir\cpp.cmd")
    [Environment]::SetEnvironmentVariable("AR_$name", "$dir\ar.cmd")
    $env:ZIG_GLOBAL_CACHE_DIR = "$dir\zig-cache"
    $env:ZIG_LOCAL_CACHE_DIR = "$dir\zig-local"
    $env:MACOSX_DEPLOYMENT_TARGET = '12.0'
    $env:SDKROOT = "$dir\MacOSX.sdk"
    $env:WAVELEAF_LLD = "$sysroot\lib\rustlib\x86_64-pc-windows-msvc\bin\rust-lld.exe"
    $env:RUSTC_WRAPPER = "$dir\mac-link.exe"
    [Environment]::SetEnvironmentVariable("CARGO_TARGET_$($name.ToUpperInvariant())_LINKER", "$dir\mac-link.exe")
    $flags = node "$PSScriptRoot/release-flags.mjs" macos
    if ($LASTEXITCODE -or !$flags) { throw 'Cannot prepare macOS release flags' }
    $env:CARGO_ENCODED_RUSTFLAGS = @($flags,"--sysroot=$std",'-C','linker-flavor=ld64.lld','-C','link-arg=-syslibroot','-C',"link-arg=$env:SDKROOT",'-C','link-arg=-adhoc_codesign') -join [char]31
}

Write-Host "Preparing the macOS $Arch toolchain and dependency checksums..."
$sysroot = rustc --print sysroot
$std = Install-AppleTools $dir $sysroot $triple
Initialize-AppleImports $dir
New-GpuiMetalSource
Initialize-AppleCompiler
$target = "$dir\cargo"
if ($LauncherOnly) {
    cargo build --locked --release --features mac-setup --bin waveleaf-mac-setup --target $triple --target-dir $target -j 4
    if ($LASTEXITCODE) { throw "macOS $Arch launcher build failed" }
    return
}
if ($Lint) {
    cargo clippy --locked --release --features mac-setup --target $triple --target-dir $target -j 3 --message-format short -- -D warnings
    if ($LASTEXITCODE) { throw "macOS $Arch lint failed" }
    return
}
cargo build --locked --release --features mac-setup --target $triple --target-dir $target -j 4
if ($LASTEXITCODE) { throw 'macOS release build failed' }
$release = "$target\$triple\release"
$sign = (Get-ChildItem "$dir/codesign" -File -Filter rcodesign.exe -Recurse | Select-Object -First 1).FullName
$icons = (Get-ChildItem -Path "$release/build/waveleaf-desktop*" -Filter Waveleaf.iconset -Recurse -Directory |
    Sort-Object LastWriteTime -Descending | Select-Object -First 1).FullName
node "$PSScriptRoot/mac-bundle.mjs" "$release/waveleaf" "$release/waveleaf-mac-setup" $icons $sign
if ($LASTEXITCODE) { throw 'macOS bundle checks failed' }
