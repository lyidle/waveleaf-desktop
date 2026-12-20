#Requires -Version 5.1
<#
.SYNOPSIS
直接启动听澜。只有指定 -Build 才会调用 Cargo。
.PARAMETER Build
根据当前源码增量构建开发版并启动。
.PARAMETER Music
附带一个音乐文件夹。仅写入开发配置。
.EXAMPLE
.\scripts\dev.ps1 -Music "D:\Audio"
.EXAMPLE
.\scripts\dev.ps1 -Build
#>
[CmdletBinding(SupportsShouldProcess)]
param([switch]$Build, [string]$Music)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath "$PSScriptRoot/..").ProviderPath
$windows = [Environment]::OSVersion.Platform -eq [PlatformID]::Win32NT
$program = if ($windows) { 'waveleaf.exe' } else { 'waveleaf' }
$binary = Join-Path $root "target/debug/$program"

if ($Build) {
    if (!$PSCmdlet.ShouldProcess($root, 'cargo build --locked --bin waveleaf --target-dir target')) { return }
    Push-Location -LiteralPath $root
    try {
        cargo build --locked --bin waveleaf --target-dir target
        if ($LASTEXITCODE) { throw '开发版编译失败，未启动旧程序。' }
    } finally {
        Pop-Location
    }
} elseif ($windows -and !(Test-Path -LiteralPath $binary -PathType Leaf)) {
    # Only the assembled Windows executable contains all embedded resources.
    . "$PSScriptRoot/lib/windows-tools.ps1"
    $arch = [Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString()
    $target = Get-WaveleafWindowsTarget $arch
    $binary = Join-Path $root "target/$target/package/waveleaf.exe"
    if (!(Test-Path -LiteralPath $binary -PathType Leaf)) {
        $binary = Join-Path $root 'local/preview/Waveleaf.exe'
    }
}

if (!(Test-Path -LiteralPath $binary -PathType Leaf)) {
    throw '未找到已编译的听澜。请在项目根目录运行 .\scripts\dev.ps1 -Build。'
}

# Keep the development profile isolated even when using a packaged build.
$start = [Diagnostics.ProcessStartInfo]::new($binary)
$start.WorkingDirectory = $root
$start.UseShellExecute = $false
$start.CreateNoWindow = $true
if (!$env:WAVELEAF_DATA) {
    $start.EnvironmentVariables['WAVELEAF_DATA'] = Join-Path $root 'local/dev-data'
}
if ($Music) {
    $folder = Get-Item -LiteralPath $Music
    if (!$folder.PSIsContainer -or $folder.PSProvider.Name -ne 'FileSystem') { throw '请选择音乐文件夹。' }
    if ($start.PSObject.Properties['ArgumentList']) { $start.ArgumentList.Add($folder.FullName) }
    else { $start.Arguments = '"' + ($folder.FullName -replace '(\\+)$', '$1$1') + '"' }
}
if ($PSCmdlet.ShouldProcess($binary, "启动听澜 $($start.Arguments)".TrimEnd())) {
    Write-Host "启动听澜  $binary"
    [Diagnostics.Process]::Start($start).Dispose()
}
