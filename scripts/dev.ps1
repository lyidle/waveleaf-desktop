#Requires -Version 5.1
<#
.SYNOPSIS
默认增量编译当前源码并启动听澜。
.PARAMETER Build
默认开启。-Build:$false 只启动已有开发版。
.PARAMETER Music
附带一个音乐文件夹。仅写入开发配置。
.EXAMPLE
.\scripts\dev.ps1 -Music "D:\Audio"
.EXAMPLE
.\scripts\dev.ps1
#>
[CmdletBinding(SupportsShouldProcess)]
param([switch]$Build = $true, [string]$Music)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath "$PSScriptRoot/..").ProviderPath
$windows = [Environment]::OSVersion.Platform -eq [PlatformID]::Win32NT
$program = if ($windows) { 'waveleaf.exe' } else { 'waveleaf' }
$binary = Join-Path $root "target/debug/$program"

$data = if ($env:WAVELEAF_DATA) { $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($env:WAVELEAF_DATA) }
        else { Join-Path $root 'local/dev-data' }

if ($Build) {
    $buildArgs = @('build','--locked','--bin','waveleaf','--target-dir','target','-j','4')
    if (!$PSCmdlet.ShouldProcess("$binary ($data)", "cargo $($buildArgs -join ' ')")) { return }
    Push-Location -LiteralPath $root
    try {
        cargo @buildArgs
        if ($LASTEXITCODE) { throw '开发版编译失败，未启动旧程序。' }
    } finally {
        Pop-Location
    }
}

if (!(Test-Path -LiteralPath $binary -PathType Leaf)) {
    throw '未找到已编译的听澜。请在项目根目录运行 .\scripts\dev.ps1。'
}

$start = [Diagnostics.ProcessStartInfo]::new($binary)
$start.WorkingDirectory = $root
$start.UseShellExecute = $false
$start.CreateNoWindow = $true
$start.EnvironmentVariables['WAVELEAF_DATA'] = $data
if ($Music) {
    $folder = Get-Item -LiteralPath $Music
    if (!$folder.PSIsContainer -or $folder.PSProvider.Name -ne 'FileSystem') { throw '请选择音乐文件夹。' }
    if ($start.PSObject.Properties['ArgumentList']) { $start.ArgumentList.Add($folder.FullName) }
    else { $start.Arguments = '"' + ($folder.FullName -replace '(\\+)$', '$1$1') + '"' }
}
if ($PSCmdlet.ShouldProcess("$binary ($data)", "启动听澜 $($start.Arguments)".TrimEnd())) {
    Write-Host "启动听澜  $binary  ($data)"
    [Diagnostics.Process]::Start($start).Dispose()
}
