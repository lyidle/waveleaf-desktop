# A source release is independent of Git tracking. Only public inputs are selected.
function Assert-ReleaseItem([string]$Path, [bool]$Directory = $false) {
    $item = Get-Item -LiteralPath $Path -Force -ErrorAction Stop
    if ($item.PSIsContainer -ne $Directory -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Invalid or redirected release path: $Path"
    }
}

function Get-ReleaseDirectory([string]$Root, [switch]$SourceOnly, [switch]$Create) {
    Assert-ReleaseItem $Root $true
    $parts = if ($SourceOnly) { 'target','source' } else { 'dist' }
    $path = $Root
    foreach ($part in $parts) {
        $path = Join-Path $path $part
        if ($Create) { [void][IO.Directory]::CreateDirectory($path) }
        Assert-ReleaseItem $path $true
    }
    return $path
}

function Get-WaveleafSourceFiles([string]$Root) {
    $files = @(
        '.gitattributes','.gitignore','.githooks/pre-commit','.githooks/commit-msg','LICENSE','build.rs','Cargo.toml','Cargo.lock','src/main.rs','docs/build.md',
        'scripts/dev.ps1',
        'scripts/dev.mjs','scripts/dev/actions.mjs','scripts/dev/linux.mjs','scripts/dev/menu.mjs','scripts/dev/run.mjs','scripts/dev/silence.mjs','scripts/dev/test.mjs','scripts/dev/windows.mjs',
        'scripts/dev/desktop.ps1','scripts/dev/desktop.cs','scripts/dev/direct.ps1',
        'scripts/dev/captions.cs','scripts/check/captions.ps1','scripts/lib/player-buttons.ps1',
        'scripts/lib/reset-package.ps1','scripts/package/all.ps1','scripts/package/waveleaf.desktop','scripts/package/windows.ps1','scripts/package/macos.ps1',
        'scripts/package/verify-release.ps1','scripts/package/bundle-source.ps1','scripts/lib/release.ps1',
        'scripts/lib/apple-cross.ps1','scripts/lib/build-tools.ps1','scripts/lib/windows-tools.ps1',
        'scripts/lib/build-uninstall.rs','scripts/lib/uninstall.rs',
        'scripts/lib/mac-archive.mjs','scripts/lib/mac-bundle.mjs','scripts/lib/mac-imports.json',
        'scripts/lib/mac-link.rs','scripts/lib/mac-signature.mjs','scripts/lib/mac-tools.psm1',
        'AGENTS.md','README.md','sourcemap/INDEX.md',
        'docs/first-run.png','docs/palette.png','docs/plugins.png','docs/player.png','docs/player-dark.png',
        'docs/queue-drawer.png',
        'assets/dusk.png','assets/LICENSE-LUCIDE','assets/LXGWWenKai-Regular.packed.br','assets/MochiMono-Regular.otf.br','assets/OFL-LXGW.txt','assets/OFL-Mochi.txt',
        'scripts/lib/font-pack.mjs','scripts/package/fonts.mjs',
        'assets/THIRD-PARTY.txt.br',
        'scripts/package/sign-linux.mjs','scripts/signing/linux.asc','scripts/signing/linux.fingerprint',
        'scripts/signing/backup.ps1','scripts/signing/archive.ps1','scripts/signing/vault.ps1',
        'scripts/signing/gpg.mjs','scripts/package/linux.mjs','plugins/catalog.tsv','assets/notices/Apache-2.0.txt','assets/notices/MPL-2.0.txt',
        'assets/notices/harfrust.txt','assets/notices/objc2.txt','assets/notices/rust-alloc.txt','assets/notices/rust-i18n.txt','assets/notices/taffy.txt',
        'src/installer/links.ps1','src/installer/finish.ps1','src/installer/remove_task.ps1','src/platform/login.ps1',
        'scripts/package/verify-native.mjs','scripts/package/notices.mjs',
        'src/ui/font.rs','src/packed.rs',
        'scripts/package/artwork.mjs','scripts/lib/embedded.mjs','scripts/lib/mac-types.mjs','scripts/lib/mac-resources.mjs',
        'scripts/lib/release-flags.mjs','scripts/lib/windows-payload.mjs','scripts/lib/windows-verify.mjs',
        'scripts/check/plugins.mjs','scripts/check/locales.mjs','scripts/check/smoke.ps1','scripts/check/portable.ps1','scripts/lib/catalog.mjs','scripts/lib/fixture.mjs','src/storage/schema.sql',
        'locales/languages.tsv','locales/launcher.tsv','locales/music.tsv','locales/appearance.tsv',
        'src/i18n/build.rs','src/i18n/mod.rs','src/i18n/launcher.rs','src/i18n/message.rs',
        'src/audio/mod.rs','src/audio/length.rs','src/audio/tests.rs','src/storage/library.rs',
        'src/domain/config.rs','src/domain/queue.rs','src/domain/themes.rs','src/ui/qa.rs',
        'src/ui/shell.rs','src/ui/browser.rs','src/ui/library.rs','src/ui/player.rs','src/ui/transport.rs',
        'src/ui/appearance/mod.rs','src/ui/appearance/palette.rs','src/ui/appearance/picker.rs',
        'src/installer/wizard.rs','src/installer/integration.rs','src/installer/bootstrap.rs','src/installer/mac_entry.rs'
    )
    . "$PSScriptRoot/harmony-source.ps1"
    $files += "scripts/lib/harmony-source.ps1"
    $files += @(Get-HarmonySourceFiles)
    # Check the ancestors of every explicit input before opening any files.
    $dirs = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    foreach ($name in $files) {
        $parent = [IO.Path]::GetDirectoryName((Join-Path $Root $name))
        while ($parent -cne $Root -and $dirs.Add($parent)) {
            Assert-ReleaseItem $parent $true
            $parent = [IO.Path]::GetDirectoryName($parent)
        }
    }
    # Never descend into a link, private workspace, generated tree or cache.
    $pending = [Collections.Generic.Stack[string]]::new()
    foreach ($tree in 'docs','sourcemap','src','locales') { $pending.Push($tree) }
    while ($pending.Count) {
        $tree = $pending.Pop()
        foreach ($item in Get-ChildItem -LiteralPath (Join-Path $Root $tree) -Force) {
            if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Redirected source entry: $item" }
            $name = "$tree/$($item.Name)"
            if ($item.Name.StartsWith('.')) { continue }
            if ($item.Name -match '[\\:\x00-\x1f]') { throw "Unsafe source path: $name" }
            if ($item.PSIsContainer) {
                if ($item.Name -notin 'target','dist','node_modules','local','data','cache','private','dev-data','sandbox',
                    'programmable-component-workspaces','component-history','logs','out') {
                    $pending.Push($name)
                }
            } elseif ($name -match '^docs/.+\.(md|png|svg)$' -or
                $name -cmatch '^sourcemap/(?:.+\.(?:md|mjs|png|svg)|project\.json)$') {
                if ($item.BaseName -in 'credentials','secrets','private','connections') { throw "Review private file: $name" }
                $files += $name
            } elseif ($name -cmatch '^src/(?:[a-z0-9_]+/)*[a-z0-9_]+\.rs$' -or $name -cmatch '^locales/[a-z_]+\.tsv$') {
                $files += $name
            }
        }
    }
    $names = [string[]]($files | Sort-Object -Unique -CaseSensitive)
    [array]::Sort($names, [StringComparer]::Ordinal)
    foreach ($name in $names) { Assert-ReleaseItem (Join-Path $Root $name) }
    return $names
}

