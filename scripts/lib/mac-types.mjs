import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { basename, dirname, join } from 'node:path';
import { verifyEntries } from './mac-archive.mjs';
import { bundles, bundleFiles, localizationKeys, localizedInfo } from './mac-resources.mjs';

function* entries(dir, prefix = '') {
    for (const item of readdirSync(dir, { withFileTypes: true })) {
        const name = prefix + item.name;
        if (item.isDirectory()) {
            yield name + '/';
            yield* entries(join(dir, item.name), name + '/');
        } else {
            assert(item.isFile(), 'Invalid bundle entry: ' + name);
            yield name;
        }
    }
}

export function verifyTypes(exe, kind) {
    const contents = dirname(dirname(exe));
    verifyEntries(entries(contents), bundleFiles(kind));
    const info = readFileSync(join(contents, 'Info.plist'), 'utf8');
    const { name, exe: binary, id } = bundles[kind];
    assert.equal(basename(exe), binary);
    for (const [key, value] of Object.entries({
        CFBundleIdentifier: id, CFBundleExecutable: binary, CFBundleName: name,
        CFBundleDisplayName: name, CFBundlePackageType: 'APPL', CFBundleIconFile: 'Waveleaf.icns',
    })) {
        const tag = '<key>' + key + '</key>';
        assert.equal(info.split(tag).length, 2, 'Missing or duplicate ' + key);
        assert(info.includes(tag + '<string>' + value + '</string>'), 'Incorrect ' + key);
    }
    assert.equal(info.includes('<key>LSUIElement</key><true/>'), kind !== 'app');
    if (kind !== 'app') {
        const program = readFileSync(exe);
        // Both bundles need the dual-role launcher, even when the old
        // setup-only binary would otherwise have a valid new signature.
        for (const value of ['--install', '--uninstall', 'Uninstall.app/Contents/MacOS/Uninstall']) {
            assert(program.includes(value), 'Missing launcher entry ' + value);
        }
    }
    assert(info.includes(localizationKeys), 'Unexpected bundle languages');
    for (const [file, text] of localizedInfo(kind)) {
        assert.equal(readFileSync(join(contents, file), 'utf8'), text, 'Incorrect localization: ' + file);
    }
    assert(!/CFBundleDocumentTypes|UTImportedTypeDeclarations|LSItemContentTypes/.test(info), 'Unexpected document association');
}
