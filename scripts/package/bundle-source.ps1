#Requires -Version 7.4
# -SourceOnly is a standalone source check under target/source, independent of dist.
[CmdletBinding()]
param([switch]$SourceOnly)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/../lib/release.ps1"
$root = (Resolve-Path -LiteralPath "$PSScriptRoot/../..").ProviderPath
$out = Get-ReleaseDirectory $root -SourceOnly:$SourceOnly -Create:$SourceOnly
$target = Join-Path $root 'target'
[void][IO.Directory]::CreateDirectory($target)
Assert-ReleaseItem $target $true
$archive = 'Waveleaf-Source.zip'
$destination = Join-Path $out $archive
if (Test-Path -LiteralPath $destination) { Assert-ReleaseItem $destination }
$files = @(Get-WaveleafSourceFiles $root)
$stage = Join-Path $target ('source-' + [guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($stage)
$path = Join-Path $stage $archive
try {
    $zip = [IO.Compression.ZipFile]::Open($path, [IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach ($name in $files) {
            $level = if ($name -match '\.(?:br|png)$') { [IO.Compression.CompressionLevel]::NoCompression }
                     else { [IO.Compression.CompressionLevel]::SmallestSize }
            $entry = $zip.CreateEntry("waveleaf-desktop/$name", $level)
            # Include only the public checker. Enabling it remains local to each clone.
            if ($name -cin '.githooks/pre-commit','.githooks/commit-msg','harmony/build.sh') { $entry.ExternalAttributes = 0x81ed0000 }
            $entry.LastWriteTime = [DateTimeOffset]::new(2000,1,1,0,0,0,[TimeSpan]::Zero)
            $inputFile = [IO.File]::OpenRead((Join-Path $root $name))
            try {
                $output = $entry.Open()
                try { $inputFile.CopyTo($output) } finally { $output.Dispose() }
            } finally { $inputFile.Dispose() }
        }
    } finally { $zip.Dispose() }
    Test-WaveleafSourceArchive $root $path
    Test-WaveleafReleaseHashes $out -SourceOnly:$SourceOnly -Stage $stage -WriteHashes
    [IO.File]::Move($path, $destination, $true)
    [IO.File]::Move((Join-Path $stage 'SHA256SUMS.txt'), (Join-Path $out 'SHA256SUMS.txt'), $true)
    Write-Host "Created $destination"
} finally {
    Assert-ReleaseItem $stage $true
    if ([IO.Path]::GetDirectoryName($stage) -ceq $target -and [IO.Path]::GetFileName($stage) -cmatch '^source-[0-9a-f]{32}$') {
        foreach ($name in $archive,'SHA256SUMS.txt') {
            $temp = Join-Path $stage $name
            if (Test-Path -LiteralPath $temp) { Assert-ReleaseItem $temp; [IO.File]::Delete($temp) }
        }
        [IO.Directory]::Delete($stage, $false)
    }
}
