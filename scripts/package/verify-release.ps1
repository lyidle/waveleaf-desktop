#Requires -Version 7.4
# Inspect the output of the Windows dual-platform build. No untrusted ZIP paths
# are used when extracting files. Neither installer nor app is launched.
[CmdletBinding()]
param(
    [ValidateSet('Windows','arm64','x86_64')][string[]]$Platforms = @('Windows','arm64','x86_64'),
    [ValidateSet('x64','arm64','x86')][string[]]$WindowsArch = @('x64','arm64','x86'),
    [switch]$WriteHashes,
    [switch]$SourceOnly
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/../lib/release.ps1"
$root = (Resolve-Path -LiteralPath "$PSScriptRoot/../..").ProviderPath
$out = Get-ReleaseDirectory $root -SourceOnly:$SourceOnly
if ($SourceOnly -and ($PSBoundParameters.ContainsKey('Platforms') -or $PSBoundParameters.ContainsKey('WindowsArch'))) {
    throw 'Source-only verification does not take platform arguments'
}
$Platforms = @($Platforms.ToLowerInvariant() | Select-Object -Unique)
$WindowsArch = @($WindowsArch.ToLowerInvariant() | Select-Object -Unique)
$complete = ($Platforms -contains 'Windows' -and $Platforms -contains 'arm64' -and $Platforms -contains 'x86_64' -and $WindowsArch.Count -eq 3)
if ($WriteHashes -and !$complete) { throw 'Cannot write a partial release manifest' }
if ($SourceOnly -or $complete) { Test-WaveleafSourceArchive $root (Join-Path $out 'Waveleaf-Source.zip') }
if ($SourceOnly) {
    Test-WaveleafReleaseHashes $out -SourceOnly -WriteHashes:$WriteHashes
    return
}
. "$PSScriptRoot/../lib/windows-tools.ps1"
$target = Join-Path $root 'target'
Assert-ReleaseItem $target $true
if ($Platforms -contains 'arm64' -or $Platforms -contains 'x86_64') {
    $manifest = node "$PSScriptRoot/../lib/mac-resources.mjs" --files
    if ($LASTEXITCODE -or !$manifest) { throw 'Cannot read macOS bundle file list' }
    $macFiles = $manifest | ConvertFrom-Json
}
$stage = Join-Path $target ('verify-' + [guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($stage)
$sizes = @()

function Get-WaveleafPackageSize([string]$Prefix, [string]$Suffix, [long]$ProgramBytes) {
    # Count distributable bytes independently of the build tree or user data.
    [pscustomobject]@{
        Platform = [IO.Path]::GetFileName($Prefix).Substring('Waveleaf-'.Length)
        SetupBytes = (Get-Item -LiteralPath "$Prefix-Setup.$Suffix").Length
        PortableBytes = (Get-Item -LiteralPath "$Prefix-Portable.zip").Length
        ProgramBytes = $ProgramBytes
    }
}

function Test-WaveleafArchive([string]$Archive, [string]$Prefix, [string[]]$Names, [bool]$Portable, [string]$Output) {
    Assert-ReleaseItem $Archive
    $zip = [IO.Compression.ZipFile]::OpenRead($Archive)
    try {
        $sums = [ordered]@{}
        $entries = @($zip.Entries | Where-Object { !$_.FullName.EndsWith('/') })
        if ($entries.Count -ne $Names.Count + [int]$Portable) { throw "Unexpected ZIP entries in $Archive" }
        $macExecutable = @($Names | Where-Object { $_ -cin 'MacOS/Waveleaf','MacOS/Uninstall' })
        if ($macExecutable.Count -eq 1) {
            # Allow only parent directories of named files. Reject symlinks and
            # non-regular entries even if their paths match the manifest.
            $dirs = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
            $paths = @($Names | ForEach-Object { $Prefix + $_ })
            if ($Portable) { $paths += 'Waveleaf/data/portable.flag' }
            foreach ($path in $paths) {
                for ($i = $path.IndexOf('/'); $i -ge 0; $i = $path.IndexOf('/', $i + 1)) {
                    [void]$dirs.Add($path.Substring(0, $i + 1))
                }
            }
            foreach ($item in $zip.Entries) {
                $mode = ($item.ExternalAttributes -shr 16) -band 0xffff
                if ($item.FullName.EndsWith('/')) {
                    if ($mode -ne 0x41ed -or !$dirs.Remove($item.FullName)) { throw "Invalid ZIP directory $item" }
                } elseif ($item.FullName -ceq ($Prefix + $macExecutable[0])) {
                    if ($mode -ne 0x81ed) { throw 'macOS executable permissions missing' }
                } elseif ($mode -ne 0x81a4) { throw "Invalid macOS file mode for $item" }
            }
        } else {
            foreach ($item in $zip.Entries) {
                if ($item.FullName.EndsWith('/') -or (($item.ExternalAttributes -shr 16) -band 0xf000) -notin 0,0x8000 -or
                    ($item.ExternalAttributes -band 0x410)) { throw "Invalid Windows ZIP entry $item" }
            }
        }
        foreach ($name in $Names) {
            $entry = $zip.GetEntry($Prefix + $name)
            if (!$entry -or $entry.Length -lt 1 -or $entry.Length -gt 128MB) { throw "Invalid entry $name" }
            $file = Join-Path $Output $name
            [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($file))
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry,$file,$false)
            $sums[$name] = (Get-FileHash -LiteralPath $file).Hash
        }
        if ($Portable) {
            $flag = $zip.GetEntry('Waveleaf/data/portable.flag')
            if (!$flag -or $flag.Length -ne 1) { throw 'Missing portable flag' }
            $item = $flag.Open()
            try { if ($item.ReadByte() -ne 49) { throw 'Invalid portable marker' } }
            finally { $item.Dispose() }
        }
        return $sums
    } finally { $zip.Dispose() }
}

try {
    node "$PSScriptRoot/verify-native.mjs"
    if ($LASTEXITCODE) { throw 'Target dependency check failed' }
    foreach ($platform in $Platforms) {
        if ($platform -eq 'Windows') {
            foreach ($arch in $WindowsArch) {
                $prefix = Join-Path $out "Waveleaf-Windows-$arch"
                $build = "$target/$(Get-WaveleafWindowsTarget $arch)/package"
                Assert-ReleaseItem "$prefix-Setup.exe"
                $portable = Test-WaveleafArchive "$prefix-Portable.zip" 'Waveleaf/' @('Waveleaf.exe') $true "$stage/win-$arch"
                if ($portable['Waveleaf.exe'] -ne (Get-FileHash -LiteralPath "$build/waveleaf.exe").Hash) {
                    throw 'Inconsistent Windows release binary'
                }
                if ((Get-FileHash -LiteralPath "$prefix-Setup.exe").Hash -ne
                    (Get-FileHash -LiteralPath "$build/waveleaf-setup.exe").Hash) {
                    throw 'Windows installer does not match the build output'
                }
                node "$PSScriptRoot/verify-native.mjs" --windows $arch "$stage/win-$arch/Waveleaf.exe" "$prefix-Setup.exe"
                if ($LASTEXITCODE) { throw 'Windows executable verification failed' }
                $sizes += Get-WaveleafPackageSize $prefix 'exe' (Get-Item -LiteralPath "$stage/win-$arch/Waveleaf.exe").Length
            }
            continue
        }
        $prefix = Join-Path $out "Waveleaf-macOS-$platform"
        $app = Test-WaveleafArchive "$prefix-Portable.zip" 'Waveleaf/Waveleaf.app/Contents/' $macFiles.app $true "$stage/$platform/portable/Contents"
        $setup = "$stage/$platform/setup/Contents"
        $null = Test-WaveleafArchive "$prefix-Setup.zip" 'Waveleaf Setup.app/Contents/' $macFiles.setup $false $setup
        $wizard = Test-WaveleafArchive "$setup/Resources/Waveleaf.zip" 'Waveleaf.app/Contents/' $macFiles.app $false "$stage/$platform/payload/Contents"
        $uninstall = "$stage/$platform/uninstall/Contents"
        $helper = Test-WaveleafArchive "$setup/Resources/Uninstall.zip" 'Uninstall.app/Contents/' $macFiles.uninstall $false $uninstall
        if ((Get-Item -LiteralPath "$uninstall/MacOS/Uninstall").Length -ge (Get-Item -LiteralPath "$stage/$platform/portable/Contents/MacOS/Waveleaf").Length -or
            $helper['Resources/Waveleaf.icns'] -ne $app['Resources/Waveleaf.icns']) {
            throw 'Unexpected macOS uninstall application'
        }
        foreach ($name in $macFiles.app) {
            if ($wizard[$name] -ne $app[$name]) { throw "Unequal macOS package files $name" }
        }
        $total = (Get-ChildItem -LiteralPath "$stage/$platform/portable" -File -Recurse | Measure-Object -Property Length -Sum).Sum
        node "$PSScriptRoot/verify-native.mjs" --macos $platform "$stage/$platform/portable/Contents/MacOS/Waveleaf" "$setup/MacOS/Waveleaf" "$uninstall/MacOS/Uninstall"
        if ($LASTEXITCODE) { throw "macOS $platform verification failed" }
        $sizes += Get-WaveleafPackageSize $prefix 'zip' $total
    }
    if ($complete) { Test-WaveleafReleaseHashes $out -WriteHashes:$WriteHashes }
    $sizes | Format-Table -AutoSize
} finally {
    $actual = (Resolve-Path -LiteralPath $stage).ProviderPath
    if ($actual -eq $stage -and [IO.Path]::GetDirectoryName($actual) -eq $target -and
        [IO.Path]::GetFileName($actual) -match '^verify-[a-f0-9]{32}$' -and
        !((Get-Item -LiteralPath $actual -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) -and
        !(Get-ChildItem -LiteralPath $actual -Recurse -Attributes ReparsePoint -Force)) {
        Remove-Item -LiteralPath $actual -Force -Recurse
    }
}
