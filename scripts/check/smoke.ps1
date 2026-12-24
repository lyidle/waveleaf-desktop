#Requires -Version 7.4
<#
.SYNOPSIS
在隔离数据目录运行播放器和安装向导的原生界面验收。
.DESCRIPTION
前两首歌曲要能正常播放和跳转。程序只读取指定的曲库，应用内输出静音。
加 -FullLibrary 会逐首读取样本并检查 50% 和 95% 位置，需要同时有 FLAC 和 MP3。
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Music,
    [ValidateSet('zh-CN','en','ja')][string[]]$Locale = @('zh-CN','en','ja'),
    [switch]$FullLibrary
)
$ErrorActionPreference = 'Stop'
if (!$env:NATIVE_QA_DESKTOP) {
    . "$PSScriptRoot/../dev/direct.ps1"
    Start-DirectCheck $PSCommandPath $PSBoundParameters
    return
}
& "$PSScriptRoot/../dev/desktop.ps1" -Probe
$folder = Get-Item -LiteralPath $Music
if (!$folder.PSIsContainer -or $folder.PSProvider.Name -ne 'FileSystem') { throw '请选择音乐文件夹。' }
$root = (Resolve-Path -LiteralPath "$PSScriptRoot/../..").ProviderPath
$originalLocale = $env:WAVELEAF_QA_LOCALE
$originalRun = $env:WAVELEAF_QA_RUN
$originalMusic = $env:WAVELEAF_TEST_MUSIC
Push-Location -LiteralPath $root
try {
    $env:WAVELEAF_TEST_MUSIC = $folder.FullName
    $env:WAVELEAF_QA_RUN = 'smoke-' + [guid]::NewGuid().ToString('N')
    $env:WAVELEAF_QA_LOCALE = $null
    node scripts/check/locales.mjs
    if ($LASTEXITCODE) { throw 'Language check failed' }
    cargo test --locked --features qa --target-dir target
    if ($LASTEXITCODE) { throw 'Unit tests failed' }
    if ($FullLibrary) {
        foreach ($case in 'real_library','decode_library','seek_matrix','real_output') {
            cargo test --locked --features qa --target-dir target $case -- --ignored --nocapture
            if ($LASTEXITCODE) { throw "Integration test failed ($case)" }
        }
    }
    cargo build --locked --features qa --bin waveleaf --target-dir target
    if ($LASTEXITCODE) { throw 'QA build failed' }
    $program = if ($IsWindows) { './target/debug/waveleaf.exe' } else { './target/debug/waveleaf' }
    foreach ($language in $Locale) {
        $env:WAVELEAF_QA_LOCALE = $language
        foreach ($mode in '--snap-setup','--snapshots') {
            & $program $mode
            if ($LASTEXITCODE) { throw "Window test failed ($language $mode)" }
        }
        $dir = Join-Path 'target/qa' $env:WAVELEAF_QA_RUN
        if ($language -ne 'zh-CN') { $dir = Join-Path $dir $language }
        foreach ($page in 'setup','setup-languages','setup-selected','options','integration','setup-busy','setup-finished','setup-remove',
                'setup-detected','setup-conflict','setup-upgrade','upgrade-running','remove-running',
                'remove-finished','remove-languages','remove-selected',
                'empty','library','playing','expanded','lyric-panel','desktop-open','desktop-locked','desktop-unlocked',
                'volume-panel','output-flyout','queue-panel','track-menu','track-details','selection','artists','albums',
                'album-sort','statistics','stats-hover','format-chart','quality-chart','chart-mono','chart-light','chart-color','chart-dark','collapse-chart',
                'range-week','range-month','range-year','range-all','equalizer','eq-drag','eq-advanced','eq-headphones','eq-small','compact','general','presets','palette','picker','picker-dark','custom','saved',
                'desk-settings','desk-layout','desk-palettes','keys','plugins','storage','locations','activity','autoplay','about') {
            if ((Get-Item -LiteralPath "$dir/$page.png").Length -lt 1024) { throw "Empty preview ($page)" }
        }
        Write-Output "Verified $language. Screenshots in $dir"
    }
} finally {
    $env:WAVELEAF_QA_LOCALE = $originalLocale
    $env:WAVELEAF_QA_RUN = $originalRun
    $env:WAVELEAF_TEST_MUSIC = $originalMusic
    Pop-Location
}
