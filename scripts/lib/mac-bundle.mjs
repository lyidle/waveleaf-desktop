// Native macOS and Windows cross-builds share the same bundle layout.
// Both archives are staged and checked before replacing release files.
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import {
    chmodSync, copyFileSync, existsSync, lstatSync, mkdirSync, mkdtempSync,
    readFileSync, renameSync, rmSync, writeFileSync,
} from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { checkMachO, macIcon, verifyEntries, windowsZip } from './mac-archive.mjs';
import { bundles, bundleFiles, localizationKeys, localizedInfo } from './mac-resources.mjs';
import { verifyResources } from './mac-signature.mjs';
import { verifyTypes } from './mac-types.mjs';
import { assertPortableSources } from './release-flags.mjs';
import { checkEmbeddedAssets } from './embedded.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const [bin, launcher, iconset, signer] = process.argv.slice(2);
const cross = process.platform === 'win32';
const arch = process.env.WAVELEAF_MAC_ARCH;
assert(['arm64', 'x86_64'].includes(arch), 'Use the macOS packaging entry point');
assert(bin && launcher && iconset && (cross ? signer : process.platform === 'darwin'));
assert.equal(basename(launcher), 'waveleaf-mac-setup');
assert.equal(dirname(launcher), dirname(bin));
assert(lstatSync(launcher).isFile() && lstatSync(bin).isFile());
const version = readFileSync(join(root, 'Cargo.toml'), 'utf8').match(/^version = "(\d+\.\d+\.\d+)"/m)[1];
const stage = mkdtempSync(join(root, 'target', 'mac-bundle-'));
const out = join(root, 'dist');
const portable = join(stage, 'Waveleaf');
const app = join(portable, 'Waveleaf.app');
const uninstall = join(stage, 'Uninstall.app');
const installer = join(stage, 'disk', 'Waveleaf Setup.app');
const prefix = 'Waveleaf-macOS-' + arch;
const wizard = join(stage, prefix + (cross ? '-Setup.zip' : '-Setup.dmg'));
const archive = join(stage, prefix + '-Portable.zip');
const icons = macIcon(iconset);
const files = (prefix, kind) => bundleFiles(kind).map(f => prefix + '/Contents/' + f);

function run(command, ...args) {
    const r = spawnSync(command, args, { stdio: 'inherit', windowsHide: true });
    if (r.error) throw r.error;
    if (r.status !== 0) throw Error(command + ' failed (' + r.status + ')');
}

function bundle(path, kind) {
    const { name, exe, id } = bundles[kind];
    const dir = join(path, 'Contents');
    const binary = join(dir, 'MacOS', exe);
    mkdirSync(dirname(binary), { recursive: true });
    mkdirSync(join(dir, 'Resources'), { recursive: true });
    // Each launcher starts from the linker output, never from a signed sibling.
    copyFileSync(kind === 'app' ? bin : launcher, binary);
    if (!cross) chmodSync(binary, 0o755);
    writeFileSync(join(dir, 'Resources', 'Waveleaf.icns'), icons);
    for (const [file, text] of localizedInfo(kind)) {
        const output = join(dir, file);
        mkdirSync(dirname(output));
        writeFileSync(output, text, 'utf8');
        if (!cross) run('plutil', '-lint', output);
    }
    const plist = join(dir, 'Info.plist');
    writeFileSync(plist, `<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>${id}</string>
<key>CFBundleExecutable</key><string>${exe}</string>
<key>CFBundleName</key><string>${name}</string>
<key>CFBundleDisplayName</key><string>${name}</string>
<key>CFBundleIconFile</key><string>Waveleaf.icns</string>
<key>CFBundleVersion</key><string>${version}</string>
<key>CFBundleShortVersionString</key><string>${version}</string>
${localizationKeys}
<key>CFBundlePackageType</key><string>APPL</string>
<key>NSHighResolutionCapable</key><true/>
<key>LSMinimumSystemVersion</key><string>12.0</string>
${kind === 'app' ? '' : '<key>LSUIElement</key><true/>'}
</dict></plist>
`);
    if (!cross) run('plutil', '-lint', plist);
}

function sign(path) {
    if (cross) {
        run(signer, 'sign', path);
    } else {
        const id = process.env.WAVELEAF_SIGN_IDENTITY || '-';
        const options = id === '-' ? [] : ['--timestamp', '--options', 'runtime'];
        run('codesign', '--force', ...options, '--sign', id, path);
        run('codesign', '--verify', '--strict', '--deep', path);
    }
}

function verify(path, kind) {
    const binary = join(path, 'Contents', 'MacOS', bundles[kind].exe);
    assertPortableSources(binary);
    verifyTypes(binary, kind);
    checkMachO(binary, arch, cross);
    if (!cross) verifyResources(join(path, 'Contents'), kind);
}

function zip(folder, output, expected) {
    if (cross) return windowsZip(folder, output, expected);
    run('ditto', '-c', '-k', '--zlibCompressionLevel', '9', '--keepParent', '--norsrc', folder, output);
    run('unzip', '-tq', output);
    const listing = execFileSync('unzip', ['-Z1', output], { encoding: 'utf8' });
    verifyEntries(listing.replace(/\n$/, '').split('\n'), expected);
}

function build() {
    mkdirSync(out, { recursive: true });
    assert(!lstatSync(out).isSymbolicLink(), 'Refusing redirected output directory');
    bundle(app, 'app');
    sign(app);
    verify(app, 'app');
    checkEmbeddedAssets(join(app, 'Contents', 'MacOS', 'Waveleaf'), { target: 'macos-' + arch, metalSource: cross });
    bundle(uninstall, 'uninstall');
    sign(uninstall);
    verify(uninstall, 'uninstall');
    // Only the outer setup seals the launcher. The signed player stays portable.
    bundle(installer, 'setup');
    const resources = join(installer, 'Contents', 'Resources');
    zip(app, join(resources, 'Waveleaf.zip'), files('Waveleaf.app', 'app'));
    zip(uninstall, join(resources, 'Uninstall.zip'), files('Uninstall.app', 'uninstall'));
    sign(installer);
    verify(installer, 'setup');
    mkdirSync(join(portable, 'data'));
    writeFileSync(join(portable, 'data', 'portable.flag'), '1');
    if (cross) {
        zip(installer, wizard, files('Waveleaf Setup.app', 'setup'));
    } else {
        run('hdiutil', 'create', '-volname', 'Waveleaf', '-srcfolder', dirname(installer),
            '-format', 'UDZO', '-imagekey', 'zlib-level=9', wizard);
        run('hdiutil', 'verify', wizard);
    }
    zip(portable, archive, [...files('Waveleaf/Waveleaf.app', 'app'), 'Waveleaf/data/portable.flag']);
    for (const source of [wizard, archive]) {
        const file = join(out, basename(source));
        if (existsSync(file)) assert(lstatSync(file).isFile(), 'Not a regular file: ' + file);
        renameSync(source, file);
        console.log(createHash('sha256').update(readFileSync(file)).digest('hex') + '  ' + file);
    }
}

try {
    build();
} finally {
    // The path is returned by mkdtemp, never supplied by the caller.
    if (dirname(stage) === join(root, 'target') && !lstatSync(stage).isSymbolicLink()) {
        rmSync(stage, { recursive: true });
    }
}