function Test-WaveleafSourceArchive([string]$Root, [string]$Path) {
    Assert-ReleaseItem $Path
    $names = @(Get-WaveleafSourceFiles $Root)
    $zip = [IO.Compression.ZipFile]::OpenRead($Path)
    try {
        if ($zip.Entries.Count -ne $names.Count) { throw 'Unexpected source archive entry count' }
        foreach ($name in $names) {
            $entry = $zip.GetEntry("waveleaf-desktop/$name")
            $file = Join-Path $Root $name
            if (!$entry -or $entry.Length -ne [IO.FileInfo]::new($file).Length -or
                (($entry.ExternalAttributes -shr 16) -band 0xf000) -notin 0,0x8000 -or ($entry.ExternalAttributes -band 0x410)) {
                throw "Invalid source entry: $name"
            }
            $stream = $entry.Open()
            try {
                if ((Get-FileHash -InputStream $stream).Hash -cne (Get-FileHash -LiteralPath $file).Hash) {
                    throw "Source hash mismatch: $name"
                }
            } finally { $stream.Dispose() }
        }
    } finally { $zip.Dispose() }
    Write-Host "Verified $($names.Count) source entries against the working tree."
}

function Test-WaveleafReleaseHashes([string]$Directory, [switch]$SourceOnly, [switch]$WriteHashes, [string]$Stage) {
    $archive = 'Waveleaf-Source.zip'
    $manifest = Join-Path $Directory 'SHA256SUMS.txt'
    if (Test-Path -LiteralPath $manifest) { Assert-ReleaseItem $manifest }
    $names = @($archive)
    if (!$SourceOnly) {
        foreach ($arch in 'x64','arm64','x86') {
            $names += "Waveleaf-Windows-$arch-Setup.exe","Waveleaf-Windows-$arch-Portable.zip"
        }
        foreach ($arch in 'arm64','x86_64') {
            $names += "Waveleaf-macOS-$arch-Setup.zip","Waveleaf-macOS-$arch-Portable.zip"
        }
    }
    [array]::Sort($names, [StringComparer]::Ordinal)
    [string[]]$lines = foreach ($name in $names) {
        $file = Join-Path $Directory $name
        if ($Stage -and $name -ceq $archive) { $file = Join-Path $Stage $name }
        Assert-ReleaseItem $file
        if (![IO.FileInfo]::new($file).Length) { throw "Empty release file: $name" }
        (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant() + '  ' + $name
    }
    if ($WriteHashes) {
        $path = if ($Stage) { Join-Path $Stage 'SHA256SUMS.txt' } else { $manifest + '.' + [guid]::NewGuid().ToString('N') }
        [IO.File]::WriteAllText($path, ($lines -join [char]10) + [char]10, [Text.UTF8Encoding]::new($false))
        if (!$Stage) { [IO.File]::Move($path, $manifest, $true) }
        else { $manifest = $path }
    }
    Assert-ReleaseItem $manifest
    if (Compare-Object -CaseSensitive $lines ([IO.File]::ReadAllLines($manifest))) { throw 'Release hash list mismatch' }
    Write-Host "Verified $($lines.Count) SHA-256 entries."
}
